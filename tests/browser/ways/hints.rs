//! A site that speaks HTTP/2, and announces what its page needs before the page itself (status 103). The engine
//! only listens to this announce in HTTP/2 and HTTP/3. Every request receives the same page.

use std::{
    io::{Read, Write},
    net::{Ipv4Addr, TcpListener, TcpStream},
    sync::Arc,
    thread,
    time::Duration,
};

use rustls::{ServerConfig, ServerConnection, StreamOwned};

const DATA: u8 = 0;
const HEADERS: u8 = 1;
const SETTINGS: u8 = 4;
const PING: u8 = 6;

const END_OF_STREAM: u8 = 1;
const ACKNOWLEDGED: u8 = 1;
const END_OF_HEADERS: u8 = 4;

/// Name and value of a header.
type Header = (&'static str, String);

/// Starts the site and returns its port. It lasts as long as the tests.
pub fn announce(tls: &ServerConfig, hints: Vec<Header>, headers: Vec<Header>, page: String) -> u16 {
    let mut tls = tls.clone();
    tls.alpn_protocols = vec![b"h2".to_vec()];
    let tls = Arc::new(tls);
    let answer = Arc::new((block("103", &hints), block("200", &headers), page));
    let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
    let port = listener.local_addr().unwrap().port();
    thread::spawn(move || {
        for visitor in listener.incoming().flatten() {
            let (tls, answer) = (tls.clone(), answer.clone());
            // Browsers often leave without a word.
            thread::spawn(move || talk(visitor, tls, &answer).unwrap_or_default());
        }
    });
    port
}

fn talk(
    visitor: TcpStream,
    tls: Arc<ServerConfig>,
    (hints, headers, page): &(Vec<u8>, Vec<u8>, String),
) -> std::io::Result<()> {
    let session = ServerConnection::new(tls).map_err(std::io::Error::other)?;
    let mut visitor = StreamOwned::new(session, visitor);
    visitor.read_exact(&mut [0; "PRI * HTTP/2.0\r\n\r\nSM\r\n\r\n".len()])?;
    send(&mut visitor, SETTINGS, 0, 0, &[])?;
    loop {
        let mut start = [0; 9];
        visitor.read_exact(&mut start)?;
        let size = u32::from_be_bytes([0, start[0], start[1], start[2]]) as usize;
        let (kind, flags) = (start[3], start[4]);
        let stream = u32::from_be_bytes(start[5..].try_into().unwrap());
        let mut content = vec![0; size];
        visitor.read_exact(&mut content)?;
        match kind {
            SETTINGS if flags & ACKNOWLEDGED == 0 => {
                send(&mut visitor, SETTINGS, ACKNOWLEDGED, 0, &[])?;
            }
            PING if flags & ACKNOWLEDGED == 0 => {
                send(&mut visitor, PING, ACKNOWLEDGED, 0, &content)?;
            }
            HEADERS => {
                send(&mut visitor, HEADERS, END_OF_HEADERS, stream, hints)?;
                // The page is slow, which is what the announce is for.
                thread::sleep(Duration::from_millis(500));
                send(&mut visitor, HEADERS, END_OF_HEADERS, stream, headers)?;
                send(&mut visitor, DATA, END_OF_STREAM, stream, page.as_bytes())?;
            }
            _ => {}
        }
    }
}

fn send(
    visitor: &mut impl Write,
    kind: u8,
    flags: u8,
    stream: u32,
    content: &[u8],
) -> std::io::Result<()> {
    let mut frame = (content.len() as u32).to_be_bytes()[1..].to_vec();
    frame.extend([kind, flags]);
    frame.extend(stream.to_be_bytes());
    frame.extend(content);
    visitor.write_all(&frame)?;
    visitor.flush()
}

/// Headers written in full, without the tables of the protocol.
fn block(status: &str, headers: &[Header]) -> Vec<u8> {
    let mut block = Vec::new();
    let status = (":status", status.to_owned());
    for (name, value) in std::iter::once(&status).chain(headers) {
        block.push(0);
        for text in [name, value.as_str()] {
            // Sizes above 126 go on in the next bytes, seven bits at a time.
            let mut rest = text.len();
            if rest < 127 {
                block.push(rest as u8);
            } else {
                block.push(127);
                rest -= 127;
                while rest > 127 {
                    block.push((rest % 128) as u8 | 128);
                    rest /= 128;
                }
                block.push(rest as u8);
            }
            block.extend(text.as_bytes());
        }
    }
    block
}
