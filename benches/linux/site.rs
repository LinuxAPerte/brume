//! The pages of the measure, served by this computer. Each address of the loop is another site for the engine.

use std::{
    io::{BufRead, BufReader, Write},
    net::{Ipv4Addr, TcpListener, TcpStream},
    sync::{
        Arc,
        atomic::{AtomicUsize, Ordering},
    },
    thread,
};

use crate::screen::Color;

/// The page the first time, then each time it is asked again.
pub const FIRST: Color = [0x2a, 0x9d, 0x3f];
pub const AGAIN: Color = [0x9d, 0x2a, 0x8c];

pub struct Site {
    port: u16,
    visits: Arc<AtomicUsize>,
}

impl Site {
    pub fn start() -> Self {
        let listener = TcpListener::bind((Ipv4Addr::UNSPECIFIED, 0)).unwrap();
        let port = listener.local_addr().unwrap().port();
        let visits = Arc::new(AtomicUsize::new(0));
        let count = visits.clone();
        thread::spawn(move || {
            for stream in listener.incoming().flatten() {
                let count = count.clone();
                thread::spawn(move || answer(&stream, &count));
            }
        });
        Self { port, visits }
    }

    /// The same page on another site for each number.
    pub fn page(&self, number: u8) -> String {
        format!("http://127.0.0.{}:{}/colored", number + 1, self.port)
    }

    pub fn empty(&self) -> String {
        format!("http://127.0.0.1:{}/empty", self.port)
    }

    /// The next visit is the first one, or not.
    pub fn expect(&self, is_first: bool) {
        self.visits.store(usize::from(!is_first), Ordering::Relaxed);
    }

    pub fn visits(&self) -> usize {
        self.visits.load(Ordering::Relaxed)
    }
}

fn answer(mut stream: &TcpStream, visits: &AtomicUsize) -> Option<()> {
    let mut lines = BufReader::new(stream).lines();
    loop {
        let request = lines.next()?.ok()?;
        while !lines.next()?.ok()?.is_empty() {}
        let body = if request.contains(" /colored ") {
            let [red, green, blue] = match visits.fetch_add(1, Ordering::Relaxed) {
                0 => FIRST,
                _ => AGAIN,
            };
            // Enough text for a real page, all of it below the first screen.
            let text = "<p>The mist comes back every evening over the pontoon.".repeat(400);
            format!(
                "<!doctype html><title>Measure</title><body style='margin:0;background:rgb({red} {green} {blue})'>\
                 <div style='height:100vh'></div>{text}"
            )
        } else if request.contains(" /empty ") {
            "<!doctype html><title>Empty</title>".to_owned()
        } else {
            String::new()
        };
        let head = "HTTP/1.1 200 OK\r\nContent-Type: text/html\r\nCache-Control: no-store\r\n";
        let answer = format!("{head}Content-Length: {}\r\n\r\n{body}", body.len());
        stream.write_all(answer.as_bytes()).ok()?;
    }
}
