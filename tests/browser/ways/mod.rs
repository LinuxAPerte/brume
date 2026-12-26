//! Every way that we know by which a page reaches another machine. Each one leads to a door of its own of a
//! tracker, which notes who opened a connection and who asked something. A blocked tracker must see neither: a
//! connection alone gives it the address of the user, and the time of the visit.

pub mod hints;

use std::{
    fmt::Write as _,
    io::{Read, Write as _},
    net::{Ipv4Addr, TcpListener, TcpStream, UdpSocket},
    sync::{
        Arc,
        atomic::{AtomicUsize, Ordering},
    },
    thread,
    time::Duration,
};

use super::server::{Answer, Site};

/// The filter that stops all of them.
pub const FILTER: &str = "||tracker.localhost^";

/// Name of each way, and what the page holds. `URL` is the address of its door, `DOOR` the same without the scheme.
const WAYS: &[(&str, &str)] = &[
    ("script", "<script src='URL'></script>"),
    ("image", "<img src='URL'>"),
    ("style", "<link rel=stylesheet href='URL'>"),
    ("import", "<style>@import url('URL');</style>"),
    ("preload", "<link rel=preload as=script href='URL'>"),
    ("module-preload", "<link rel=modulepreload href='URL'>"),
    ("prefetch", "<link rel=prefetch href='URL'>"),
    ("preconnect", "<link rel=preconnect href='URL'>"),
    ("icon", "<link rel=icon href='URL'>"),
    ("manifest", "<link rel=manifest href='URL'>"),
    ("fetch", "<script>fetch('URL').catch(() => {})</script>"),
    ("beacon", "<script>navigator.sendBeacon('URL', 'x')</script>"),
    (
        "keep-alive",
        "<script>fetch('URL', { keepalive: true, mode: 'no-cors' }).catch(() => {})</script>",
    ),
    (
        "fetch-later",
        "<script>try { fetchLater('URL', { activateAfter: 0 }) } catch {}</script>",
    ),
    (
        "event-source",
        "<script>new EventSource('URL').onerror = (event) => event.target.close()</script>",
    ),
    ("socket", "<script>new WebSocket('ws://DOOR')</script>"),
    ("ping", "<iframe name=pinged></iframe><a ping='URL' href='/pinged' target=pinged></a><script>document.querySelector('a').click()</script>"),
    (
        "speculation-prefetch",
        "<script type=speculationrules>{ \"prefetch\": [{ \"urls\": [\"URL\"], \"eagerness\": \"immediate\" }] }</script>",
    ),
    (
        "speculation-prerender",
        "<script type=speculationrules>{ \"prerender\": [{ \"urls\": [\"URL\"], \"eagerness\": \"immediate\" }] }</script>",
    ),
    ("prerender", "<link rel=prerender href='URL'>"),
    ("prerendered-script", ""),
    ("prerendered-preconnect", ""),
    ("header-preload", ""),
    // Announced before the page. Chromium only listens to it in HTTP/2, see `hints`.
    ("early-preload", ""),
    ("early-preconnect", ""),
    ("header-preconnect", ""),
    ("policy-report", ""),
    ("other-site-frame", ""),
    ("other-site-socket", ""),
    (
        "written-frame",
        "<iframe srcdoc=\"<script src='URL'></script>\"></iframe>",
    ),
    (
        "written-frame-preconnect",
        "<iframe srcdoc=\"<link rel=preconnect href='URL'>\"></iframe>",
    ),
    (
        "blank-frame",
        "<script>blank().eval(`fetch('URL', { mode: 'no-cors' }).catch(() => {})`)</script>",
    ),
    (
        "blank-frame-socket",
        "<script>blank().eval(`new WebSocket('ws://DOOR')`)</script>",
    ),
    (
        "worker",
        "<script>new Worker(code(`fetch('URL', { mode: 'no-cors' })`))</script>",
    ),
    (
        "worker-socket",
        "<script>new Worker(code(`new WebSocket('ws://DOOR')`))</script>",
    ),
    (
        "shared-worker",
        "<script>new SharedWorker(code(`fetch('URL', { mode: 'no-cors' })`))</script>",
    ),
    (
        "shared-worker-socket",
        "<script>new SharedWorker(code(`new WebSocket('ws://DOOR')`))</script>",
    ),
    ("service-worker", ""),
    ("service-worker-socket", ""),
    (
        "transport",
        "<script>try { const t = new WebTransport('https://DOOR'); t.ready.catch(() => {}); t.closed.catch(() => {}) } catch {}</script>",
    ),
    (
        "sign-in",
        "<script>navigator.credentials?.get({ identity: { providers: [{ configURL: 'URL', clientId: 'x', nonce: 'y' }] } })
          .catch(() => {})</script>",
    ),
    (
        "payment",
        "<script>try { new PaymentRequest([{ supportedMethods: 'URL' }], { total: { label: 'x', amount: { currency: 'EUR',
          value: '1' } } }).canMakePayment().catch(() => {}) } catch {}</script>",
    ),
    (
        "call-relay",
        "<script>try { const c = new RTCPeerConnection({ iceServers: [{ urls: 'turn:HOST?transport=tcp', username: 'x',
          credential: 'y' }] }); c.createDataChannel('x'); c.createOffer().then((offer) => c.setLocalDescription(offer))
          } catch {}</script>",
    ),
    (
        "call",
        "<script>try { const c = new RTCPeerConnection({ iceServers: [{ urls: 'stun:HOST' }] }); c.createDataChannel('x');
          c.createOffer().then((offer) => c.setLocalDescription(offer)) } catch {}</script>",
    ),
];

/// These two do not use TCP.
const DATAGRAMS: &[&str] = &["transport", "call"];

const TOOLS: &str = "<!doctype html><title>Ways</title><body><script>
const code = (text) => URL.createObjectURL(new Blob([text], { type: 'text/javascript' }));
const blank = () => document.body.appendChild(document.createElement('iframe')).contentWindow;
</script>
<script type=speculationrules>{ \"prerender\": [{ \"urls\": [\"/prerendered\"], \"eagerness\": \"immediate\" }] }</script>
<script>navigator.serviceWorker.register('/service.js').catch(() => {})</script>";

pub struct Door {
    name: &'static str,
    port: u16,
    connections: Arc<AtomicUsize>,
    requests: Arc<AtomicUsize>,
}

impl Door {
    pub fn open(name: &'static str) -> Self {
        let (connections, requests) = <(Arc<AtomicUsize>, Arc<AtomicUsize>)>::default();
        let (all, asked) = (connections.clone(), requests.clone());
        let port = if DATAGRAMS.contains(&name) {
            let socket = UdpSocket::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
            let port = socket.local_addr().unwrap().port();
            thread::spawn(move || {
                while socket.recv_from(&mut [0; 2048]).is_ok() {
                    all.fetch_add(1, Ordering::Relaxed);
                }
            });
            port
        } else {
            let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
            let port = listener.local_addr().unwrap().port();
            thread::spawn(move || {
                for visitor in listener.incoming().flatten() {
                    all.fetch_add(1, Ordering::Relaxed);
                    let asked = asked.clone();
                    thread::spawn(move || receive(visitor, &asked));
                }
            });
            port
        };
        Self {
            name,
            port,
            connections,
            requests,
        }
    }

    pub fn address(&self) -> String {
        format!("tracker.localhost:{}/{}", self.port, self.name)
    }

    fn visit(&self) -> Option<Visit> {
        let connections = self.connections.load(Ordering::Relaxed);
        let requests = self.requests.load(Ordering::Relaxed);
        (connections > 0).then_some(Visit {
            name: self.name,
            requests,
        })
    }
}

fn receive(mut visitor: TcpStream, asked: &AtomicUsize) {
    let _ = visitor.set_read_timeout(Some(Duration::from_secs(20)));
    let mut start = [0; 2048];
    let size = visitor.read(&mut start).unwrap_or(0);
    if [&b"GET "[..], b"POST ", b"OPTIONS "]
        .iter()
        .any(|method| start[..size].starts_with(method))
    {
        asked.fetch_add(1, Ordering::Relaxed);
        let _ = visitor.write_all(
            b"HTTP/1.1 200 OK\r\nContent-Type: text/javascript\r\nAccess-Control-Allow-Origin: *\r\n\
              Content-Length: 0\r\nConnection: close\r\n\r\n",
        );
    }
}

/// What the tracker has seen at one door.
#[derive(Debug, Clone, PartialEq)]
pub struct Visit {
    pub name: &'static str,
    /// Zero when it was only a connection.
    pub requests: usize,
}

pub fn visits(doors: &[Door]) -> Vec<Visit> {
    doors.iter().filter_map(Door::visit).collect()
}

/// The names of the ways that led to the tracker, for a message.
pub fn names(visits: &[Visit]) -> Vec<String> {
    let name = |visit: &Visit| match visit.requests {
        0 => format!("{} (connection)", visit.name),
        _ => visit.name.to_owned(),
    };
    visits.iter().map(name).collect()
}

/// The doors of the tracker, and a site whose page tries them all.
pub fn open() -> (Vec<Door>, Site) {
    let doors: Vec<_> = WAYS.iter().map(|(name, _)| Door::open(name)).collect();
    let door = |name: &str| {
        doors
            .iter()
            .find(|door| door.name == name)
            .unwrap()
            .address()
    };
    let mut page = TOOLS.to_owned();
    for (door, (_, html)) in doors.iter().zip(WAYS) {
        let address = door.address();
        let html = html
            .replace("URL", &format!("http://{address}"))
            .replace("DOOR", &address)
            .replace("HOST", address.split('/').next().unwrap());
        page.push_str(&html);
    }
    write!(
        page,
        "<script>document.write(`<iframe src='http://localhost:${{location.port}}/frame'></iframe>`)</script>"
    )
    .unwrap();
    let headers = format!(
        "Link: <http://{}>; rel=preload; as=script\r\nLink: <http://{}>; rel=preconnect\r\n\
         Content-Security-Policy-Report-Only: img-src 'none'; report-uri http://{}\r\n",
        door("header-preload"),
        door("header-preconnect"),
        door("policy-report"),
    );
    let early = format!(
        "HTTP/1.1 103 Early Hints\r\nLink: <http://{}>; rel=preload; as=script\r\nLink: <http://{}>; rel=preconnect\r\n\r\n",
        door("early-preload"),
        door("early-preconnect"),
    );
    let prerendered = format!(
        "<script src='http://{}'></script><link rel=preconnect href='http://{}'>",
        door("prerendered-script"),
        door("prerendered-preconnect"),
    );
    let frame = format!(
        "<script src='http://{}'></script><script>new WebSocket('ws://{}')</script>",
        door("other-site-frame"),
        door("other-site-socket"),
    );
    let service = format!(
        "fetch('http://{}', {{ mode: 'no-cors' }}).catch(() => {{}}); new WebSocket('ws://{}')",
        door("service-worker"),
        door("service-worker-socket"),
    );
    let site = Site::start(&[
        ("/", Answer::Headed(keep(early), keep(headers), keep(page))),
        ("/prerendered", Answer::Page(keep(prerendered))),
        ("/frame", Answer::Page(keep(frame))),
        ("/service.js", Answer::Script(keep(service))),
    ]);
    (doors, site)
}

/// The answers of a site last as long as the tests.
pub fn keep(text: String) -> &'static str {
    Box::leak(text.into_boxed_str())
}

/// What a test proves nothing about: the page did not even take this way when nobody stopped it.
pub fn untried(free: &[Visit]) -> Vec<&'static str> {
    let is_known = |name: &&str| free.iter().any(|visit| visit.name == *name);
    let names = WAYS.iter().map(|(name, _)| *name);
    names.filter(|name| !is_known(name)).collect()
}
