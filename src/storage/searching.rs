//! The search engines, and the address that each one waits for.

use url::{Url, form_urlencoded::byte_serialize};

use super::settings::SearchEngine;

/// Where the words go in an address.
const WORDS: &str = "%s";

/// An address of the user that is not usable leaves the search to the first engine.
pub const fn address(engine: SearchEngine) -> &'static str {
    match engine {
        SearchEngine::DuckDuckGo | SearchEngine::Own => "https://duckduckgo.com/?q=%s",
        SearchEngine::Brave => "https://search.brave.com/search?q=%s",
        SearchEngine::Qwant => "https://www.qwant.com/?q=%s",
        SearchEngine::Startpage => "https://www.startpage.com/do/search?query=%s",
        SearchEngine::Ecosia => "https://www.ecosia.org/search?q=%s",
        SearchEngine::Mojeek => "https://www.mojeek.com/search?q=%s",
        SearchEngine::Google => "https://www.google.com/search?q=%s",
        SearchEngine::Bing => "https://www.bing.com/search?q=%s",
    }
}

pub const fn name(engine: SearchEngine) -> Option<&'static str> {
    match engine {
        SearchEngine::DuckDuckGo => Some("DuckDuckGo"),
        SearchEngine::Brave => Some("Brave Search"),
        SearchEngine::Qwant => Some("Qwant"),
        SearchEngine::Startpage => Some("Startpage"),
        SearchEngine::Ecosia => Some("Ecosia"),
        SearchEngine::Mojeek => Some("Mojeek"),
        SearchEngine::Google => Some("Google"),
        SearchEngine::Bing => Some("Bing"),
        SearchEngine::Own => None,
    }
}

/// Puts the words in an address. A path writes a space in another way than what follows `?`.
pub fn search(words: &str, address: &str) -> Option<Url> {
    let words: String = byte_serialize(words.as_bytes()).collect();
    let (path, query) = address.split_once('?').unwrap_or((address, ""));
    let path = path.replace(WORDS, &words.replace('+', "%20"));
    let query = query.replace(WORDS, &words);
    let mark = if query.is_empty() { "" } else { "?" };
    Url::parse(&format!("{path}{mark}{query}")).ok()
}

/// What is searched must not choose the site that receives it, and an address holds no password.
pub fn is_address(address: &str) -> bool {
    let site = |words: &str| {
        let url = search(words, address)?;
        let is_plain = url.username().is_empty() && url.password().is_none();
        (matches!(url.scheme(), "http" | "https") && is_plain).then(|| url.origin())
    };
    let origin = site("one");
    address.contains(WORDS) && origin.is_some() && origin == site("other")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn words_are_written_as_each_place_expects() {
        let open = |address| String::from(search("été & c++", address).unwrap());
        assert_eq!(
            open("https://a.test/?q=%s&lang=fr"),
            "https://a.test/?q=%C3%A9t%C3%A9+%26+c%2B%2B&lang=fr"
        );
        assert_eq!(
            open("https://a.test/wiki/%s"),
            "https://a.test/wiki/%C3%A9t%C3%A9%20%26%20c%2B%2B"
        );
        // The words cannot leave their place.
        let url = search("../../x?a=1#b", "https://a.test/wiki/%s?go").unwrap();
        assert_eq!(
            (url.path().matches('/').count(), url.query()),
            (2, Some("go"))
        );
    }

    #[test]
    fn an_address_holds_the_words_and_never_chooses_the_site_with_them() {
        for accepted in [
            "https://a.test/?q=%s",
            "http://nas.lan/find/%s",
            "https://a.test/#%s",
        ] {
            assert!(is_address(accepted), "{accepted}");
        }
        for refused in [
            "",
            "%s",
            "https://a.test/",
            "https://%s.test/",
            "https://%s/",
            "https://a.test:%s/",
            "https://name:word@a.test/?q=%s",
            "file:///C:/%s",
            "javascript:alert('%s')",
            "a.test/?q=%s",
        ] {
            assert!(!is_address(refused), "{refused}");
        }
    }
}
