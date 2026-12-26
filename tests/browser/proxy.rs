//! A SOCKS5 proxy that only leads to local servers, remembers what it was asked and can be cut.

use std::{
    collections::{BTreeSet, HashMap},
    io::{self, ErrorKind, Read, Write},
    net::{IpAddr, Ipv4Addr, Ipv6Addr, Shutdown, SocketAddr, TcpListener, TcpStream},
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
    },
    thread::{self, JoinHandle},
    time::Duration,
};

use serde_json::{Value, json};

use crate::harness::{free_port, wait_for};

const CONNECT: u8 = 1;
const ADDRESS_V4: u8 = 1;
const NAME: u8 = 3;
const ADDRESS_V6: u8 = 4;
const SUCCEEDED: u8 = 0;
const HOST_UNREACHABLE: u8 = 4;

struct Shared {
    routes: HashMap<(String, u16), SocketAddr>,
    asked: Mutex<BTreeSet<(String, u16)>>,
    streams: Mutex<Vec<TcpStream>>,
    serving: Mutex<Vec<JoinHandle<()>>>,
    is_cut: AtomicBool,
}

pub struct Proxy {
    port: u16,
    shared: Arc<Shared>,
    listening: Option<JoinHandle<()>>,
}

impl Proxy {
    /// `routes` lead from a host and a port to a local server. Everything else is refused, so the
    /// requests of the engine itself never leave the machine either.
    pub fn start(routes: &[(&str, u16, SocketAddr)]) -> Self {
        let route = |&(host, port, to): &(&str, u16, SocketAddr)| ((host.to_owned(), port), to);
        let mut proxy = Self {
            port: free_port(),
            shared: Arc::new(Shared {
                routes: routes.iter().map(route).collect(),
                asked: Mutex::default(),
                streams: Mutex::default(),
                serving: Mutex::default(),
                is_cut: AtomicBool::new(true),
            }),
            listening: None,
        };
        proxy.restore();
        proxy
    }

    /// Settings of a browser that uses this proxy in Mullvad mode.
    pub fn settings(&self) -> Value {
        json!({ "mullvad": true, "proxyHost": "127.0.0.1", "proxyPort": self.port })
    }

    /// Every host that was asked, as the engine named it.
    pub fn hosts(&self) -> BTreeSet<String> {
        let asked = self.shared.asked.lock().unwrap();
        asked.iter().map(|(host, _)| host.clone()).collect()
    }

    /// Tells whether the proxy was asked for this name and port.
    pub fn was_asked(&self, name: &str, port: u16) -> bool {
        let asked = self.shared.asked.lock().unwrap();
        asked.contains(&(name.to_owned(), port))
    }

    /// Closes the port of the proxy and every connection that goes through it, even the ones that it was
    /// making. Nothing leaves it after this call.
    pub fn cut(&mut self) {
        self.shared.is_cut.store(true, Ordering::SeqCst);
        if let Some(listening) = self.listening.take() {
            listening.join().unwrap();
        }
        for stream in self.shared.streams.lock().unwrap().drain(..) {
            let _ = stream.shutdown(Shutdown::Both);
        }
        for serving in self.shared.serving.lock().unwrap().drain(..) {
            serving.join().unwrap();
        }
    }

    pub fn restore(&mut self) {
        let address = (Ipv4Addr::LOCALHOST, self.port);
        let listener = wait_for("the port of the proxy is free", || {
            TcpListener::bind(address).ok()
        });
        listener.set_nonblocking(true).unwrap();
        self.shared.is_cut.store(false, Ordering::SeqCst);
        let shared = self.shared.clone();
        self.listening = Some(thread::spawn(move || {
            while !shared.is_cut.load(Ordering::SeqCst) {
                match listener.accept() {
                    Ok((client, _)) => {
                        let server = shared.clone();
                        // Browsers often leave without a word.
                        let serving =
                            thread::spawn(move || server.serve(client).unwrap_or_default());
                        let mut all = shared.serving.lock().unwrap();
                        all.retain(|serving| !serving.is_finished());
                        all.push(serving);
                    }
                    Err(error) if error.kind() == ErrorKind::WouldBlock => {
                        thread::sleep(Duration::from_millis(5));
                    }
                    Err(_) => {}
                }
            }
        }));
    }
}

impl Drop for Proxy {
    fn drop(&mut self) {
        self.cut();
        if thread::panicking() {
            println!("asked to the proxy: {:?}", self.shared.asked);
        }
    }
}

impl Shared {
    /// Remembers a connection to close it when the proxy is cut.
    fn keep(&self, stream: &TcpStream) -> io::Result<()> {
        let mut streams = self.streams.lock().unwrap();
        streams.push(stream.try_clone()?);
        if self.is_cut.load(Ordering::SeqCst) {
            stream.shutdown(Shutdown::Both)?;
        }
        Ok(())
    }

    fn serve(&self, mut client: TcpStream) -> io::Result<()> {
        // Accepted connections inherit the mode of their listener.
        client.set_nonblocking(false)?;
        self.keep(&client)?;
        let [_version, method_count] = read(&mut client)?;
        client.read_exact(&mut vec![0; method_count as usize])?;
        client.write_all(&[5, 0])?;
        let [_version, command, _reserved, kind] = read(&mut client)?;
        let host = match kind {
            ADDRESS_V4 => IpAddr::from(Ipv4Addr::from(read::<4>(&mut client)?)).to_string(),
            ADDRESS_V6 => IpAddr::from(Ipv6Addr::from(read::<16>(&mut client)?)).to_string(),
            NAME => {
                let [length] = read(&mut client)?;
                let mut name = vec![0; length as usize];
                client.read_exact(&mut name)?;
                String::from_utf8_lossy(&name).into_owned()
            }
            _ => return Err(ErrorKind::InvalidData.into()),
        };
        let port = u16::from_be_bytes(read(&mut client)?);
        let target = (host, port);
        self.asked.lock().unwrap().insert(target.clone());
        let server = self
            .routes
            .get(&target)
            .filter(|_| command == CONNECT)
            .and_then(|address| {
                let server = TcpStream::connect(address);
                server
                    .inspect_err(|error| println!("{target:?}: {error}"))
                    .ok()
            });
        let Some(server) = server else {
            return client.write_all(&answer(HOST_UNREACHABLE));
        };
        self.keep(&server)?;
        client.write_all(&answer(SUCCEEDED))?;
        thread::scope(|scope| {
            scope.spawn(|| self.pump(&client, &server));
            self.pump(&server, &client);
        });
        Ok(())
    }

    /// Copies until one side leaves or the proxy is cut, then tells the other one.
    fn pump(&self, mut from: &TcpStream, mut to: &TcpStream) {
        // Closing a connection does not always wake the thread that reads it.
        let _ = from.set_read_timeout(Some(Duration::from_millis(100)));
        let mut part = [0; 1 << 14];
        while !self.is_cut.load(Ordering::SeqCst) {
            match from.read(&mut part) {
                Ok(0) => break,
                Ok(count) => {
                    if to.write_all(&part[..count]).is_err() {
                        break;
                    }
                }
                Err(error)
                    if [ErrorKind::TimedOut, ErrorKind::WouldBlock].contains(&error.kind()) => {}
                Err(_) => break,
            }
        }
        let _ = to.shutdown(Shutdown::Both);
        let _ = from.shutdown(Shutdown::Both);
    }
}

/// An answer always ends with an address, which nobody reads here.
fn answer(status: u8) -> [u8; 10] {
    [5, status, 0, ADDRESS_V4, 0, 0, 0, 0, 0, 0]
}

fn read<const COUNT: usize>(stream: &mut TcpStream) -> io::Result<[u8; COUNT]> {
    let mut bytes = [0; COUNT];
    stream.read_exact(&mut bytes)?;
    Ok(bytes)
}
