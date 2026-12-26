//! A file whose end is missing must never look received, in a tab as in a bubble.

use std::{
    io::{BufRead, BufReader, Write},
    net::{SocketAddr, TcpListener, TcpStream},
    sync::{Arc, Mutex},
    thread,
    time::Duration,
};

use serde_json::json;

use crate::{
    PAPER,
    desk::{Desk, GESTURE},
    harness::wait_until,
};

/// The colors of the two warnings, and how many points of each one an icon has.
const DANGER: [u8; 3] = [0xb3, 0x26, 0x1e];
const DOUBT: [u8; 3] = [0x17, 0x30, 0xc4];
const ICON: usize = 136;

const FILES: [&str; 8] = [
    "whole",
    "empty",
    "lost",
    "short",
    "lost-without-size",
    "closed-without-size",
    "packed-short",
    "missing-piece",
];

/// Asks for every file at the first click. Each one has its frame, or the next one would replace it.
const PAGE: &str = "<!doctype html><title>Files</title><body><script>
onclick = () => {
    onclick = null;
    for (const name of FILES) document.body.append(Object.assign(document.createElement('iframe'), { src: name }));
};
fetch('/ready');
</script>";

/// Asks for one file at each click. The first one keeps the closed tab until the second one is answered.
const TWO_CLICKS: &str = "<!doctype html><title>Files</title><body><script>
const names = ['slow', 'late'];
onclick = (event) => {
    if (!event.isTrusted || names.length === 0) return;
    const link = Object.assign(document.createElement('a'), { href: names.shift(), download: '' });
    document.body.append(link);
    link.click();
};
fetch('/ready');
</script>";

/// Sends five files as soon as it is there, then one more at each click. The ones that wait for an answer keep their
/// connections: with more of them, the engine would have none left for the click. A link that is followed before the site
/// was asked for the one before takes its place: the page waits for the site.
const GENEROUS: &str = "<!doctype html><title>Files</title><body><script>
let count = 0;
const send = () => {
    const name = 'gift-' + count++;
    const link = Object.assign(document.createElement('a'), { href: name, download: '' });
    document.body.append(link);
    link.click();
    return fetch('/after-' + name);
};
onclick = (event) => {
    if (event.isTrusted) send();
};
(async () => {
    while (count < 5) await send();
    fetch('/ready');
})();
</script>";

/// Speaks HTTP by hand: a real server would not lie about what it sends.
struct Files {
    address: SocketAddr,
    asked: Arc<Mutex<Vec<String>>>,
}

impl Files {
    fn start() -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = listener.local_addr().unwrap();
        let asked = Arc::<Mutex<Vec<String>>>::default();
        let list = asked.clone();
        thread::spawn(move || {
            for stream in listener.incoming() {
                let list = list.clone();
                // A browser that closes too early is not a mistake of the test.
                thread::spawn(move || answer(stream.unwrap(), &list).ok());
            }
        });
        Self { address, asked }
    }

    fn count(&self, names: &[&str]) -> usize {
        let asked = self.asked.lock().unwrap();
        asked
            .iter()
            .filter(|name| names.contains(&name.as_str()))
            .count()
    }
}

fn answer(stream: TcpStream, list: &Mutex<Vec<String>>) -> std::io::Result<()> {
    // Without a buffer: what stays unread when the connection closes makes the system break it.
    let mut line = Vec::new();
    BufReader::with_capacity(1, &stream).read_until(b'\n', &mut line)?;
    let line = String::from_utf8_lossy(&line);
    let name = line.split([' ', '/']).nth(2).unwrap_or_default().to_owned();
    let is_first = {
        let mut list = list.lock().unwrap();
        list.push(name.clone());
        list.iter().filter(|known| **known == name).count() == 1
    };
    if !name.starts_with("lost") {
        let mut rest = BufReader::new(&stream).lines();
        while rest
            .next()
            .is_some_and(|line| line.is_ok_and(|line| !line.is_empty()))
        {}
    }

    if let Some(before) = name.strip_prefix("after-") {
        let is_asked = || list.lock().unwrap().iter().any(|known| known == before);
        wait_until(before, is_asked);
        return write(&stream, "Content-Type: text/plain", b"");
    }

    // A packed file with a first block of 50,000 bytes, which will not all come.
    let packed = b"\x1f\x8b\x08\0\0\0\0\0\0\x03\0\x50\xc3\xaf\x3c";
    let mut content = vec![b'x'; 1000];
    let (headers, start): (&str, &[u8]) = match name.as_str() {
        "page-then-short" if is_first => {
            return write(
                &stream,
                "Content-Type: text/html",
                b"<title>Page</title><script>onclick = () => open(location.href)</script>",
            );
        }
        "two-clicks" => return write(&stream, "Content-Type: text/html", TWO_CLICKS.as_bytes()),
        "generous" => return write(&stream, "Content-Type: text/html", GENEROUS.as_bytes()),
        "" => {
            let page = PAGE.replace("FILES", &format!("{FILES:?}"));
            return write(&stream, "Content-Type: text/html", page.as_bytes());
        }
        "whole" | "long-name" => ("Content-Length: 1000", b""),
        name if name.starts_with("gift") => ("Content-Length: 1000", b""),
        "empty" => {
            content.clear();
            ("Content-Length: 0", b"")
        }
        "lost" | "short" | "page-then-short" | "slow" | "late" => ("Content-Length: 100000", b""),
        "lost-without-size" | "closed-without-size" => ("Accept-Ranges: none", b""),
        "packed-short" => ("Content-Encoding: gzip\r\nContent-Length: 50023", packed),
        "missing-piece" => ("Transfer-Encoding: chunked", b"3e8\r\n"),
        _ => return write(&stream, "Content-Type: text/plain", b""),
    };
    let title = match name.as_str() {
        "long-name" => format!("; filename=\"{}.pdf\"", "n".repeat(300)),
        _ => String::new(),
    };
    let headers = format!(
        "Content-Type: application/zip\r\nContent-Disposition: attachment{title}\r\n{headers}"
    );
    if name == "late" {
        thread::sleep(GESTURE * 3);
    }
    write(&stream, &headers, &[start, &content].concat())?;
    thread::sleep(if name == "slow" {
        GESTURE * 8
    } else {
        Duration::from_millis(300)
    });
    Ok(())
}

fn write(mut stream: &TcpStream, headers: &str, body: &[u8]) -> std::io::Result<()> {
    write!(
        stream,
        "HTTP/1.1 200 OK\r\nConnection: close\r\n{headers}\r\n\r\n"
    )?;
    stream.write_all(body)
}

fn check(in_bubble: bool) {
    let files = Files::start();
    // Otherwise the browser asks before the second one.
    let origin = format!("http://{}", files.address);
    let settings = json!({ "permissions": { &origin: { "downloads": true } } });
    let desk = Desk::start(&settings, &format!("{origin}/"));
    wait_until("the page", || files.count(&["ready"]) == 1);
    thread::sleep(GESTURE);
    if in_bubble {
        desk.key("ctrl+shift+b");
        wait_until("the page in its bubble", || files.count(&["ready"]) == 2);
        thread::sleep(GESTURE);
    }
    wait_until("the click", || {
        desk.click(640, 500);
        files.count(&FILES) > 0
    });
    wait_until("every file", || files.count(&FILES) == FILES.len());
    desk.click(1075, 28);

    // Every file but the first two. Recent versions of the engine see that the last piece is missing.
    wait_until("the six warnings", || {
        let cut = desk.pixels(DANGER).len() / ICON;
        let doubtful = desk.pixels(DOUBT).len() / ICON;
        matches!((cut, doubtful), (3, 3) | (4, 2))
    });

    for name in FILES {
        let is_there = desk.has_received(&format!("{name}.zip"));
        let may_be_whole = !matches!(name, "lost" | "short" | "lost-without-size");
        assert!(
            is_there == may_be_whole || name == "missing-piece",
            "{name}"
        );
    }

    // "Download again", on a line that was cut. From a bubble, it would ask outside.
    desk.click(1025, desk.pixels(DANGER)[0].1 + 10);
    thread::sleep(GESTURE * 2);
    let again = files.count(&FILES) - FILES.len();
    assert_eq!(again, if in_bubble { 0 } else { 1 });
}

#[test]
fn a_file_cut_short_never_looks_received() {
    check(false);
}

#[test]
fn a_file_cut_short_in_a_bubble_never_looks_received() {
    check(true);
}

/// The new tab has nothing to show, and closes before the user has chosen a place for the file.
fn check_closed_tab(in_bubble: bool) {
    let files = Files::start();
    let name = "page-then-short";
    let settings = json!({ "askDownloadFolder": true });
    let desk = Desk::start(&settings, &format!("http://{}/{name}", files.address));
    wait_until("the page", || files.count(&[name]) == 1);
    thread::sleep(GESTURE);
    let windows = desk.windows();
    if in_bubble {
        desk.key("ctrl+shift+b");
    } else {
        desk.click(640, 500);
    }
    wait_until("the file", || files.count(&[name]) == 2);
    wait_until("the question", || desk.windows() > windows);
    // The window of the system can take long to draw itself, and as long as it is there, Brume receives no click.
    wait_until("the answer", || {
        desk.key("Return");
        desk.windows() == windows
    });
    desk.click(1075, 28);
    wait_until("the warning", || desk.pixels(DANGER).len() == ICON);

    // "Download again", or nothing.
    desk.click(1025, desk.pixels(DANGER)[0].1 + 10);
    thread::sleep(GESTURE * 2);
    assert_eq!(files.count(&[name]), if in_bubble { 2 } else { 3 });
}

#[test]
fn a_file_from_a_closed_tab_can_be_asked_again() {
    check_closed_tab(false);
}

#[test]
fn a_file_from_a_closed_bubble_is_not_asked_again_outside() {
    check_closed_tab(true);
}

#[test]
fn a_file_that_comes_after_its_bubble_was_closed_is_not_asked_again_outside() {
    let files = Files::start();
    let desk = Desk::start(&json!({}), &format!("http://{}/two-clicks", files.address));
    wait_until("the page", || files.count(&["ready"]) == 1);
    thread::sleep(GESTURE);
    desk.key("ctrl+shift+b");
    wait_until("the page in its bubble", || files.count(&["ready"]) == 2);
    thread::sleep(GESTURE);
    for name in ["slow", "late"] {
        desk.click(640, 500);
        wait_until(name, || files.count(&[name]) == 1);
        thread::sleep(GESTURE);
    }
    desk.key("ctrl+w");
    thread::sleep(GESTURE);
    desk.click(1075, 28);
    wait_until("both warnings", || desk.pixels(DANGER).len() == 2 * ICON);

    // Both lines, from the bottom of one icon and from the top of the other.
    let points = desk.pixels(DANGER);
    for y in [points[0].1 + 10, points[points.len() - 1].1 - 10] {
        desk.click(1025, y);
    }
    thread::sleep(GESTURE * 2);
    assert_eq!(files.count(&["slow", "late"]), 2);
}

#[test]
fn a_page_sends_one_file_by_itself_and_the_user_allows_the_next_ones() {
    // The page sends five files without a click.
    for (answer, interface, by_itself) in [
        (None, "--web", 1),
        (None, "--native", 1),
        (Some(false), "--web", 1),
        (Some(true), "--web", 5),
    ] {
        let files = Files::start();
        let origin = format!("http://{}", files.address);
        let settings = match answer {
            Some(allow) => json!({ "permissions": { &origin: { "downloads": allow } } }),
            None => json!({}),
        };
        let desk = Desk::start_with(&[interface], &settings, &format!("{origin}/generous"));
        let has_received = |count| {
            let what = format!("{count} files, {answer:?}, {interface}");
            wait_until(&what, || desk.received().len() == count);
            thread::sleep(GESTURE);
            assert_eq!(desk.received().len(), count, "{what}");
        };
        wait_until("the page", || files.count(&["ready"]) == 1);
        has_received(by_itself);
        if answer.is_none() {
            wait_until("the question", || desk.pixels(PAPER).len() > 30_000);
            // This only closes the question: the four files that wait are refused, all at once. A click beside a question
            // that Brume draws is for the page, and answers nothing.
            match interface {
                "--web" => desk.click(640, 500),
                _ => desk.key("Escape"),
            }
            has_received(by_itself);
        }
        // A file that the user asks for comes without a question.
        desk.click(640, 500);
        has_received(by_itself + 1);
    }
}

#[test]
fn the_files_that_wait_for_an_answer_come_after_it() {
    let files = Files::start();
    let desk = Desk::start(&json!({}), &format!("http://{}/generous", files.address));
    wait_until("the question", || desk.pixels(PAPER).len() > 30_000);
    assert_eq!(desk.received().len(), 1);
    desk.allow();
    wait_until("the other files", || desk.received().len() == 5);
}

#[test]
fn a_file_with_a_very_long_name_is_received() {
    let files = Files::start();
    let desk = Desk::start(&json!({}), &format!("http://{}/long-name", files.address));
    wait_until("the file", || {
        let names = desk.received();
        names.iter().any(|name| name.ends_with("n.pdf"))
    });
}

#[test]
fn a_file_that_did_not_arrive_marks_the_button_until_the_list_is_open() {
    let files = Files::start();
    let desk = Desk::start(&json!({}), &format!("http://{}/short", files.address));
    wait_until("the mark", || !desk.pixels(DANGER).is_empty());
    desk.click(1075, 28);
    // Only the line of the file is red now.
    wait_until("the list", || desk.pixels(DANGER).len() == ICON);
    desk.key("Escape");
    assert!(desk.pixels(DANGER).is_empty());
}
