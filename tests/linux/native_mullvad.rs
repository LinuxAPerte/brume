//! The panel of the Mullvad mode that Brume draws itself, with the option `--native`.

use std::{
    io::{Read, Write},
    net::TcpListener,
    thread,
};

use serde_json::json;

use crate::{
    desk::Desk,
    harness::wait_until,
    native::{has_part, views},
    server::{Answer, Site},
};

/// A proxy that is there, and that leads nowhere.
fn answer_on(port: u16) {
    let listener = TcpListener::bind(("127.0.0.1", port)).unwrap();
    thread::spawn(move || {
        for stream in listener.incoming() {
            let mut stream = stream.unwrap();
            // The one that asks can be gone.
            let _ = stream.read(&mut [0; 16]);
            let _ = stream.write_all(&[5, 0]);
        }
    });
}

/// The mode is turned on once its proxy answers, and off again. The page of the interface never comes for it.
#[test]
fn the_mode_waits_for_its_proxy() {
    let page = "<style>html { background: #00aa00 }</style><title>First</title>";
    let site = Site::start(&[("/", Answer::Page(page))]);
    let free = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = free.local_addr().unwrap().port();
    drop(free);
    let settings = json!({ "proxyHost": "127.0.0.1", "proxyPort": port });
    let desk = Desk::start_with(&["--native", "--steered"], &settings, &site.url("/"));
    let loads = || {
        let requests = site.requests();
        requests
            .iter()
            .filter(|request| request.path == "/")
            .count()
    };
    let has_drawn = || desk.pixels([0, 0xaa, 0]).len() > 100_000;
    wait_until("the page", has_drawn);

    desk.click_on_part("Mullvad");
    wait_until("the panel", || has_part(&desk, "MullvadFrame"));
    desk.click_on_part("MullvadStep(Switch)");
    wait_until("the proxy that is not there", || {
        has_part(&desk, "MullvadStep(Anyway)")
    });
    assert_ne!(desk.settings()["mullvad"], true, "nothing was turned on");
    assert_eq!((loads(), views(&desk)), (1, 1), "only the page");

    answer_on(port);
    desk.click_on_part("MullvadStep(Probe)");
    wait_until("the mode", || desk.settings()["mullvad"] == true);
    wait_until("the proxy", || desk.state()["proxy"] == "connected");
    wait_until("a page that does not open", || {
        desk.state()["page"]["problem"].is_object()
    });
    assert_eq!(loads(), 1, "nothing went around the proxy");

    if !has_part(&desk, "MullvadFrame") {
        desk.click_on_part("Mullvad");
        wait_until("the panel again", || has_part(&desk, "MullvadFrame"));
    }
    desk.click_on_part("MullvadStep(Switch)");
    wait_until("the end of the mode", || {
        desk.settings()["mullvad"] == false && loads() == 2
    });
    wait_until("the page again", has_drawn);
}
