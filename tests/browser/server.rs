//! A local site that remembers what it was asked.

use std::{
    collections::HashMap,
    io::{BufRead, BufReader, ErrorKind, Read, Write},
    net::{Ipv4Addr, SocketAddr, TcpListener, TcpStream},
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, AtomicUsize, Ordering},
    },
    thread,
    time::{Duration, SystemTime},
};

use rustls::{ServerConfig, ServerConnection, StreamOwned};

use crate::harness::wait_until;

#[path = "server/answer.rs"]
mod answer;

pub use answer::Answer;

/// What opens the pages of `Answer::Locked`.
pub const USER: &str = "ada";
pub const PASSWORD: &str = "lamp-4821-post";
const AUTHORIZATION: &str = "Basic YWRhOmxhbXAtNDgyMS1wb3N0";
/// Text that the site adds to its question.
pub const REALM: &str = "Call your bank";

/// What `Answer::Icon` shows.
#[cfg_attr(
    windows,
    expect(dead_code, reason = "only a test of Linux looks at it")
)]
pub const ICON: [u8; 3] = [200, 30, 160];

/// Content of `Answer::File`.
pub fn file() -> Vec<u8> {
    (0..300_000_u32).map(|index| (index % 251) as u8).collect()
}

struct Shared {
    answers: HashMap<&'static str, Answer>,
    tls: Option<Arc<ServerConfig>>,
    requests: Mutex<Vec<Request>>,
    connections: AtomicUsize,
    /// Number of times that nobody was waiting at the door.
    pauses: AtomicUsize,
    is_closed: AtomicBool,
    is_mended: AtomicBool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Request {
    pub at: SystemTime,
    pub host: String,
    /// With its parameters.
    pub path: String,
    pub key: Option<String>,
    pub cookies: Option<String>,
    /// Every header, with its name in lower case.
    pub headers: HashMap<String, String>,
    pub body: Vec<u8>,
}

pub struct Site {
    address: SocketAddr,
    shared: Arc<Shared>,
}

impl Site {
    pub fn start(answers: &[(&'static str, Answer)]) -> Self {
        Self::listen(0, answers, None)
    }

    pub fn start_at(port: u16, answers: &[(&'static str, Answer)]) -> Self {
        Self::listen(port, answers, None)
    }

    /// The same over HTTPS.
    pub fn start_secure(answers: &[(&'static str, Answer)], tls: Arc<ServerConfig>) -> Self {
        Self::listen(0, answers, Some(tls))
    }

    fn listen(
        port: u16,
        answers: &[(&'static str, Answer)],
        tls: Option<Arc<ServerConfig>>,
    ) -> Self {
        let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, port)).unwrap();
        listener.set_nonblocking(true).unwrap();
        let address = listener.local_addr().unwrap();
        let shared = Arc::new(Shared {
            answers: answers.iter().copied().collect(),
            tls,
            requests: Mutex::default(),
            connections: AtomicUsize::new(0),
            pauses: AtomicUsize::new(0),
            is_closed: AtomicBool::new(false),
            is_mended: AtomicBool::new(false),
        });
        let site = Self {
            address,
            shared: shared.clone(),
        };
        thread::spawn(move || {
            while !shared.is_closed.load(Ordering::Relaxed) {
                match listener.accept() {
                    Ok((stream, _)) => {
                        shared.connections.fetch_add(1, Ordering::Relaxed);
                        let shared = shared.clone();
                        // Browsers often leave without a word.
                        thread::spawn(move || shared.receive(stream).unwrap_or_default());
                    }
                    Err(error) if error.kind() == ErrorKind::WouldBlock => {
                        shared.pauses.fetch_add(1, Ordering::Relaxed);
                        thread::sleep(Duration::from_millis(5));
                    }
                    Err(_) => {}
                }
            }
        });
        site
    }

    pub fn address(&self) -> SocketAddr {
        self.address
    }

    pub fn url(&self, path: &str) -> String {
        self.url_of("127.0.0.1", path)
    }

    /// Address of a page under another name of this machine.
    pub fn url_of(&self, host: &str, path: &str) -> String {
        let scheme = if self.shared.tls.is_some() {
            "https"
        } else {
            "http"
        };
        format!("{scheme}://{host}:{}{path}", self.address.port())
    }

    pub fn requests(&self) -> Vec<Request> {
        self.shared.requests.lock().unwrap().clone()
    }

    /// Number of requests for a path, parameters included.
    pub fn count(&self, path: &str) -> usize {
        self.requests()
            .iter()
            .filter(|request| request.path == path)
            .count()
    }

    /// Which of these paths were asked under a name of this machine.
    pub fn asked<'a>(&self, name: &str, paths: &[&'a str]) -> Vec<&'a str> {
        let requests = self.requests();
        let is_asked = |path: &&&str| {
            let mut requests = requests.iter();
            requests.any(|request| request.host.starts_with(name) && request.path == **path)
        };
        paths.iter().filter(is_asked).copied().collect()
    }

    /// Number of connections, even those that asked nothing.
    pub fn connections(&self) -> usize {
        self.shared.connections.load(Ordering::Relaxed)
    }

    /// Whether what waits for it can be received.
    pub fn mend(&self, is_mended: bool) {
        self.shared.is_mended.store(is_mended, Ordering::Relaxed);
    }

    /// Forgets the connections made before this call, even the ones that still wait to be accepted.
    pub fn forget(&self) {
        let before = self.shared.pauses.load(Ordering::Relaxed);
        // The first pause may have been noticed before the call.
        wait_until("the site has accepted everybody", || {
            self.shared.pauses.load(Ordering::Relaxed) >= before + 2
        });
        self.shared.requests.lock().unwrap().clear();
        self.shared.connections.store(0, Ordering::Relaxed);
    }
}

impl Drop for Site {
    fn drop(&mut self) {
        self.shared.is_closed.store(true, Ordering::Relaxed);
        if thread::panicking() {
            println!("asked to {}: {:?}", self.address, self.requests());
        }
    }
}

impl Shared {
    fn wait_for_mending(&self) {
        while !self.is_mended.load(Ordering::Relaxed) && !self.is_closed.load(Ordering::Relaxed) {
            thread::sleep(Duration::from_millis(10));
        }
    }

    fn receive(&self, stream: TcpStream) -> std::io::Result<()> {
        // Accepted connections inherit the mode of their listener.
        stream.set_nonblocking(false)?;
        match &self.tls {
            None => self.answer(stream),
            Some(config) => {
                let session =
                    ServerConnection::new(config.clone()).map_err(std::io::Error::other)?;
                self.answer(StreamOwned::new(session, stream))
            }
        }
    }

    fn answer(&self, stream: impl Read + Write) -> std::io::Result<()> {
        let mut stream = BufReader::new(stream);
        let mut line = String::new();
        stream.read_line(&mut line)?;
        let Some(path) = line.split(' ').nth(1).map(str::to_owned) else {
            return Ok(());
        };
        let mut headers = HashMap::new();
        loop {
            line.clear();
            stream.read_line(&mut line)?;
            let Some((name, value)) = line.split_once(':') else {
                break;
            };
            headers.insert(name.to_ascii_lowercase(), value.trim().to_owned());
        }
        let size = headers.get("content-length");
        let mut body = vec![0; size.map_or(0, |size| size.parse().unwrap())];
        stream.read_exact(&mut body)?;
        // Browsers open connections in advance, sometimes before the end of the site.
        if self.is_closed.load(Ordering::Relaxed) {
            return Ok(());
        }
        self.requests.lock().unwrap().push(Request {
            at: SystemTime::now(),
            host: headers.get("host").cloned().unwrap_or_default(),
            path: path.clone(),
            key: headers.get("x-apikey").cloned(),
            cookies: headers.get("cookie").cloned(),
            headers: headers.clone(),
            body,
        });
        let stream = stream.get_mut();
        if let Some(key) = headers.get("sec-websocket-key") {
            let accept = tungstenite::handshake::derive_accept_key(key.as_bytes());
            write!(
                stream,
                "HTTP/1.1 101 Switching Protocols\r\nUpgrade: websocket\r\n\
                 Connection: Upgrade\r\nSec-WebSocket-Accept: {accept}\r\n\r\n"
            )?;
            return wait_for_end(stream);
        }
        let file_path = path.split('?').next().unwrap_or_default();
        let mut answers = self.answers.iter();
        // An answer can be for some parameters only.
        let precise = answers.find(|(start, _)| start.contains('?') && path.starts_with(*start));
        match precise.map(|it| it.1).or(self.answers.get(file_path)) {
            Some(Answer::Locked(page, refusal)) => {
                if headers
                    .get("authorization")
                    .is_some_and(|given| given == AUTHORIZATION)
                {
                    return send(stream, "200 OK", "text/html", "no-cache", page.as_bytes());
                }
                write!(
                    stream,
                    "HTTP/1.1 401 Unauthorized\r\nWWW-Authenticate: Basic realm=\"{REALM}\"\r\n\
                     Content-Type: text/html\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{refusal}",
                    refusal.len()
                )
            }
            Some(Answer::Page(html)) => {
                let html = format!("<!doctype html><meta charset=utf-8>{html}");
                send(stream, "200 OK", "text/html", "no-cache", html.as_bytes())
            }
            Some(Answer::Headed(before, lines, html)) => write!(
                stream,
                "{before}HTTP/1.1 200 OK\r\nContent-Type: text/html\r\nContent-Length: {}\r\n{lines}\
                 Cache-Control: no-cache\r\nConnection: close\r\n\r\n{html}",
                html.len()
            ),
            Some(Answer::Reply(status, text)) => send(
                stream,
                status,
                "application/json",
                "no-store",
                text.as_bytes(),
            ),
            Some(Answer::Script(code)) => send(
                stream,
                "200 OK",
                "text/javascript",
                "no-cache",
                code.as_bytes(),
            ),
            Some(Answer::Cached(text)) => {
                let cache = "max-age=86400";
                send(stream, "200 OK", "text/plain", cache, text.as_bytes())
            }
            Some(Answer::Image) => {
                let image = b"<svg xmlns='http://www.w3.org/2000/svg' width='9' height='9'/>";
                send(stream, "200 OK", "image/svg+xml", "no-cache", image)
            }
            Some(Answer::Icon) => {
                let image = b"\x89PNG\x0d\x0a\x1a\x0a\x00\x00\x00\x0dIHDR\x00\x00\x00 \x00\x00\x00 \x08\x02\x00\x00\x00\xfc\x18\xed\xa3\x00\x00\x00*IDATx\xda\xed\xcdA\x09\x00\x00\x08\x04\xb0Kbv\xe3\x18\xcb\x14>\x84\xc1\xfe\xcbT\x9f\x8a@ \x10\x08\x04\x02\x81@ \xf8\x12,Vl\x18[V\x97\xdbP\x00\x00\x00\x00IEND\xaeB`\x82";
                send(stream, "200 OK", "image/png", "no-cache", image)
            }
            Some(Answer::Clip) => {
                let film = include_bytes!("clip.mp4");
                send(stream, "200 OK", "video/mp4", "max-age=86400", film)
            }
            Some(Answer::Redirect(target)) => write!(
                stream,
                "HTTP/1.1 302 Found\r\nLocation: {target}\r\nContent-Length: 0\r\n\
                 Connection: close\r\n\r\n"
            ),
            Some(Answer::PassOn(target)) => write!(
                stream,
                "HTTP/1.1 307 Temporary Redirect\r\nLocation: {target}\r\nContent-Length: 0\r\n\
                 Connection: close\r\n\r\n"
            ),
            Some(Answer::File) => {
                let content = file();
                send_file_header(stream, content.len())?;
                stream.write_all(&content)
            }
            Some(Answer::Program(content)) => {
                send_file_header(stream, content.len())?;
                stream.write_all(content.as_bytes())
            }
            Some(Answer::Programs(contents)) => {
                let requests = self.requests.lock().unwrap();
                let count = requests.iter().filter(|asked| asked.path == path).count();
                drop(requests);
                let content = contents[count.min(contents.len()) - 1];
                send_file_header(stream, content.len())?;
                stream.write_all(content.as_bytes())
            }
            Some(Answer::CutFile(delay)) => {
                let content = file();
                let requests = self.requests.lock().unwrap();
                let count = requests.iter().filter(|asked| asked.path == path).count();
                drop(requests);
                match (count, self.is_mended.load(Ordering::Relaxed)) {
                    (1, _) => {
                        send_file_header(stream, content.len())?;
                        stream.write_all(&content[..content.len() / 2])?;
                        stream.flush()?;
                        thread::sleep(Duration::from_millis(*delay));
                        Ok(())
                    }
                    (_, false) => Ok(()),
                    (_, true) => {
                        send_file_header(stream, content.len())?;
                        stream.write_all(&content)
                    }
                }
            }
            Some(Answer::Successive(contents)) => {
                let requests = self.requests.lock().unwrap();
                let count = requests.iter().filter(|asked| asked.path == path).count();
                drop(requests);
                let content = contents[count.min(contents.len()) - 1];
                send_file_header(stream, content.len())?;
                stream.write_all(content)
            }
            Some(Answer::Bytes(content)) => {
                send_file_header(stream, content.len())?;
                stream.write_all(content)
            }
            Some(Answer::Half {
                content,
                stays_open,
            }) => {
                send_file_header(stream, content.len())?;
                stream.write_all(&content[..content.len() / 2])?;
                stream.flush()?;
                if *stays_open {
                    return wait_for_end(stream);
                }
                Ok(())
            }
            Some(Answer::HeldPage(html)) => {
                self.wait_for_mending();
                send(stream, "200 OK", "text/html", "no-cache", html.as_bytes())
            }
            Some(Answer::HeldFile) => {
                let content = file();
                send_file_header(stream, content.len())?;
                stream.flush()?;
                let requests = self.requests.lock().unwrap();
                let count = requests.iter().filter(|asked| asked.path == path).count();
                drop(requests);
                if count > 1 {
                    return Ok(());
                }
                self.wait_for_mending();
                stream.write_all(&content)
            }
            Some(Answer::ShortFile) => {
                send_file_header(stream, 100_000)?;
                stream.write_all(&[7; 1000])?;
                stream.flush()
            }
            Some(Answer::PacedFile) => {
                let content = file();
                send_file_header(stream, content.len())?;
                for piece in content.chunks(content.len() / 40) {
                    stream.write_all(piece)?;
                    stream.flush()?;
                    thread::sleep(Duration::from_millis(100));
                }
                Ok(())
            }
            Some(Answer::SlowFile) => {
                send_file_header(stream, 100_000_000)?;
                loop {
                    stream.write_all(&[0; 50_000])?;
                    stream.flush()?;
                    thread::sleep(Duration::from_millis(50));
                }
            }
            Some(Answer::Silence) => wait_for_end(stream),
            Some(Answer::News) => {
                write!(
                    stream,
                    "HTTP/1.1 200 OK\r\nContent-Type: text/event-stream\r\n\r\n"
                )?;
                stream.flush()?;
                wait_for_end(stream)
            }
            Some(Answer::HangUp) => Ok(()),
            None => send(stream, "404 Not Found", "text/plain", "no-cache", b"none"),
        }
    }
}

fn send(
    stream: &mut impl Write,
    status: &str,
    kind: &str,
    cache: &str,
    body: &[u8],
) -> std::io::Result<()> {
    write!(
        stream,
        "HTTP/1.1 {status}\r\nContent-Type: {kind}\r\nContent-Length: {}\r\n\
         Cache-Control: {cache}\r\nAccess-Control-Allow-Origin: *\r\nConnection: close\r\n\r\n",
        body.len()
    )?;
    stream.write_all(body)?;
    stream.flush()
}

fn send_file_header(stream: &mut impl Write, size: usize) -> std::io::Result<()> {
    write!(
        stream,
        "HTTP/1.1 200 OK\r\nContent-Type: application/octet-stream\r\nContent-Length: {size}\r\n\
         Content-Disposition: attachment\r\nCache-Control: no-store\r\n\
         Connection: close\r\n\r\n"
    )
}

/// Keeps the connection until the browser closes it.
fn wait_for_end(stream: &mut impl Read) -> std::io::Result<()> {
    let mut ignored = [0; 1024];
    while stream.read(&mut ignored)? > 0 {}
    Ok(())
}
