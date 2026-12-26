//! Pages served by this program: the links to the sites, the page put in front of the others, and a long
//! page to come back to.

use std::{
    io::{BufRead, BufReader, Write},
    net::{Ipv4Addr, SocketAddr, TcpListener, TcpStream},
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    thread::{self, JoinHandle},
};

/// Colour of the page in front, that no other page has.
pub const FRONT: [u8; 3] = [255, 0, 255];

pub struct Site {
    address: SocketAddr,
    is_over: Arc<AtomicBool>,
    server: JoinHandle<()>,
}

impl Site {
    pub fn serve(links: &'static [&str]) -> Self {
        let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).expect("a port is free");
        let address = listener.local_addr().expect("the port is known");
        let is_over = Arc::new(AtomicBool::new(false));
        let stop = is_over.clone();
        let server = thread::spawn(move || {
            for stream in listener.incoming().flatten() {
                if stop.load(Ordering::Relaxed) {
                    break;
                }
                // The browsers open connections in advance, and some never carry a request.
                thread::spawn(move || answer(stream, links));
            }
        });
        Self {
            address,
            is_over,
            server,
        }
    }

    pub fn page(&self, name: &str) -> String {
        format!("http://{}/{name}", self.address)
    }

    /// Closes the port: from now on, every connection is refused.
    pub fn stop(self) {
        self.is_over.store(true, Ordering::Relaxed);
        // The server looks at the order when a connection comes.
        let _ = TcpStream::connect(self.address);
        self.server.join().expect("the server ends");
    }
}

fn answer(mut stream: TcpStream, links: &[&str]) -> Option<()> {
    let mut lines = BufReader::new(stream.try_clone().ok()?).lines();
    let request = lines.next()?.ok()?;
    while !lines.next()?.ok()?.is_empty() {}
    let (status, body) = match request.split(' ').nth(1)? {
        "/links" => {
            let link = |link: &&str| format!("<p><a href=\"{link}\">{link}</a></p>");
            ("200 OK", links.iter().map(link).collect())
        }
        "/front" => {
            let [red, green, blue] = FRONT;
            let color = format!("rgb({red} {green} {blue})");
            (
                "200 OK",
                format!("<style>html {{ background: {color} }}</style>"),
            )
        }
        "/page" => {
            let block = |number| {
                format!(
                    "<h2>Part {number}</h2><p style=\"background: #00f; color: white; padding: 40px\">\
                     Block {number} with a few words, as pages have many of them.</p>"
                )
            };
            ("200 OK", (1..=60).map(block).collect())
        }
        _ => ("404 Not Found", String::new()),
    };
    let page = format!("<!doctype html><meta charset=utf-8><title>Page</title>{body}");
    let length = page.len();
    write!(
        stream,
        "HTTP/1.1 {status}\r\nContent-Type: text/html\r\nContent-Length: {length}\r\n\
         Connection: close\r\n\r\n{page}"
    )
    .ok()
}
