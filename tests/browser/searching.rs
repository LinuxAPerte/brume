//! The engine that receives a search, chosen in the settings. Nothing is behind the proxy: no search leaves the machine.

use serde_json::json;

use crate::{
    harness::profile::Profile,
    proxy::Proxy,
    settings_pages::{in_each_style, open_settings, pick},
};

#[test]
fn a_search_goes_to_the_chosen_engine_and_to_no_other() {
    let proxy = Proxy::start(&[]);
    let profile = Profile::new("", proxy.settings());
    let browser = profile.start();
    let engines = [
        ("duck-duck-go", "duckduckgo.com", "/?q="),
        ("brave", "search.brave.com", "/search?q="),
        ("qwant", "www.qwant.com", "/?q="),
        ("startpage", "www.startpage.com", "/do/search?query="),
        ("ecosia", "www.ecosia.org", "/search?q="),
        ("mojeek", "www.mojeek.com", "/search?q="),
        ("google", "www.google.com", "/search?q="),
        ("bing", "www.bing.com", "/search?q="),
    ];
    for (index, (name, host, path)) in engines.into_iter().enumerate() {
        browser.set("searchEngine", json!(name));
        browser.send("guess", json!({ "input": "sea & mist" }));
        browser.until(&format!("S.settings.searchEngine === '{name}'"));
        for (_, later, _) in &engines[index..] {
            assert!(
                !proxy.was_asked(later, 443),
                "{later} is asked during {name}"
            );
        }
        browser.send("navigate", json!({ "input": "sea & mist" }));
        browser.until(&format!(
            "S.page.url === 'https://{host}{path}sea+%26+mist'"
        ));
        browser.problem();
        assert!(proxy.was_asked(host, 443), "{host}");
    }
    // What is typed as an address is never searched.
    browser.send("navigate", json!({ "input": "shop.test/a" }));
    browser.until("S.page.url === 'https://shop.test/a'");
    browser.close();
}

#[test]
fn the_user_gives_the_address_of_another_engine() {
    for settings in in_each_style(json!({})) {
        let proxy = Proxy::start(&[]);
        let mut settings = settings;
        let own = proxy.settings();
        for (name, value) in own.as_object().unwrap() {
            settings[name] = value.clone();
        }
        let profile = Profile::new("", settings);
        let browser = profile.start_with(&["--web"]);
        let interface = open_settings(&browser, "system");
        let write = |address: &str| {
            interface.until("document.querySelector('#own-search')");
            interface.eval("document.querySelector('#own-search').select()");
            interface.type_text(address);
            interface.click(".is-own-search button");
        };
        pick(&interface, "search-engine", "own");
        // Until the address is there, the search stays where it was.
        interface.until("document.querySelector('#own-search')");
        assert_eq!(browser.get("S.settings.searchEngine"), "duck-duck-go");
        for refused in ["https://find.test/", "https://%s.test/"] {
            write(refused);
            interface.until("document.querySelector('.toast')");
            assert_eq!(browser.get("S.settings.searchEngine"), "duck-duck-go");
            pick(&interface, "search-engine", "own");
        }
        write("https://find.test/wiki/%s");
        browser.until("S.settings.searchEngine === 'own' && S.settings.searchName === 'find.test'");
        browser.send("navigate", json!({ "input": "sea mist", "newTab": true }));
        browser.until("S.page.url === 'https://find.test/wiki/sea%20mist'");
        browser.close();

        let browser = profile.start_with(&["--web"]);
        assert_eq!(browser.get("S.settings.searchName"), "find.test");
        browser.close();
    }
}
