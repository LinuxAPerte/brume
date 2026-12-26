//! Brume with example pages that it holds itself, to try it before it is installed. Nothing goes out and nothing of the
//! user is read: every request of a page is answered here, and the options of the engine leave it no way to the network.

use url::Url;

use super::{App, tab::Kind};
use crate::{
    engine::{content::Content, environment::Proxy},
    platform::shell,
    storage::settings::Language,
};

#[cfg_attr(
    target_os = "linux",
    expect(dead_code, reason = "the option is only for Windows")
)]
/// The pages have no script, and nothing comes from another site.
pub const POLICY: &str =
    "default-src 'none'; style-src 'self'; img-src 'self'; base-uri 'none'; form-action 'none'";

/// Shows the other files, whatever their site is.
const ANY: &str = "";

macro_rules! files {
    ($($site:expr, $path:literal => $file:literal),+ $(,)?) => {
        &[$(($site, $path, $file, include_str!(concat!("../../assets/demo/", $file)))),+]
    };
}

/// Site, path, name and content of each file.
const FILES: &[(&str, &str, &str, &str)] = files! {
    "cotesauvage.example", "/" => "cotesauvage.html",
    "cotesauvage.example", "/dunes" => "dunes.html",
    "gites.example", "/" => "gites.html",
    "trains.example", "/" => "trains.html",
    "budget.example", "/" => "budget.html",
    ANY, "/style.css" => "style.css",
    ANY, "/pier.svg" => "pier.svg",
    ANY, "/dunes.svg" => "dunes.svg",
    ANY, "/waves.svg" => "waves.svg",
    ANY, "/pond.svg" => "pond.svg",
    ANY, "/peaks.svg" => "peaks.svg",
    ANY, "/tower.svg" => "tower.svg",
};
const OTHER: &str = include_str!("../../assets/demo/other.html");

/// The pages of the first window, each with its group. The first one is shown.
const TABS: [(&str, usize); 5] = [
    ("https://cotesauvage.example/", 0),
    ("https://gites.example/", 0),
    ("https://cotesauvage.example/dunes", 0),
    ("https://trains.example/", 0),
    ("https://budget.example/", 1),
];
const GROUPS: [[&str; 2]; 2] = [["Weekend", "Week-end"], ["Festival", "Festival"]];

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
/// Answers any address: with an example page, or with the one that says why there is nothing else.
pub fn content(address: &str, is_french: bool) -> Content {
    let url = Url::parse(address).ok();
    let place = (url.as_ref()).map(|url| (url.host_str().unwrap_or_default(), url.path()));
    let is_wanted = |&&(site, path, ..): &&(&str, &str, &str, &str)| {
        place.is_some_and(|(host, wanted)| path == wanted && (site == host || site == ANY))
    };
    let (name, text) = (FILES.iter().find(is_wanted))
        .map_or(("other.html", OTHER), |(_, _, name, text)| (*name, *text));
    let mime = match name.rsplit('.').next() {
        Some("svg") => "image/svg+xml",
        Some("css") => "text/css; charset=utf-8",
        _ => {
            return Content {
                mime: "text/html; charset=utf-8",
                body: in_one_language(text, is_french).into_bytes(),
            };
        }
    };
    Content {
        mime,
        body: text.into(),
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
        let is_french = usize::from(self.speaks_french());
        let tabs =
            TABS.map(|(address, group)| (self.tabs.add(Kind::Page, None).id, address, group));
        let groups = [0, 1].map(|group| {
            let first = tabs
                .iter()
                .find(|tab| tab.2 == group)
                .map_or(0, |tab| tab.0);
            self.tabs.new_group(first, GROUPS[group][is_french])
        });
        for (id, address, group) in tabs {
            self.tabs.put_in(id, Some(groups[group]));
            if let Ok(url) = Url::parse(address) {
                self.open(id, &url);
            }
        }
        self.tabs.select(tabs[0].0);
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
        for (address, _) in TABS {
            let (english, french) = (page(address, false), page(address, true));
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
        let drawing = content("https://gites.example/pier.svg?a#b", true);
        assert_eq!(drawing.mime, "image/svg+xml");
        assert!(drawing.body.starts_with(b"<svg"));
    }

    /// The links and the drawings of the pages, all of them.
    #[test]
    fn the_pages_only_name_what_is_here() {
        for (site, path, name, _) in FILES.iter().filter(|file| file.0 != ANY) {
            let base = Url::parse(&format!("https://{site}{path}")).unwrap();
            let text = page(base.as_str(), true);
            for part in text
                .split(" href=\"")
                .skip(1)
                .chain(text.split(" src=\"").skip(1))
            {
                let link = base.join(part.split('"').next().unwrap()).unwrap();
                let answer = String::from_utf8(content(link.as_str(), false).body).unwrap();
                assert!(!answer.contains("in the demonstration"), "{name}: {link}");
            }
        }
    }
}
