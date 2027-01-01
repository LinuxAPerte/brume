//! What finds a setting: its words, its place, and the other screens that lead to it.

use serde_json::{Value, json};

use crate::{
    crowd::OUTSIDE,
    harness::{Browser, devtools::Page, profile::Profile},
    settings_pages::{PAGES, in_each_style, show},
};

/// What people type, the choice that comes first, and its page. The last ones are only in one style.
const FRENCH: [(&str, &str, &str); 15] = [
    ("pub", "Bloquer les pubs et les pisteurs", "privacy"),
    ("noir", "Clair ou sombre", "look"),
    ("mot de passe", "Mots de passe", "passwords"),
    ("Google", "Moteur de recherche", "home"),
    ("télécharger", "Dossier des téléchargements", "downloads"),
    ("telechargement", "Dossier des téléchargements", "downloads"),
    ("ram", "Économiser la mémoire", "advanced"),
    ("anglais", "Langue", "home"),
    ("vpn", "Mode Mullvad", "advanced"),
    ("signet", "Montrer la barre de favoris", "tabs"),
    ("micro", "Autorisations", "sites"),
    (
        "https",
        "N’ouvrir que des pages chiffrées (HTTPS)",
        "privacy",
    ),
    (
        "importer mes favoris",
        "Importer d’un autre navigateur",
        "tabs",
    ),
    ("fond d’écran", "Image du nouvel onglet", "look"),
    (
        "bandeau de cookies",
        "Cacher les bandeaux de cookies",
        "privacy",
    ),
];
const ENGLISH: [(&str, &str, &str); 9] = [
    ("ads", "Block ads and trackers", "privacy"),
    ("dark", "Light or dark", "look"),
    ("password", "Passwords", "passwords"),
    ("google", "Search engine", "home"),
    ("download", "Downloads folder", "downloads"),
    ("ram", "Save memory", "advanced"),
    ("french", "Language", "home"),
    ("microphone", "Permissions", "sites"),
    ("wallpaper", "Image of the new tab", "look"),
];

fn search(interface: &Page, text: &str) {
    interface.eval(&format!(
        "{{ const field = document.querySelector('.settings-page .small-search input'); field.focus(); field.value = {};
            field.dispatchEvent(new Event('input', {{ bubbles: true }})); }}",
        json!(text)
    ));
}

/// Waits until `name` can be read in the page that is open, in the window.
#[track_caller]
fn sees(interface: &Page, page: &str, name: &str) {
    interface.until(&format!(
        "(() => {{
            const body = document.querySelector('.settings-page.is-{page} .settings-body');
            const names = [...body?.querySelectorAll('label, span, h1, h2, h3, button') ?? []];
            const one = names.find((one) => one.textContent.trim() === {});
            const box = one?.getBoundingClientRect();
            return box?.height > 0 && box.top >= 0 && box.bottom <= innerHeight;
        }})()",
        json!(name)
    ));
}

fn settings_of<'a>(browser: &'a Browser) -> Page<'a> {
    browser.run("settings");
    let interface = browser.interface();
    interface.until("document.querySelector('.settings-page .small-search')");
    interface
}

#[test]
fn a_setting_is_found_with_the_words_of_people() {
    for (language, words) in [("french", &FRENCH[..]), ("english", &ENGLISH[..])] {
        for settings in in_each_style(json!({ "language": language })) {
            let profile = Profile::new("", settings);
            let browser = profile.start_with(&["--web"]);
            let interface = settings_of(&browser);
            for (text, name, page) in words {
                show(&interface, "home");
                search(&interface, text);
                interface.until(&format!(
                    "document.querySelector('.home-results b')?.textContent.replaceAll('\\u00a0', ' ') === {}",
                    json!(name)
                ));
                interface.enter(false);
                sees(&interface, page, name);
            }
            // Words that nothing has say so.
            show(&interface, "home");
            search(&interface, "zzyzx");
            interface.until("document.querySelector('.home-nothing[role=status]')");
            browser.close();
        }
    }
}

/// The search never offers what is not there, as some choices only exist in one style.
#[test]
fn each_choice_of_the_search_is_on_its_page() {
    for settings in in_each_style(json!({ "language": "french" })) {
        let profile = Profile::new("", settings);
        let browser = profile.start_with(&["--web"]);
        let interface = settings_of(&browser);
        let choices = interface.eval(
            "FILES['settings/search.js'].choices().map(({ page, name }) => [page, FILES['i18n.js'].t(name)])",
        );
        let choices = choices.as_array().unwrap();
        assert!(choices.len() > 40);
        for choice in choices {
            let (page, name) = (choice[0].as_str().unwrap(), choice[1].as_str().unwrap());
            assert!(PAGES.contains(&page), "{page}");
            interface.eval(&format!(
                "FILES['settings.js'].openSection('{page}', {}); 0",
                json!(name)
            ));
            sees(&interface, page, name);
        }
        browser.close();
    }
}

/// What the rest of Brume asks for by its name can be a part, a page behind another one, or lines in a page.
#[test]
fn the_other_screens_still_reach_their_settings() {
    for settings in in_each_style(json!({})) {
        let profile = Profile::new("", settings);
        let browser = profile.start_with(&["--web"]);
        let interface = settings_of(&browser);
        for (asked, page) in [
            ("analysis", "downloads"),
            ("memory", "advanced"),
            ("mullvad", "advanced"),
            ("bookmarks", "tabs"),
        ] {
            interface.eval(&format!("FILES['settings.js'].openSection('{asked}'); 0"));
            interface.until(&format!(
                "document.querySelector('.settings-page.is-{page}') && document.activeElement.id === 'section-{asked}'"
            ));
            let title = interface.eval("document.activeElement.textContent");
            sees(&interface, page, title.as_str().unwrap());
        }
        for page in PAGES {
            interface.eval(&format!("FILES['settings.js'].openSection('{page}'); 0"));
            interface.until(&format!(
                "document.querySelector('.settings-page.is-{page}') && document.activeElement.matches('.settings-body h1')"
            ));
        }
        browser.close();
    }
}

#[test]
fn a_list_and_what_is_behind_a_sentence_open_with_the_keyboard() {
    let press = |interface: &Page, key: &str, code: u32| {
        for kind in ["rawKeyDown", "keyUp"] {
            interface.call(
                "Input.dispatchKeyEvent",
                json!({ "type": kind, "key": key, "code": key, "windowsVirtualKeyCode": code }),
            );
        }
    };
    for settings in in_each_style(json!({})) {
        let profile = Profile::new("", settings);
        let browser = profile.start_with(&["--web"]);
        let interface = settings_of(&browser);
        // The list shows what is chosen, also as it is drawn for the first time.
        let shown = "document.querySelector('#search-engine').selectedOptions[0].textContent";
        assert_eq!(interface.eval(shown), "DuckDuckGo");
        interface.eval("document.querySelector('#search-engine').focus()");
        press(&interface, "ArrowDown", 40);
        browser.until("S.settings.searchEngine === 'brave'");
        assert_eq!(interface.eval(shown), "Brave Search");

        interface.eval("document.querySelector('.more summary').focus()");
        interface.enter(false);
        interface.until("document.querySelector('.more').open");
        browser.close();
    }
}

#[test]
fn nothing_of_the_settings_is_cut_in_a_small_window() {
    for (scale, language) in [("1", "english"), ("1.5", "french"), ("2", "english")] {
        let mut settings = json!({ "language": language });
        settings["window"] =
            json!({ "x": 0, "y": 0, "width": 640, "height": 480, "maximized": false });
        for settings in in_each_style(settings) {
            let style = settings["style"].clone();
            let profile = Profile::new("", settings);
            let browser = profile.start_with(&["--scale", scale]);
            let interface = settings_of(&browser);
            for page in PAGES {
                show(&interface, page);
                let cut: Value = interface.eval(OUTSIDE);
                assert_eq!(cut, json!([]), "{page} {style} {language} at {scale}");
                let is_wider = "(({ scrollWidth, clientWidth }) => scrollWidth > clientWidth + 1)(document.querySelector('.settings-page'))";
                assert_eq!(
                    interface.eval(is_wider),
                    false,
                    "{page} {style} {language} at {scale}"
                );
            }
            browser.close();
        }
    }
}
