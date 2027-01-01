//! An online editor that saves by itself, at the address of another site, while "Hold what is typed" is on.

use std::{
    net::{Ipv4Addr, TcpListener},
    sync::{Arc, Mutex},
    thread,
};

use serde_json::json;

use crate::{
    harness::{profile::Profile, wait_until},
    sealed::{EMAIL, allow, page, stopped, type_in},
    server::{Answer::*, Site},
};

/// Everything is saved after each change, in the four ways of a page. The engine refuses a beacon while 64 KB are on their
/// way: it leaves once the hand rests.
const EDITOR: &str = "<input id=title placeholder=Title>
    <textarea id=text rows=4 cols=60></textarea>
    <div id=rich contenteditable style='border:1px solid;min-height:40px'></div>
    <input id=share type=email placeholder='Share with'><script>
    const all = () => [title.value, text.value, rich.innerText].join(' | ');
    const socket = new WebSocket('SOCKET');
    addEventListener('input', () => {
      fetch('OTHER/fetch', { method: 'POST', body: all() }).catch(() => {});
      const request = new XMLHttpRequest();
      request.open('POST', 'OTHER/xhr');
      request.send(all());
      clearTimeout(window.rest);
      window.rest = setTimeout(() => navigator.sendBeacon('OTHER/beacon', all()), 200);
      socket.send(all());
      if (share.value) post('/share', share.value);
    });
    </script>";
const TEXT: &str =
    "Réunion du 4 janvier : écrire à lea.petit@example.org, puis appeler le 06 12 34 56 78. ";

/// A server that keeps every message.
fn listen() -> (u16, Arc<Mutex<Vec<String>>>) {
    let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
    let port = listener.local_addr().unwrap().port();
    let received = Arc::new(Mutex::new(Vec::new()));
    let kept = received.clone();
    thread::spawn(move || {
        let mut socket = tungstenite::accept(listener.accept().unwrap().0).unwrap();
        while let Ok(message) = socket.read() {
            if let Ok(text) = message.to_text() {
                kept.lock().unwrap().push(text.to_owned());
            }
        }
    });
    (port, received)
}

#[test]
fn an_editor_saves_by_itself_on_another_site() {
    let empty = Reply("204 No Content", "");
    let other = Site::start(&[
        ("/fetch", empty),
        ("/xhr", empty),
        ("/beacon", empty),
        ("/share", empty),
    ]);
    let (port, messages) = listen();
    let editor = EDITOR.replace("SOCKET", &format!("ws://localhost:{port}"));
    let site = Site::start(&[("/", Page(page(&other, &editor)))]);
    let profile = Profile::new("", json!({}));
    let browser = profile.start_at(&site.url("/"));
    let view = browser.loaded(&site.url("/"));

    type_in(&view, "#title", "Compte rendu");
    type_in(&view, "#text", &TEXT.repeat(20));
    type_in(&view, "#rich", TEXT);
    let all = view.eval("all()");
    let all = all.as_str().unwrap();
    assert!(all.len() > 1800 && all.starts_with("Compte rendu | Réunion"));
    // Requests that leave together may arrive in another order.
    let has_received = |path: &str, text: &str| {
        let mut requests = other.requests().into_iter();
        requests.any(|request| request.path == path && request.body == text.as_bytes())
    };
    for path in ["/fetch", "/xhr", "/beacon"] {
        wait_until(path, || has_received(path, all));
    }
    wait_until("the socket", || {
        messages.lock().unwrap().last().map(String::as_str) == Some(all)
    });
    assert_eq!(
        browser.get("S.page.sealed"),
        json!([]),
        "nothing is held back"
    );

    // An address in a field of its own is held back, and nothing else. One answer is enough for this site.
    type_in(&view, "#share", EMAIL);
    assert_eq!(stopped(&browser), json!(["localhost", "email"]));
    assert_eq!(other.count("/share"), 0);
    type_in(&view, "#text", "Suite. ");
    wait_until("the text is saved while an address is held back", || {
        has_received("/fetch", view.eval("all()").as_str().unwrap())
    });
    assert_eq!(browser.get("S.page.sealed.length"), json!(1));
    allow(&browser);
    browser.until("!S.page.sealed.length");
    view.call("Input.insertText", json!({ "text": "Fin." }));
    view.eval("dispatchEvent(new Event('input'))");
    wait_until("the shared address leaves", || {
        has_received("/share", EMAIL)
    });
    browser.close_anyway();
}
