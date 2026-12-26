//! A local server with the pages to open. They report how long it took to draw them.

use std::{
    io::{BufRead, BufReader, Write},
    net::{Ipv4Addr, SocketAddr, TcpListener, TcpStream},
    sync::mpsc::{Receiver, Sender, channel},
    thread,
    time::{Duration, SystemTime, UNIX_EPOCH},
};

/// The link opens the next page in a new tab. The address tells when it was asked for.
const SCRIPT: &str = "
    const link = document.querySelector('a');
    const next = Number(location.pathname.split('/').pop()) + 1;
    link.href = `/page/${next}`;
    link.addEventListener('click', () => { link.href = `/page/${next}?since=${Date.now()}`; });
    const since = Number(new URLSearchParams(location.search).get('since'));
    requestAnimationFrame(() => requestAnimationFrame(() => {
      fetch(`/drawn/${Date.now() - since}`);
    }));
";

pub struct Pages {
    address: SocketAddr,
    drawn: Receiver<f64>,
}

impl Pages {
    pub fn serve() -> Self {
        let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).expect("a port is free");
        let address = listener.local_addr().expect("the port is known");
        let (sender, drawn) = channel();
        thread::spawn(move || {
            for stream in listener.incoming().flatten() {
                let sender = sender.clone();
                // The browsers open connections in advance, and some never carry a request.
                thread::spawn(move || answer(stream, &sender));
            }
        });
        Self { address, drawn }
    }

    /// Address of the first page, asked for now.
    pub fn first(&self) -> String {
        self.address_of(1)
    }

    pub fn address_of(&self, page: usize) -> String {
        let now = SystemTime::now().duration_since(UNIX_EPOCH);
        let now = now.expect("the clock is right").as_millis();
        format!("http://{}/page/{page}?since={now}", self.address)
    }

    /// Waits for the next page to be drawn, and returns how long it took, in milliseconds.
    pub fn drawn(&self) -> f64 {
        self.drawn
            .recv_timeout(Duration::from_secs(60))
            .expect("the page is drawn")
    }
}

fn answer(mut stream: TcpStream, drawn: &Sender<f64>) -> Option<()> {
    let mut lines = BufReader::new(stream.try_clone().ok()?).lines();
    let request = lines.next()?.ok()?;
    while !lines.next()?.ok()?.is_empty() {}
    let path = request.split(' ').nth(1)?;
    let (status, body) = if path.starts_with("/page/") {
        let text = "<p>A paragraph with a few words, as pages have many of them.</p>".repeat(200);
        let page =
            "<!doctype html><meta charset=utf-8><title>Page</title><a target=_blank>Next</a>";
        ("200 OK", format!("{page}{text}<script>{SCRIPT}</script>"))
    } else if let Some(duration) = path.strip_prefix("/drawn/") {
        drawn.send(duration.parse().ok()?).ok()?;
        ("200 OK", String::new())
    } else {
        ("404 Not Found", String::new())
    };
    let length = body.len();
    write!(
        stream,
        "HTTP/1.1 {status}\r\nContent-Type: text/html\r\nContent-Length: {length}\r\n\
         Cache-Control: no-store\r\nConnection: close\r\n\r\n{body}"
    )
    .ok()
}
