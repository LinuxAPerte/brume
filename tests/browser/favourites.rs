//! The bar of the bookmarks: where it is shown, its folders, what the mouse arranges there, and what has no room.

use serde_json::{Value, json};

use crate::{
    harness::{Browser, devtools::Page, profile::Profile, wait_until},
    server::{Answer, Site},
    settings_pages::in_each_style,
};

const PAGE: Answer = Answer::Page("<title>Lamp</title><p>lamp</p>");
const BAR: &str = "document.querySelector('.favourites-bar')";
const NAMES: &str =
    "[...document.querySelectorAll('.favourites-bar li:not(.is-over) .bookmark-title')]
    .map((one) => one.textContent).join(' ')";

fn keep(browser: &Browser, bookmarks: &[(&str, &str)]) {
    for (title, folder) in bookmarks {
        let url = format!("https://{title}.test/");
        browser.send(
            "add-bookmark",
            json!({ "title": title, "url": url, "folder": folder }),
        );
    }
    browser.until(&format!("S.bookmarks.length === {}", bookmarks.len()));
}

/// The names are painted, and not only placed: what surrounds the page once covered them.
fn is_drawn(browser: &Browser) -> bool {
    let place = browser.interface().eval(
        "(() => { const box = document.querySelector('.favourites-bar .bookmark-title').getBoundingClientRect();
            return [box.left, box.top, box.right, box.bottom].map((one) => Math.round(one * devicePixelRatio)) })()",
    );
    let place: Vec<usize> = serde_json::from_value(place).unwrap();
    let picture = browser.picture();
    let number = |at: usize| u32::from_le_bytes(picture[at..at + 4].try_into().unwrap()) as usize;
    let (start, width, height) = (number(10), number(18), number(22));
    let lights = (place[1]..place[3]).flat_map(|y| {
        let row = start + (height - 1 - y) * width * 4;
        (place[0]..place[2]).map(move |x| row + x * 4 + 1)
    });
    let lights: Vec<_> = lights.map(|at| picture[at]).collect();
    lights.iter().max().unwrap() - lights.iter().min().unwrap() > 100
}

/// Moves what the mouse holds from one entry to a place of another one, from 0 at its left to 1.
fn drag(interface: &Page, from: usize, to: usize, share: f64) {
    interface.eval(&format!(
        "(() => {{
            const entry = (index) => document.querySelector(`.favourites-bar [data-entry='${{index}}']`);
            const dataTransfer = new DataTransfer();
            const box = entry({to}).getBoundingClientRect();
            const place = {{ clientX: box.left + box.width * {share}, clientY: box.top + 5 }};
            const fire = (target, type) => target.dispatchEvent(
                new DragEvent(type, {{ dataTransfer, bubbles: true, cancelable: true, ...place }}));
            fire(entry({from}).firstElementChild, 'dragstart');
            fire(entry({to}), 'dragover');
            fire(entry({to}), 'drop');
        }})()"
    ));
}

/// Drops on an entry what a page gives.
fn drop_from_a_page(interface: &Page, entry: usize, items: Value) {
    let place = interface.eval(&format!(
        "(() => {{ const box = document.querySelector(`.favourites-bar [data-entry='{entry}']`)
            .getBoundingClientRect(); return [box.left + 3, box.top + 5] }})()"
    ));
    for step in ["dragEnter", "dragOver", "drop"] {
        interface.call(
            "Input.dispatchDragEvent",
            json!({
                "type": step, "x": place[0], "y": place[1],
                "data": { "items": items, "dragOperationsMask": 19 }
            }),
        );
    }
}

#[test]
fn the_bar_is_only_where_it_was_asked_for() {
    let site = Site::start(&[("/a", PAGE)]);
    for settings in in_each_style(json!({})) {
        for layout in ["vertical", "horizontal"] {
            let mut settings = settings.clone();
            settings["tabLayout"] = json!(layout);
            let profile = Profile::new("", settings);
            let browser = profile.start_with(&["--web"]);
            keep(&browser, &[("lamp", ""), ("rome", "Trip")]);
            let interface = browser.interface();
            interface.until("document.querySelector('.new-tab-content .favourites a')");
            assert_eq!(interface.eval(&format!("{BAR} === null")), true);

            browser.set("bookmarksBar", json!("new-tab"));
            interface.until(&format!(
                "{BAR}?.checkVisibility() && {NAMES} === 'lamp Trip'"
            ));
            wait_until("the names are drawn", || is_drawn(&browser));
            // Not twice on the same page.
            interface.until("!document.querySelector('.new-tab-content .favourites')");
            browser.open(&site.url("/a"));
            interface.until(&format!(
                "{BAR} === null && document.querySelector('main.is-page')"
            ));
            let top = "document.querySelector('main').getBoundingClientRect().top";
            let before = interface.eval(top).as_f64().unwrap();

            browser.set("bookmarksBar", json!("always"));
            interface.until(&format!("{BAR}?.checkVisibility()"));
            let after = interface.eval(top).as_f64().unwrap();
            assert!(
                after > before + 30.0,
                "the page stays under the bar: {before}, {after}"
            );
            browser.run("fullscreen");
            interface.until(&format!("{BAR} === null"));
            browser.run("fullscreen");
            interface.until(&format!("{BAR} !== null"));
            browser.close();
        }
    }
}

#[test]
fn a_folder_is_a_menu_and_opens_everything_behind() {
    let site = Site::start(&[("/a", PAGE)]);
    for settings in in_each_style(json!({ "bookmarksBar": "always" })) {
        let profile = Profile::new("", settings);
        let browser = profile.start_with(&["--web"]);
        for (title, folder) in [("one", "Trip"), ("two", "Trip/Far"), ("three", "Trip")] {
            let url = site.url(&format!("/a?{title}"));
            browser.send(
                "add-bookmark",
                json!({ "title": title, "url": url, "folder": folder }),
            );
        }
        browser.until("S.bookmarks.length === 3");
        let interface = browser.interface();
        interface.click(".favourites-bar [data-entry] button");
        interface.until(
            "[...document.querySelectorAll('.menu > *')].map((one) => (one.lastElementChild ?? one).textContent).join('|')
                .startsWith('one|three|Far|two|')",
        );
        interface.click(".menu .menu-item:nth-of-type(3)");
        browser.until("S.page?.url?.endsWith('/a?two')");

        browser.open_tab("about:blank");
        let tabs = browser.get("S.tabs.list.length").as_u64().unwrap();
        let active = browser.get("S.tabs.active");
        interface.middle_click(".favourites-bar [data-entry] button");
        browser.until(&format!("S.tabs.list.length === {}", tabs + 3));
        assert_eq!(browser.get("S.tabs.active"), active);

        // Above ten pages, only after an answer.
        for index in 0..9 {
            browser.send(
                "add-bookmark",
                json!({ "title": index.to_string(), "url": site.url(&format!("/a?{index}")), "folder": "Trip" }),
            );
        }
        browser.until("S.bookmarks.length === 12");
        interface.middle_click(".favourites-bar [data-entry] button");
        interface.until("document.querySelector('.open-folder h2')?.textContent.includes('12')");
        assert_eq!(browser.get("S.tabs.list.length"), tabs + 3);
        interface.click(".open-folder .is-primary");
        browser.until(&format!("S.tabs.list.length === {}", tabs + 15));
        browser.close();
    }
}

#[test]
fn the_mouse_arranges_the_bar_and_a_page_only_adds_links() {
    let site = Site::start(&[("/a", PAGE)]);
    for settings in in_each_style(json!({ "bookmarksBar": "always" })) {
        let profile = Profile::new("", settings);
        let browser = profile.start_with(&["--web"]);
        keep(
            &browser,
            &[
                ("one", ""),
                ("two", ""),
                ("rome", "Trip"),
                ("three", ""),
                ("oslo", "Trip"),
            ],
        );
        let interface = browser.interface();
        interface.until(&format!("{NAMES} === 'one two Trip three'"));
        drag(&interface, 0, 1, 0.9);
        interface.until(&format!("{NAMES} === 'two one Trip three'"));
        // A folder goes with all that it holds, and never into another one.
        drag(&interface, 2, 0, 0.1);
        interface.until(&format!("{NAMES} === 'Trip two one three'"));
        browser
            .until("S.bookmarks.map((one) => one.title).join(' ') === 'rome oslo two one three'");
        drag(&interface, 3, 0, 0.5);
        interface.until(&format!("{NAMES} === 'Trip two one'"));
        browser.until("S.bookmarks.find((one) => one.title === 'three').folder === 'Trip'");

        // The name comes from the page, the place from the mouse.
        let address = site.url("/a");
        let link = |url: &str| {
            json!([
                { "mimeType": "text/uri-list", "data": url },
                { "mimeType": "text/html", "data": format!("<a href='{url}'>The <b>lamp</b></a>") },
            ])
        };
        drop_from_a_page(&interface, 1, link(&address));
        interface.until(&format!("{NAMES} === 'Trip The lamp two one'"));
        // The same link again only moves.
        drop_from_a_page(&interface, 3, link(&address));
        interface.until(&format!("{NAMES} === 'Trip two The lamp one'"));

        // A page cannot move what is there, nor give an address of the computer.
        let forged = json!([{ "mimeType": "application/x-brume-favourites", "data": "1" }]);
        drop_from_a_page(&interface, 0, forged);
        for refused in [
            "file:///C:/Windows/win.ini",
            "javascript:alert(1)",
            "brume:settings",
        ] {
            drop_from_a_page(&interface, 0, link(refused));
            interface.until("document.querySelector('.toast')");
        }
        browser.send(
            "add-bookmark",
            json!({ "title": "last", "url": "https://last.test/", "folder": "" }),
        );
        interface.until(&format!("{NAMES} === 'Trip two The lamp one last'"));
        assert_eq!(browser.get("S.tabs.list.length"), 1);
        browser.close();
    }
}

#[test]
fn what_has_no_room_is_in_the_menu_at_the_end() {
    for settings in in_each_style(json!({ "bookmarksBar": "always" })) {
        let profile = Profile::new("", settings);
        let browser = profile.start_with(&["--web"]);
        let names: Vec<_> = (0..40).map(|index| format!("bookmark-{index}")).collect();
        let kept: Vec<_> = names.iter().map(|name| (name.as_str(), "")).collect();
        keep(&browser, &kept);
        let interface = browser.interface();
        let shown = "document.querySelectorAll('.favourites-bar li:not(.is-over)').length";
        interface.until("document.querySelector('.bar-rest:not([hidden])')");
        interface.until(&format!(
            "(() => {{ const bar = {BAR}.querySelector('ul').getBoundingClientRect();
                return [...document.querySelectorAll('.favourites-bar li')].every((one) => {{
                    const box = one.getBoundingClientRect();
                    return one.className === 'is-over' || (box.right <= bar.right + 1 && box.bottom <= bar.bottom + 1);
                }}) }})()"
        ));
        let with_names = interface.eval(shown).as_u64().unwrap();
        assert!((2..40).contains(&with_names), "{with_names}");
        interface.click(".bar-rest");
        interface.until(&format!(
            "document.querySelectorAll('.menu .menu-item').length === 40 - {with_names}"
        ));
        interface.eval("document.querySelector('.backdrop').onpointerdown({})");

        // The icons alone take less room, and keep their name for a screen reader.
        browser.set("bookmarkNames", json!(false));
        interface.until(&format!("{shown} > {with_names}"));
        assert_eq!(
            interface
                .eval("document.querySelector('.favourites-bar a .bookmark-title').textContent"),
            "bookmark-0"
        );

        // The arrows go from one entry to the next, and only one of them stops the Tab key.
        interface.eval("document.querySelector('.favourites-bar a').focus()");
        interface.eval(
            "document.activeElement.dispatchEvent(new KeyboardEvent('keydown', { key: 'ArrowRight', bubbles: true }))",
        );
        assert_eq!(
            interface.eval("document.activeElement.querySelector('.bookmark-title').textContent"),
            "bookmark-1"
        );
        assert_eq!(
            interface.eval("document.querySelectorAll('.favourites-bar a[tabindex=\"0\"]').length"),
            1
        );
        browser.close();
    }
}

#[test]
fn a_kept_group_waits_in_the_bar_with_its_colour() {
    let site = Site::start(&[("/a", PAGE)]);
    for settings in in_each_style(json!({ "bookmarksBar": "always", "keepGroups": true })) {
        let profile = Profile::new("", settings);
        let browser = profile.start_with(&["--web"]);
        browser.open(&site.url("/a"));
        let tab = browser.get("S.tabs.active");
        browser.send(
            "group",
            json!({ "action": "new", "tab": tab, "name": "Phare" }),
        );
        browser.until("S.tabs.groups.length === 1");
        let colour = browser.get("S.tabs.groups[0].colour");
        browser.close();

        let browser = profile.start_with(&["--web"]);
        let interface = browser.interface();
        interface.until(&format!("{NAMES} === 'Phare'"));
        assert_eq!(
            interface.eval("document.querySelector('.favourites-bar .is-group').dataset.colour"),
            colour.to_string()
        );
        interface.click(".favourites-bar .is-group button");
        browser.until("S.tabs.groups.length === 1 && S.page?.url?.endsWith('/a')");
        interface.until(&format!("{NAMES} === ''"));
        browser.close();
    }
}
