//! The simple style. The pictures prove nothing, and are only made when asked for: `BRUME_PICTURES` names their folder,
//! `BRUME_PICTURES_SETTINGS` has the settings to change, in JSON, and `BRUME_PICTURES_SCALE` the scale of Windows.

mod bars;

use std::{env, fmt::Write, fs, path::Path, thread, time::Duration};

use serde_json::{Value, json};

use crate::{
    harness::{Browser, profile::Profile, wait_until},
    https::untrusted,
    proxy::Proxy,
    server::{Answer::*, Site},
};

/// Address, icon, title and two colours of each page of the pictures.
type Place = (
    &'static str,
    &'static str,
    &'static str,
    &'static str,
    &'static str,
);

const WEEKEND: [Place; 6] = [
    (
        "cotesauvage",
        "🌊",
        "Deux jours au bout du ponton",
        "#5b4a78",
        "#f08a5d",
    ),
    (
        "logements",
        "🏡",
        "124 logements pour ce week-end",
        "#e8efe4",
        "#c9d8c0",
    ),
    ("dunes", "🥾", "Le tour des dunes", "#d8c3a5", "#8e7b61"),
    (
        "lannivel",
        "🚆",
        "Départs de Lannivel",
        "#e9edf5",
        "#c4cfe3",
    ),
    (
        "passeur",
        "🏠",
        "La maison du passeur",
        "#dfe6ea",
        "#9fb4bf",
    ),
    ("marees", "⛅", "Marées de samedi", "#7fb2d6", "#2e6f95"),
];
const FESTIVAL: [Place; 4] = [
    ("budget", "📊", "Budget du festival", "#f2f5fb", "#cdd9f1"),
    (
        "barrieres",
        "🚧",
        "Barrières de sécurité",
        "#fbe9d0",
        "#eec07b",
    ),
    ("notes", "📝", "Notes de réunion", "#f7f3ea", "#d9cfb8"),
    ("expo", "🎨", "Une exposition en mars", "#f6e3ee", "#cf8fb4"),
];
const READING: [Place; 6] = [
    (
        "courrier",
        "📰",
        "La vallée où l’on compte les arbres",
        "#2f4858",
        "#86a873",
    ),
    ("facades", "🏙", "Habiter la pointe", "#8fd3dc", "#f0b9cf"),
    (
        "bivouacs",
        "⛰",
        "Dormir dehors en décembre",
        "#142b45",
        "#5f86a8",
    ),
    ("lumieres", "📷", "Lumières, paysages", "#3b1f2b", "#db7f67"),
    (
        "fougeres",
        "🌿",
        "Les fougères aiment l’hiver",
        "#10271d",
        "#3f7d58",
    ),
    ("livres", "📚", "Deux livres à rendre", "#f4ede1", "#c8a97e"),
];
const HOME: [Place; 3] = [
    ("recettes", "🍳", "Une soupe pour dix", "#fdf0d5", "#e8a33d"),
    ("jardin", "🌱", "Semer en janvier", "#e6f2e1", "#8fbf7a"),
    ("atelier", "🔧", "Réparer une chaise", "#ece7e1", "#b29f8a"),
];
const PINNED: [Place; 5] = [
    ("poste", "📬", "Courrier", "#eef2fb", "#c7d4f3"),
    ("agenda", "📅", "Agenda", "#eef7ff", "#bcd9f5"),
    ("projet", "📌", "Festival de mars", "#f7f7f8", "#dddde2"),
    ("meteo", "🌦", "Météo", "#dbeefc", "#8cc1ea"),
    ("radio", "🎧", "Radio", "#f1edf8", "#c5b5e3"),
];
const FILM: Place = (
    "cinema",
    "🎬",
    "Le dernier bac, en entier",
    "#1d1f2b",
    "#4b4f6b",
);

const CLOSED: Place = (
    "cloture",
    "🚧",
    "Barrières pour festivals",
    "#d9a441",
    "#7a4d12",
);

/// A page of our own drawing, with the name of the site, a large title and three cards.
fn drawn((name, icon, title, first, second): Place) -> String {
    let mut cards = String::new();
    for (place, text) in ["Au petit matin", "À l’abri du vent", "Le retour"]
        .iter()
        .enumerate()
    {
        let turn = 40 + 70 * place;
        write!(
            cards,
            "<li><i style='background:linear-gradient({turn}deg,{first},{second})'></i><b>{text}</b><p>Deux heures, à plat.</p></li>"
        )
        .unwrap();
    }
    format!(
        "<!doctype html><meta charset=utf-8><title>{title}</title>
<link rel=icon href=\"data:image/svg+xml,<svg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 100 100'><text x='50' y='84' font-size='84' text-anchor='middle'>{icon}\u{fe0f}</text></svg>\">
<style>body{{margin:0;font:17px/26px 'Segoe UI Variable Text','Segoe UI',system-ui;background:#fff;color:#1a1c20}}
header{{display:flex;flex-direction:column;justify-content:end;box-sizing:border-box;height:62vh;padding:40px 48px;color:#fff;background:linear-gradient(0deg,rgb(0 0 0/45%),transparent 70%),linear-gradient(160deg,{first},{second})}}
h1{{max-width:15ch;margin:0 0 14px;font-size:64px;line-height:1.05;letter-spacing:-.03em}}header p{{margin:0;font-size:20px}}
ul{{display:grid;grid-template-columns:repeat(3,1fr);gap:26px;margin:0;padding:30px 48px;list-style:none}}i{{display:block;height:150px;margin-bottom:14px;border-radius:12px}}li p{{margin:2px 0}}</style>
<header><h1>{title}</h1><p>{name}.example</p></header><ul>{cards}</ul>"
    )
}

/// A window with the pinned sites and the groups of the approved pictures.
struct Scene<'a> {
    browser: Browser<'a>,
}

impl Scene<'_> {
    fn tab(&self, name: &str) -> Value {
        self.browser.get(&format!(
            "S.tabs.list.find((tab) => tab.url.includes('//{name}.example'))?.id"
        ))
    }

    fn open(&self, (name, ..): Place) -> Value {
        let address = format!("https://{name}.example/{name}");
        let input = json!({ "input": address, "newTab": true });
        self.browser.send("navigate", input);
        self.browser.until(&format!(
            "S.page?.url.includes('//{name}.example') && S.page.painted && S.tabs.list.find((tab) => tab.id === S.tabs.active).icon"
        ));
        self.tab(name)
    }

    fn group(&self, name: &str, places: &[Place]) {
        let first = self.open(places[0]);
        let new = json!({ "action": "new", "tab": first, "name": name });
        self.browser.send("group", new);
        self.browser
            .until(&format!("S.tabs.groups.at(-1)?.name === '{name}'"));
        let group = self.browser.get("S.tabs.groups.at(-1).id");
        for &place in &places[1..] {
            let tab = self.open(place);
            let moved = json!({ "action": "move", "tab": tab, "group": group });
            self.browser.send("group", moved);
        }
    }

    fn show(&self, name: &str) {
        self.browser
            .send("select-tab", json!({ "id": self.tab(name) }));
        self.browser.until(&format!(
            "S.page.url.includes('//{name}.example') && S.page.painted"
        ));
    }

    fn save(&self, name: &str) {
        let folder = env::var_os("BRUME_PICTURES").expect("the folder of the pictures");
        // The end of what moves in the interface.
        thread::sleep(Duration::from_millis(900));
        fs::write(
            Path::new(&folder).join(format!("{name}.bmp")),
            self.browser.picture(),
        )
        .unwrap();
    }
}

fn pages() -> Vec<Place> {
    [
        &WEEKEND[..],
        &FESTIVAL,
        &READING,
        &HOME,
        &PINNED,
        &[FILM, CLOSED],
    ]
    .concat()
}

fn with_scene(settings: Value, act: impl Fn(&Scene)) {
    with_scenes(settings, &[&act]);
}

/// Brume closes after each one and opens again for the next.
fn with_scenes(settings: Value, acts: &[&dyn Fn(&Scene)]) {
    let answers: Vec<_> = pages()
        .into_iter()
        .map(|place| (&*format!("/{}", place.0).leak(), Page(drawn(place).leak())))
        .collect();
    let site = Site::start_secure(&answers, untrusted());
    let mut chosen = json!({
        "style": "simple", "language": "french",
        "window": { "x": 0, "y": 0, "width": 1600, "height": 1000, "maximized": false },
    });
    chosen
        .as_object_mut()
        .unwrap()
        .extend(settings.as_object().unwrap().clone());
    if let Ok(asked) = env::var("BRUME_PICTURES_SETTINGS") {
        let asked: Value = serde_json::from_str(&asked).unwrap();
        let known = chosen.as_object_mut().unwrap();
        known.extend(asked.as_object().unwrap().clone());
    }
    let scale = env::var("BRUME_PICTURES_SCALE").unwrap_or("1".into());
    let profile = Profile::new("", chosen);
    // The proxy leads every name to this site, as if each one had its own.
    let names: Vec<_> = pages()
        .iter()
        .map(|place| format!("{}.example", place.0))
        .collect();
    let routes: Vec<_> = names
        .iter()
        .map(|name| (name.as_str(), 443, site.address()))
        .collect();
    let proxy = Proxy::start(&routes);
    let engine = format!(
        "--proxy-server=socks5://127.0.0.1:{} --ignore-certificate-errors",
        proxy.settings()["proxyPort"]
    );
    for (index, act) in acts.iter().enumerate() {
        let browser = profile.start_with(&["--engine-options", &engine, "--scale", &scale]);
        let scene = Scene { browser };
        act(&scene);
        if index + 1 < acts.len() {
            scene.browser.close();
        } else {
            scene.browser.kill();
        }
    }
}

fn pin(scene: &Scene, places: &[Place]) {
    for place in places {
        let command = json!({ "action": "pin", "tab": scene.open(*place) });
        scene.browser.send("group", command);
    }
}

fn fill(scene: &Scene) {
    pin(scene, &PINNED);
    wait_until("the pinned sites", || {
        scene.browser.get("S.tabs.pins.length") == json!(PINNED.len())
    });
    scene.group("Week-end", &WEEKEND);
    scene.group("Festival", &FESTIVAL);
    scene.group("À lire", &READING);
    scene.group("Maison", &HOME);
    let film = scene.open(FILM);
    scene.browser.send(
        "group",
        json!({ "action": "move", "tab": film, "group": null }),
    );
    // One page plays, and then has no picture. A tab keeps its own while it sleeps.
    wait_until("the pictures of the pages", || {
        scene.browser.send("previews", json!({}));
        let missing = "S.tabs.list.filter((tab) => tab.kind === 'page' && !tab.picture).length";
        scene.browser.get(missing).as_u64() <= Some(1)
    });
}

fn rest(scene: &Scene) {
    for name in ["passeur", "marees", "notes", "expo", "fougeres", "livres"] {
        let tab = scene.tab(name);
        scene
            .browser
            .send("group", json!({ "action": "sleep", "tab": tab }));
    }
    scene
        .browser
        .until("S.tabs.list.filter((tab) => tab.sleep === 'closed').length >= 6");
}

fn fold(scene: &Scene, names: &[&str]) {
    let groups = scene.browser.get("S.tabs.groups");
    for group in groups.as_array().unwrap() {
        let folded = names.contains(&group["name"].as_str().unwrap());
        let command = json!({ "action": "fold", "id": group["id"], "folded": folded });
        scene.browser.send("group", command);
    }
}

#[test]
#[ignore = "only makes pictures"]
fn the_simple_style_as_it_is() {
    for theme in ["dark", "light"] {
        with_scene(json!({ "theme": theme }), |scene| {
            let interface = scene.browser.interface();
            fill(scene);
            interface.eval("document.getElementById('overview-button').click()");
            scene.save(&format!("{theme}-overview"));
            interface.eval("document.getElementById('overview-button').click()");
            rest(scene);
            fold(scene, &["À lire", "Maison"]);
            scene.open(CLOSED);
            scene.browser.run("close-tab");
            scene.show("cotesauvage");
            scene.save(&format!("{theme}-window"));
            scene.browser.run("palette");
            interface.until("document.querySelector('.palette input')");
            interface.eval("document.execCommand('insertText', false, 'festi')");
            interface.until("document.querySelectorAll('.palette mark, .palette b').length");
            scene.save(&format!("{theme}-palette"));
            interface.eval("document.querySelector('.backdrop').onpointerdown({})");
            fold(scene, &["Week-end", "Festival", "Maison"]);
            scene.show("courrier");
            let line = "document.querySelectorAll('.group-tabs .tab')[1]";
            interface.eval(&format!(
                "{line}.dispatchEvent(new MouseEvent('contextmenu', {{ bubbles: true, cancelable: true, clientX: 196, clientY: 266 }}))"
            ));
            interface.until("document.querySelector('.menu-branch')");
            interface.eval("document.querySelector('.menu-branch button').click()");
            scene.save(&format!("{theme}-tab-menu"));
            interface.eval("document.querySelector('.backdrop').onpointerdown({})");
            fold(scene, &["Festival", "À lire", "Maison"]);
            scene.browser.set("sidebarCollapsed", json!(true));
            scene.show("bivouacs");
            interface.eval("document.querySelectorAll('.group-head')[2].onpointerenter({ currentTarget: document.querySelectorAll('.group-head')[2] })");
            interface.until("document.querySelector('.group-card .tab')");
            interface.eval("document.querySelectorAll('.group-card .tab')[1].dispatchEvent(new PointerEvent('pointerover', { bubbles: true })); 0");
            scene.save(&format!("{theme}-narrow"));
            scene.browser.set("sidebarCollapsed", json!(false));
            scene.browser.run("new-tab");
            scene.save(&format!("{theme}-new-tab"));
        });
    }
}

#[test]
#[ignore = "only makes pictures"]
fn the_settings_as_they_are() {
    for theme in ["dark", "light"] {
        with_scene(json!({ "theme": theme }), |scene| {
            let interface = scene.browser.interface();
            fill(scene);
            rest(scene);
            fold(scene, &["À lire", "Maison"]);
            for name in ["trains", "courrier", "gites", "festival", "livres", "radio"] {
                let login = json!({
                    "action": "keep", "site": format!("{name}.example"),
                    "username": "camille@exemple.fr", "password": "lamp-4821-post",
                });
                scene.browser.send("vault", login);
            }
            scene.browser.run("settings");
            interface.until("document.querySelector('.toast .icon-button')");
            interface.click(".toast .icon-button");
            interface.until("document.querySelector('.home-card')");
            scene.save(&format!("{theme}-settings"));
            for (index, page) in [
                "look",
                "tabs",
                "privacy",
                "sites",
                "passwords",
                "downloads",
                "memory",
                "mullvad",
                "bookmarks",
                "moving",
                "system",
                "about",
            ]
            .iter()
            .enumerate()
            {
                interface.eval(&format!(
                    "document.querySelectorAll('.home-card')[{index}].click()"
                ));
                interface.until(&format!("document.querySelector('.is-{page}')"));
                if theme == "light" && *page == "look" {
                    scene.browser.set("sidebarCollapsed", json!(true));
                    scene.save("light-settings-look-narrow");
                    scene.browser.set("sidebarCollapsed", json!(false));
                }
                scene.save(&format!("{theme}-settings-{page}"));
                if *page == "tabs" {
                    scene.browser.set("accent", json!("#e0357f"));
                    interface.eval("document.querySelector('.settings-page').scrollTop = 9999; 0");
                    scene.save(&format!("{theme}-settings-tabs-end"));
                    interface.eval("document.querySelector('.settings-page').scrollTop = 0; 0");
                    scene.save(&format!("{theme}-settings-tabs-pink"));
                    scene.browser.set("accent", json!("#1f3df0"));
                }
                interface.eval("document.querySelector('.settings-head h1 button').click()");
                interface.until("document.querySelector('.home-card')");
            }
        });
    }
}

/// The pictures that the settings and the installer show of each style: Brume as it is, on its own page.
#[test]
#[ignore = "only makes pictures"]
fn the_styles_side_by_side() {
    for theme in ["dark", "light"] {
        let window = json!({ "x": 0, "y": 0, "width": 1120, "height": 700, "maximized": false });
        with_scene(json!({ "theme": theme, "window": window }), |scene| {
            pin(scene, &PINNED[..3]);
            scene.group("Week-end", &WEEKEND[..3]);
            scene.group("Festival", &FESTIVAL);
            fold(scene, &["Festival"]);
            let last = scene.browser.get("S.tabs.list.at(-1).id");
            scene.browser.send("select-tab", json!({ "id": last }));
            scene.browser.until("S.page.kind === 'new-tab'");
            for style in ["simple", "cells"] {
                scene.browser.set("style", json!(style));
                scene.save(&format!("{style}-{theme}"));
                scene.browser.set("sidebarCollapsed", json!(true));
                scene.save(&format!("{style}-narrow-{theme}"));
                scene.browser.set("tabLayout", json!("horizontal"));
                scene.save(&format!("{style}-top-{theme}"));
                scene.browser.set("tabLayout", json!("vertical"));
                scene.browser.set("sidebarCollapsed", json!(false));
            }
        });
    }
}

#[test]
#[ignore = "only makes pictures"]
fn the_messages_as_they_are() {
    for theme in ["dark", "light"] {
        with_scene(json!({ "theme": theme }), |scene| {
            let interface = scene.browser.interface();
            fill(scene);
            rest(scene);
            fold(scene, &["Festival", "Maison"]);
            scene.show("cotesauvage");
            for panel in ["menu", "downloads", "mullvad"] {
                let shown = json!({ "name": panel }).to_string();
                interface.eval(&format!(
                    "FILES['bridge.js'].change({{ panel: {shown} }}); 0"
                ));
                scene.save(&format!("{theme}-message-{panel}"));
                interface.eval("FILES['bridge.js'].change({ panel: null }); 0");
            }
            let page = scene
                .browser
                .page("https://cotesauvage.example/cotesauvage");
            page.click("h1");
            page.eval("navigator.geolocation.getCurrentPosition(() => 0); 0");
            interface.until("document.querySelector('.prompt')");
            scene.save(&format!("{theme}-message-question"));
            let input = json!({ "input": "https://personne.example/", "newTab": true });
            scene.browser.send("navigate", input);
            interface.until("document.querySelector('.problem h1')");
            scene.save(&format!("{theme}-message-error"));
            scene.browser.run("find");
            scene.browser.run("settings");
            interface.until("document.querySelectorAll('.home-card').length === 12");
            interface.eval("document.querySelectorAll('.home-card')[11].click()");
            scene.save(&format!("{theme}-message-about"));
        });
    }
}

#[test]
#[ignore = "only makes pictures"]
fn the_new_tab_after_a_closing() {
    let settings = json!({ "theme": "dark", "keepGroups": true });
    with_scenes(
        settings,
        &[&|scene| fill(scene), &|scene| {
            scene.browser.until("S.tabs.kept.length === 4");
            scene.save("dark-new-tab-kept");
        }],
    );
}
