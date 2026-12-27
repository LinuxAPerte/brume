//! Brume with a short guide that it holds itself, to try it before it is installed. Nothing goes out and nothing of the
//! user is read: every request of a page is answered here, and the options of the engine leave it no way to the network.

use url::Url;

use super::{App, tab::Kind};
use crate::{
    engine::{content::Content, environment::Proxy},
    platform::shell,
    storage::settings::Language,
    ui,
};

#[cfg_attr(
    target_os = "linux",
    expect(dead_code, reason = "the option is only for Windows")
)]
/// The pages have no script, and nothing comes from another site.
pub const POLICY: &str =
    "default-src 'none'; style-src 'self'; img-src 'self'; base-uri 'none'; form-action 'none'";

const SITE: &str = "guide.example";

/// The pages of the guide, which are also the tabs of the first window.
const PAGES: [(&str, &str); 3] = [
    ("/onglets", include_str!("../../assets/demo/tabs.html")),
    (
        "/protections",
        include_str!("../../assets/demo/protections.html"),
    ),
    ("/style", include_str!("../../assets/demo/looks.html")),
];
const OTHER: &str = include_str!("../../assets/demo/other.html");
const GROUP: [&str; 2] = ["Discover Brume", "Découvrir Brume"];

/// Nothing listens there: what would leave the engine in spite of the rest stops at this door. It is the proxy of the
/// Mullvad mode, which also keeps the names, the calls and the protected films from going around it.
pub fn dead_end() -> Proxy {
    Proxy {
        host: "127.0.0.1".into(),
        port: 9,
    }
}

#[cfg_attr(
    all(target_os = "linux", not(test)),
    expect(dead_code, reason = "the option is only for Windows")
)]
/// Answers any address: with a page of the guide, or with the one that says why there is nothing else.
pub fn content(address: &str, is_french: bool) -> Content {
    let url = Url::parse(address).ok();
    let (site, path) = (url.as_ref()).map_or(("", ""), |url| {
        (url.host_str().unwrap_or_default(), url.path())
    });
    if let Some((mime, body)) = file(path) {
        return Content {
            mime,
            body: body.into(),
        };
    }
    let page = PAGES
        .iter()
        .find(|(wanted, _)| (site, path) == (SITE, *wanted));
    let page = page.map_or(OTHER, |(_, page)| *page);
    Content {
        mime: "text/html; charset=utf-8",
        body: in_one_language(page, is_french).into_bytes(),
    }
}

/// What the pages show, whatever their site is. The pictures of Brume are those of its settings.
fn file(path: &str) -> Option<(&'static str, &'static [u8])> {
    match path {
        "/style.css" => Some((
            "text/css; charset=utf-8",
            include_bytes!("../../assets/demo/style.css"),
        )),
        "/protections-fr-light.webp" => Some((
            "image/webp",
            include_bytes!("../../assets/demo/protections-fr-light.webp"),
        )),
        "/protections-fr-dark.webp" => Some((
            "image/webp",
            include_bytes!("../../assets/demo/protections-fr-dark.webp"),
        )),
        "/protections-en-light.webp" => Some((
            "image/webp",
            include_bytes!("../../assets/demo/protections-en-light.webp"),
        )),
        "/protections-en-dark.webp" => Some((
            "image/webp",
            include_bytes!("../../assets/demo/protections-en-dark.webp"),
        )),
        "/logo.png" => ui::file("/art/logo.png"),
        _ if path.starts_with("/look/") => ui::file(&format!("/art{path}")),
        _ => None,
    }
}

/// The pages have both languages: `[Le ponton|The pier]`.
fn in_one_language(page: &str, is_french: bool) -> String {
    let mut text = String::with_capacity(page.len());
    for (index, part) in page.split(['[', ']']).enumerate() {
        text += match part.split_once('|') {
            Some((french, english)) if index % 2 == 1 => [english, french][usize::from(is_french)],
            _ => part,
        };
    }
    text
}

impl App {
    pub(super) fn speaks_french(&self) -> bool {
        match self.settings.language {
            Language::System => shell::speaks_french(),
            language => language == Language::French,
        }
    }

    pub(super) fn open_demo(&mut self) {
        let name = GROUP[usize::from(self.speaks_french())];
        let pages = PAGES.map(|(path, _)| (self.tabs.add(Kind::Page, None).id, path));
        let group = self.tabs.new_group(pages[0].0, name);
        for (id, path) in pages {
            self.tabs.put_in(id, Some(group));
            if let Ok(url) = Url::parse(&format!("https://{SITE}{path}")) {
                self.open(id, &url);
            }
        }
        // Brume opens on its own page, as it will once installed.
        let start = self.tabs.add(Kind::NewTab, None).id;
        self.tabs.select(start);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn page(address: &str, is_french: bool) -> String {
        String::from_utf8(content(address, is_french).body).unwrap()
    }

    #[test]
    fn every_address_has_an_answer_in_both_languages() {
        for (path, _) in PAGES {
            let address = format!("https://{SITE}{path}");
            let (english, french) = (page(&address, false), page(&address, true));
            assert!(english != french && !english.contains("in the demonstration"));
            for text in [english, french] {
                assert!(!text.contains(['[', ']', '|']), "{address}: {text}");
                assert!(!text.contains("<script"));
            }
        }
        for address in [
            "https://example.com/style.css2",
            "http://192.168.1.1/",
            "file:///C:/secret.txt",
            "?",
        ] {
            assert!(page(address, false).contains("in the demonstration"));
        }
        let picture = content("https://other.example/logo.png?a#b", true);
        assert_eq!(picture.mime, "image/png");
        assert!(picture.body.starts_with(b"\x89PNG"));
    }

    /// The links and the pictures of the pages, all of them.
    #[test]
    fn the_pages_only_name_what_is_here() {
        for (path, is_french) in PAGES
            .iter()
            .flat_map(|(path, _)| [(path, true), (path, false)])
        {
            let base = Url::parse(&format!("https://{SITE}{path}")).unwrap();
            let text = page(base.as_str(), is_french);
            for part in [" href=\"", " src=\"", " srcset=\""]
                .iter()
                .flat_map(|name| text.split(name).skip(1))
            {
                let link = base.join(part.split('"').next().unwrap()).unwrap();
                let answer = content(link.as_str(), false).body;
                let answer = String::from_utf8_lossy(&answer);
                assert!(!answer.contains("in the demonstration"), "{path}: {link}");
            }
        }
    }
}
