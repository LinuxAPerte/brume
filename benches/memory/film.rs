//! A film of twenty seconds that every browser plays from this machine, so that nothing but the browser
//! changes between two figures. Edge records it once, and the same file is used by the next measures.

use std::{
    fs,
    io::{BufRead, BufReader, Read, Write},
    net::{Ipv4Addr, SocketAddr, TcpListener, TcpStream},
    path::{Path, PathBuf},
    thread,
    time::Duration,
};

use super::browsers::{Browser, Kind, wait_for};

const PAGE: &[u8] = include_bytes!("film.html");

pub struct Film {
    address: SocketAddr,
}

impl Film {
    pub fn serve(folder: &Path) -> Self {
        let file = Path::new(env!("CARGO_TARGET_TMPDIR")).join("film.webm");
        let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).expect("a port is free");
        let address = listener.local_addr().expect("the port is known");
        let served = file.clone();
        thread::spawn(move || {
            for stream in listener.incoming().flatten() {
                let file = served.clone();
                thread::spawn(move || answer(stream, &file));
            }
        });
        let film = Self { address };
        if !file.exists() {
            film.record(folder, &file);
        }
        film
    }

    pub fn address(&self) -> String {
        format!("http://{}/", self.address)
    }

    fn record(&self, folder: &Path, file: &Path) {
        let edge = Browser::new(Kind::Edge, &folder.join("film")).expect("Edge is installed");
        let session = edge.start(Some(&format!("{}record", self.address())), true);
        wait_for("the film is being recorded", || {
            session.run_in("/record", "record(), 'started'")
        });
        // The film lasts longer than the ordinary patience.
        thread::sleep(Duration::from_secs(20));
        wait_for("the film is recorded", || file.exists().then_some(()));
        session.close();
    }
}

fn answer(stream: TcpStream, file: &PathBuf) -> Option<()> {
    let mut reader = BufReader::new(stream);
    let mut request = String::new();
    reader.read_line(&mut request).ok()?;
    let mut length = 0;
    loop {
        let mut line = String::new();
        reader.read_line(&mut line).ok()?;
        let Some((name, value)) = line.split_once(':') else {
            break;
        };
        if name.eq_ignore_ascii_case("content-length") {
            length = value.trim().parse().ok()?;
        }
    }
    let (kind, body) = if request.starts_with("POST /film ") {
        let mut film = vec![0; length];
        reader.read_exact(&mut film).ok()?;
        // Another measure never sees half of it.
        let part = file.with_extension(std::process::id().to_string());
        fs::write(&part, film).ok()?;
        fs::rename(part, file).ok()?;
        ("text/plain", Vec::new())
    } else if request.starts_with("GET /film ") {
        ("video/webm", fs::read(file).ok()?)
    } else {
        ("text/html", PAGE.to_vec())
    };
    let length = body.len();
    let head = format!(
        "HTTP/1.1 200 OK\r\nContent-Type: {kind}\r\nContent-Length: {length}\r\n\
         Connection: close\r\n\r\n"
    );
    let mut stream = reader.into_inner();
    stream.write_all(head.as_bytes()).ok()?;
    stream.write_all(&body).ok()
}
