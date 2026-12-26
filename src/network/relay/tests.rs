use std::{sync::mpsc, time::Instant};

use super::*;

/// A server that repeats what it receives, and counts its clients.
fn echo() -> (SocketAddr, mpsc::Receiver<()>) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let address = listener.local_addr().unwrap();
    let (sender, clients) = mpsc::channel();
    thread::spawn(move || {
        for client in listener.incoming() {
            let mut client = client.unwrap();
            let _ = sender.send(());
            thread::spawn(move || io::copy(&mut client.try_clone().unwrap(), &mut client));
        }
    });
    (address, clients)
}

/// Asks the relay for `host`, and gives the code of its answer.
fn ask(relay: SocketAddr, host: &str, port: u16) -> (TcpStream, u8) {
    let mut stream = TcpStream::connect(relay).unwrap();
    stream
        .set_read_timeout(Some(Duration::from_secs(5)))
        .unwrap();
    stream.write_all(&[5, 1, 0]).unwrap();
    let mut method = [0; 2];
    stream.read_exact(&mut method).unwrap();
    assert_eq!(method, [5, 0]);
    let mut request = vec![5, 1, 0, 3, host.len() as u8];
    request.extend(host.as_bytes());
    request.extend(port.to_be_bytes());
    stream.write_all(&request).unwrap();
    let mut answer = [0; 10];
    stream.read_exact(&mut answer).unwrap();
    (stream, answer[1])
}

fn repeats(mut stream: &TcpStream) -> bool {
    let mut answer = [0; 4];
    stream.write_all(b"ping").is_ok()
        && stream.read_exact(&mut answer).is_ok()
        && &answer == b"ping"
}

#[test]
fn the_cut_closes_what_was_open_and_refuses_the_rest() {
    let (server, clients) = echo();
    let (sender, refused) = mpsc::channel();
    let relay = Relay::start(None, move |host| sender.send(host).unwrap()).unwrap();
    let (open, code) = ask(relay.address, "127.0.0.1", server.port());
    assert_eq!(code, ACCEPTED);
    assert!(repeats(&open));
    clients.recv_timeout(Duration::from_secs(5)).unwrap();

    relay.cut();

    assert!(!repeats(&open));
    let (_, code) = ask(relay.address, "localhost", server.port());
    assert_eq!(code, FORBIDDEN);
    let host = refused.recv_timeout(Duration::from_secs(5)).unwrap();
    assert_eq!(host, "localhost");
    assert!(clients.recv_timeout(Duration::from_millis(200)).is_err());
}

#[test]
fn the_cut_holds_when_the_connection_to_the_site_stays_open() {
    let (server, _clients) = echo();
    let relay = Relay::start(None, |_| {}).unwrap();
    let (open, _) = ask(relay.address, "127.0.0.1", server.port());
    assert!(repeats(&open));

    let mut wires = relay.shared.wires();
    assert_eq!(wires.open.len(), 2);
    let _site = wires.open.remove(0);
    wires.cut();
    drop(wires);

    assert!(!repeats(&open));
}

#[test]
fn the_cut_leaves_the_site_even_if_the_page_reads_nothing() {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let relay = Relay::start(None, |_| {}).unwrap();
    let (_open, _) = ask(
        relay.address,
        "127.0.0.1",
        listener.local_addr().unwrap().port(),
    );
    let mut site = listener.accept().unwrap().0;
    let wait = Duration::from_secs(2);
    site.set_write_timeout(Some(wait)).unwrap();
    let mut fill = || while site.write(&[0; 65536]).is_ok() {};
    fill();

    relay.cut();

    let start = Instant::now();
    fill();
    assert!(start.elapsed() < wait);
}

#[test]
fn a_connection_that_the_site_breaks_ends_for_the_page_too() {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let relay = Relay::start(None, |_| {}).unwrap();
    let port = listener.local_addr().unwrap().port();
    let (mut open, _) = ask(relay.address, "127.0.0.1", port);
    let site = listener.accept().unwrap().0;
    open.write_all(b"ping").unwrap();
    assert_eq!(site.peek(&mut [0; 4]).unwrap(), 4);

    // Closed before it has read everything, it breaks the connection.
    drop(site);

    let start = Instant::now();
    assert!(!matches!(open.read(&mut [0]), Ok(1..)));
    assert!(start.elapsed() < Duration::from_secs(4));
}

#[test]
fn a_connection_that_ends_during_the_cut_is_closed() {
    let (server, _clients) = echo();
    let mut wires = Wires::default();
    wires.cut();
    let late = Arc::new(TcpStream::connect(server).unwrap());
    assert!(wires.add(&late, Shutdown::Both).is_err());
    assert!(!repeats(&late));
}

#[test]
fn another_proxy_stays_on_the_way() {
    let (server, _clients) = echo();
    let first = Relay::start(None, |_| {}).unwrap();
    let second = Relay::start(Some(first.address), |_| {}).unwrap();
    let (stream, code) = ask(second.address, "127.0.0.1", server.port());
    assert_eq!(code, ACCEPTED);
    assert!(repeats(&stream));

    // Without it, nothing takes another way.
    drop(first);
    let (_, code) = ask(second.address, "127.0.0.1", server.port());
    assert_eq!(code, UNREACHABLE);
}

/// Sends a few bytes, then loses the connection or closes it as usual, after `wait`.
#[cfg(target_os = "linux")]
fn sender(is_lost: bool, wait: Duration) -> SocketAddr {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let address = listener.local_addr().unwrap();
    thread::spawn(move || {
        let mut client = listener.accept().unwrap().0;
        client.write_all(b"part").unwrap();
        thread::sleep(wait);
        if is_lost {
            socket::break_at_close(&client);
        }
    });
    address
}

#[test]
#[cfg(target_os = "linux")]
fn a_lost_connection_does_not_look_ended() {
    let relay = Relay::start(None, |_| {}).unwrap();
    for is_lost in [false, true] {
        let server = sender(is_lost, Duration::from_millis(200));
        let (mut stream, _) = ask(relay.address, "127.0.0.1", server.port());
        let mut received = Vec::new();
        assert_eq!(stream.read_to_end(&mut received).is_err(), is_lost);
        assert_eq!(received, b"part");
    }
}

#[test]
#[cfg(target_os = "linux")]
fn what_the_cut_stops_does_not_look_ended() {
    let relay = Relay::start(None, |_| {}).unwrap();
    let server = sender(false, Duration::from_secs(5));
    let (mut stream, _) = ask(relay.address, "127.0.0.1", server.port());
    let mut received = [0; 4];
    stream.read_exact(&mut received).unwrap();
    relay.cut();
    assert!(stream.read(&mut received).is_err());
}

#[test]
fn one_page_does_not_take_every_connection_of_the_browser() {
    let (server, _clients) = echo();
    let relay = Relay::start(None, |_| {}).unwrap();
    let mut open: Vec<_> = (0..MAX_CLIENTS)
        .map(|_| ask(relay.address, "127.0.0.1", server.port()))
        .collect();
    assert!(open.iter().all(|(_, code)| *code == ACCEPTED));

    let mut refused = TcpStream::connect(relay.address).unwrap();
    refused
        .set_read_timeout(Some(Duration::from_secs(5)))
        .unwrap();
    let _ = refused.write_all(&[5, 1, 0]);
    assert!(!matches!(refused.read(&mut [0; 2]), Ok(1..)));

    // A place that is given back can be used again.
    open.truncate(MAX_CLIENTS / 2);
    let limit = Instant::now() + Duration::from_secs(5);
    let is_served = || {
        let mut next = TcpStream::connect(relay.address).unwrap();
        next.set_read_timeout(Some(Duration::from_secs(1))).unwrap();
        next.write_all(&[5, 1, 0]).is_ok() && next.read_exact(&mut [0; 2]).is_ok()
    };
    while !is_served() {
        assert!(Instant::now() < limit, "the relay stays closed");
        thread::sleep(Duration::from_millis(50));
    }
    assert!(open.iter().all(|(stream, _)| repeats(stream)));
}
