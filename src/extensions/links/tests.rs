use super::*;

const ENGINE: &str = "159.0.4021.7";

const ID: &str = "ddkjiahejlhfcafbddmgiahcphecmpfh";

fn found(address: &str) -> Option<(&'static str, String)> {
    find(address).map(|link| (link.store(), link.id().to_owned()))
}

#[test]
fn every_usual_address_of_a_store_is_recognised() {
    for (store, page) in [
        ("chrome", "https://chromewebstore.google.com/detail"),
        ("chrome", "https://chromewebstore.google.com/u/1/detail"),
        ("chrome", "https://chrome.google.com/webstore/detail"),
        ("edge", "https://microsoftedge.microsoft.com/addons/detail"),
        (
            "edge",
            "https://microsoftedge.microsoft.com/fr-FR/addons/detail",
        ),
    ] {
        for end in [
            "",
            "/",
            "/reviews",
            "?hl=fr&utm_source=ext_sidebar",
            "#overview",
            "/related?hl=en-US&authuser=1#top",
        ] {
            for name in ["", "ublock-origin-lite/", "%E5%B9%BF%E5%91%8A/"] {
                let address = format!(" {page}/{name}{ID}{end}\n");
                assert_eq!(found(&address), Some((store, ID.into())), "{address}");
            }
        }
    }
    for (address, name) in [
        (
            "https://addons.mozilla.org/firefox/addon/darkreader",
            "darkreader",
        ),
        (
            "https://addons.mozilla.org/fr/firefox/addon/darkreader/reviews/?score=5#a",
            "darkreader",
        ),
        (
            "https://addons.mozilla.org/en-US/android/addon/darkreader/versions/",
            "darkreader",
        ),
        ("https://addons.mozilla.org/addon/855413/", "855413"),
        (
            "https://addons.mozilla.org/fr/addon/uBlock0%40raymondhill.net/",
            "uBlock0@raymondhill.net",
        ),
        (
            "https://addons.mozilla.org/firefox/addon/%C3%A9t%C3%A9/",
            "été",
        ),
    ] {
        assert_eq!(found(address), Some(("firefox", name.into())), "{address}");
    }
}

#[test]
fn an_address_that_looks_like_a_store_is_not_one() {
    for address in [
        format!("http://chromewebstore.google.com/detail/{ID}"),
        format!("chrome-extension://chromewebstore.google.com/detail/{ID}"),
        format!("https://chromewebstore.google.com.evil.example/detail/{ID}"),
        format!("https://chromewebstore.google.com./detail/{ID}"),
        format!("https://evil-chromewebstore.google.com/detail/{ID}"),
        format!("https://chromewebstоre.google.com/detail/{ID}"),
        format!("https://chromewebstore.google.com:8443/detail/{ID}"),
        format!("https://chromewebstore.google.com@evil.example/detail/{ID}"),
        format!("https://user@chromewebstore.google.com/detail/{ID}"),
        format!("https://evil.example/chromewebstore.google.com/detail/{ID}"),
        format!("https://evil.example/?https://chromewebstore.google.com/detail/{ID}"),
        format!("https://chromewebstore.google.com/category/{ID}"),
        format!("https://chromewebstore.google.com/detail/a/b/{ID}"),
        format!("https://chromewebstore.google.com/detail/{}", &ID[1..]),
        format!(
            "https://chromewebstore.google.com/detail/{}",
            ID.replace('h', "z")
        ),
        format!(
            "https://chromewebstore.google.com/detail/{}",
            ID.to_uppercase()
        ),
        format!("https://chrome.google.com/detail/{ID}"),
        "https://chromewebstore.google.com/detail/".into(),
        "https://addons.mozilla.org/firefox/addon/".into(),
        "https://addons.mozilla.org/firefox/addon/a%2Fb".into(),
        "https://addons.mozilla.org/firefox/addon/a%00b".into(),
        "https://addons.mozilla.org/firefox/addon/%2E%2E/".into(),
        "https://addons.mozilla.org/firefox/addon/..%5C..".into(),
        "https://addons.mozilla.org/firefox/addon/%FF".into(),
        format!(
            "https://addons.mozilla.org/firefox/addon/{}",
            "a".repeat(101)
        ),
        "https://addons.mozilla.org/firefox/themes/".into(),
        ID.into(),
        String::new(),
    ] {
        assert_eq!(found(&address), None, "{address}");
    }
}

#[test]
fn the_addresses_name_neither_brume_nor_what_is_installed() {
    for link in STORES.iter().map(|store| match store.files {
        Files::Crx(_) => Link::known(store.name, ID).unwrap(),
        Files::Xpi => Link::known(store.name, "été@a.example").unwrap(),
    }) {
        for address in [link.file(ENGINE), link.latest(ENGINE)] {
            let url = Url::parse(&address).unwrap();
            assert_eq!(url.scheme(), "https");
            assert_eq!(url.as_str(), address);
            assert!(!address.to_lowercase().contains("brume"));
            assert!(!address.contains(['{', '}', '@']), "{address}");
            assert!(address.contains(ID) || address.contains("/%C3%A9t%C3%A9%40a.example/"));
        }
    }
}

#[test]
fn an_extension_of_a_store_that_was_taken_out_has_no_link() {
    assert!(Link::known("chrome", ID).is_some());
    assert!(Link::known("opera", ID).is_none());
    assert!(Link::known("chrome", "darkreader").is_none());
}

#[cfg(not(feature = "update-tests"))]
#[test]
fn each_store_has_its_own_key() {
    let mut keys: Vec<_> = STORES
        .iter()
        .filter_map(|store| match store.files {
            Files::Crx(key) => Some(key),
            Files::Xpi => None,
        })
        .collect();
    let is_hash =
        |key: &&str| key.len() == 64 && key.bytes().all(|it| b"0123456789abcdef".contains(&it));
    assert!(keys.iter().all(is_hash));
    let count = keys.len();
    keys.sort_unstable();
    keys.dedup();
    assert_eq!(keys.len(), count);
}

#[test]
fn the_last_version_is_read_for_the_right_extension() {
    let link = Link::known("chrome", ID).unwrap();
    let other = "a".repeat(32);
    let chrome = format!(
        r#"<?xml version="1.0" encoding="UTF-8"?><gupdate xmlns="http://www.google.com/update2/response" protocol="2.0" server="prod"><daystart elapsed_days="7303"/><app appid="{other}" status="ok"><updatecheck version="9.9"/></app><app appid="{ID}" cohort="1::" cohortname="" status="ok"><updatecheck _esbAllowlist="true" codebase="https://a.example/b.crx?c=d" fp="1.2" status="ok" version="2026.1228.1533"/></app></gupdate>"#
    );
    assert_eq!(
        link.read_latest(chrome.as_bytes()).as_deref(),
        Some("2026.1228.1533")
    );
    let edge = format!(
        "<?xml version='1.0'?>\r\n<gupdate>\n<app\n appid='{ID}' status='ok'>\n<updatecheck status='ok' version='1.2.0.0' /></app></gupdate>"
    );
    assert_eq!(
        link.read_latest(edge.as_bytes()).as_deref(),
        Some("1.2.0.0")
    );
    for answer in [
        format!(r#"<gupdate><app appid="{ID}" status="error-unknownApplication"/></gupdate>"#),
        format!(
            r#"<app appid="{ID}" status="x"/><app appid="{other}"><updatecheck version="9.9"/></app>"#
        ),
        format!(r#"<app appid="{ID}"></app><updatecheck version="9.9"/>"#),
        format!(r#"<app appid="{ID}"><updatecheck status="noupdate"/></app>"#),
        format!(r#"<app appid="{ID}"><updatecheck version="<b>"/></app>"#),
        format!(r#"<app appid="{ID}"><updatecheck version="1.2"#),
        format!(r#"<app appid="{ID}"><updatecheck é=é version=1.2/></app>"#),
        chrome.replace(ID, &other),
        String::new(),
    ] {
        assert_eq!(link.read_latest(answer.as_bytes()), None, "{answer}");
    }
    assert_eq!(link.read_latest(b"\xff\xfe"), None);

    let firefox = Link::known("firefox", "darkreader").unwrap();
    let answer = br#"{"slug":"darkreader","current_version":{"version":"4.9.138"}}"#;
    assert_eq!(firefox.read_latest(answer).as_deref(), Some("4.9.138"));
    assert_eq!(firefox.read_latest(b"{}"), None);
}

#[test]
fn a_request_only_goes_to_the_servers_of_its_store() {
    let may_ask = |store: &str, address: &str| {
        let id = if store == "firefox" { "darkreader" } else { ID };
        let link = Link::known(store, id).unwrap();
        link.may_ask(&Url::parse(address).unwrap())
    };
    for store in STORES {
        let id = if store.name == "firefox" { "a" } else { ID };
        let link = Link::known(store.name, id).unwrap();
        for address in [link.file(ENGINE), link.latest(ENGINE)] {
            assert!(link.may_ask(&Url::parse(&address).unwrap()), "{address}");
        }
    }
    let edge =
        "msedgeextensions.f.tlu.dl.delivery.mp.microsoft.com/filestreamingservice/files/a?P1=1";
    for (store, address) in [
        (
            "chrome",
            "https://clients2.googleusercontent.com/crx/blobs/a/b.crx",
        ),
        ("edge", &format!("http://{edge}")),
        ("edge", &format!("https://{edge}")),
        (
            "firefox",
            "https://addons.mozilla.org/firefox/downloads/file/1/a.xpi",
        ),
    ] {
        assert!(may_ask(store, address), "{address}");
    }
    for (store, address) in [
        (
            "chrome",
            "http://clients2.googleusercontent.com/crx/blobs/a/b.crx",
        ),
        ("chrome", "https://clients2.googleusercontent.com:8443/a"),
        ("chrome", "https://a@clients2.googleusercontent.com/a"),
        ("chrome", "https://:b@clients2.googleusercontent.com/a"),
        ("chrome", "https://googleusercontent.com/a"),
        (
            "chrome",
            "https://clients2.googleusercontent.com.evil.example/a",
        ),
        ("chrome", "https://evilclients2.google.com/a"),
        ("chrome", "https://edge.microsoft.com/a"),
        ("chrome", "file:///C:/a.crx"),
        ("chrome", "data:,a"),
        ("edge", "http://edge.microsoft.com/a"),
        ("edge", "ftp://a.dl.delivery.mp.microsoft.com/a"),
        ("edge", "http://a.dl.delivery.mp.microsoft.com:8080/a"),
        ("edge", "http://evil-delivery.mp.microsoft.com/a"),
        ("edge", "https://127.0.0.1/a"),
        ("firefox", "http://addons.mozilla.org/a"),
        ("firefox", "https://clients2.google.com/a"),
    ] {
        assert!(!may_ask(store, address), "{store} {address}");
    }
}

#[test]
fn an_extension_of_firefox_is_searched_elsewhere() {
    let search = |store: &str, id: &str| Link::known(store, id).unwrap().elsewhere();
    for (name, end) in [
        ("dark-reader", "dark-reader"),
        ("été@a.example", "%C3%A9t%C3%A9%40a.example"),
    ] {
        let expected = format!("https://chromewebstore.google.com/search/{end}");
        assert_eq!(search("firefox", name), Some(expected));
    }
    assert_eq!(search("chrome", ID), None);
    assert_eq!(search("edge", ID), None);
}
