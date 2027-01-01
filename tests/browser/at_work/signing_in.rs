//! The ways to sign in of the online tools: the window of another site, and a security key.

use std::{thread, time::Duration};

use serde_json::json;

use crate::{
    harness::{devtools::Page as View, profile::Profile},
    sealed::type_in,
    server::{Answer::*, Site},
};

const TOOL: &str = "<title>Tool</title>
    <button id=go onclick=\"login = open('OTHER/start', 'login', 'width=480,height=640')\">Sign in</button>
    <script>addEventListener('message', ({ data, origin, source }) => {
      if (origin !== 'OTHER') return;
      document.title = 'Hello ' + data;
      source.postMessage('received', origin);
    })</script>";
const LOGIN: &str = "<title>Login</title><form action=/done method=post>
    <input id=name name=name type=email><input id=password name=password type=password><button id=send>Send</button></form>";
const DONE: &str = "<title>Done</title><script>
    addEventListener('message', () => close());
    opener.postMessage('ada', '*')</script>";

#[test]
fn the_login_window_of_another_site_answers_and_closes() {
    let other = Site::start(&[
        ("/start", Redirect("/login")),
        ("/login", Page(LOGIN)),
        ("/done", Page(DONE)),
    ]);
    let address = other.url_of("localhost", "");
    let site = Site::start(&[("/", Page(TOOL.replace("OTHER", &address).leak()))]);
    let profile = Profile::new("", json!({}));
    // The pages that nobody looks at sleep at once, or almost.
    let browser = profile.start_with(&["--sleep-after", "1,1,1", &site.url("/")]);
    let tool = browser.loaded(&site.url("/"));
    tool.eval("window.draft = 'kept'");

    tool.click("#go");
    let login = browser.loaded(&other.url_of("localhost", "/login"));
    assert_eq!(browser.get("S.tabs.list.length"), 2);
    // The user looks for the password, or for the code on the phone.
    thread::sleep(Duration::from_secs(5));
    type_in(&login, "#name", "ada@example.org");
    type_in(&login, "#password", "lamp-4821-post");
    login.click("#send");
    browser.until("S.tabs.list.length === 1 && S.page.title === 'Hello ada'");
    tool.until("login.closed && window.draft === 'kept'");

    // The user closes the window without signing in: the tool must know it, or it waits for ever.
    tool.click("#go");
    browser.loaded(&other.url_of("localhost", "/login"));
    browser.run("close-tab");
    browser.until("S.tabs.list.length === 1 && S.page.title === 'Hello ada'");
    tool.until("login.closed");
    browser.close();
}

const CREATE: &str = "navigator.credentials.create({ publicKey: {
      challenge: new Uint8Array(16), rp: { id: 'localhost', name: 'Tool' },
      user: { id: new Uint8Array(4), name: 'ada', displayName: 'Ada' },
      pubKeyCredParams: [{ type: 'public-key', alg: -7 }],
      authenticatorSelection: { residentKey: 'required', userVerification: 'required' },
    } }).then((made) => made.type, (error) => error.name)";
const GET: &str = "navigator.credentials.get({ publicKey: {
      challenge: new Uint8Array(16), rpId: 'localhost', userVerification: 'required',
    } }).then((found) => found.type, (error) => error.name)";

/// A key of the engine takes the place of a real one, which asks for a finger.
fn plug(view: &View, transport: &str) {
    view.call("WebAuthn.enable", json!({}));
    view.call(
        "WebAuthn.addVirtualAuthenticator",
        json!({ "options": {
            "protocol": "ctap2", "transport": transport, "hasResidentKey": true, "hasUserVerification": true,
            "isUserVerified": true, "automaticPresenceSimulation": true,
        } }),
    );
}

#[test]
fn a_security_key_and_the_one_of_the_computer_open_a_session() {
    let site = Site::start(&[
        ("/", Page("<title>Tool</title>")),
        ("/2", Page("<title>2</title>")),
    ]);
    let profile = Profile::new("", json!({}));
    let browser = profile.start();
    for (path, transport) in [("/", "usb"), ("/2", "internal")] {
        let view = browser.open_tab(&site.url_of("localhost", path));
        plug(&view, transport);
        assert_eq!(view.eval(CREATE), "public-key", "{transport}");
        assert_eq!(view.eval(GET), "public-key", "{transport}");
    }
    browser.close();
}
