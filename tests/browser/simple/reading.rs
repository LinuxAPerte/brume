//! What is written on the glass is read on the real picture of the window, above white, black and coloured pages.

use std::cell::RefCell;

use serde_json::{Value, json};

use super::{PINNED, Scene, fill, fold, pin, rest, with_scene};
use crate::settings_pages::open_settings;

const LEAST: f64 = 4.5;

/// Every text that is seen and not covered: what it says, its place in points of the picture, and its colour.
const TEXTS: &str = "(() => {
    const paint = new OffscreenCanvas(1, 1).getContext('2d', { willReadFrequently: true });
    const colour = (value) => {
        paint.clearRect(0, 0, 1, 1);
        paint.fillStyle = value;
        paint.fillRect(0, 0, 1, 1);
        return [...paint.getImageData(0, 0, 1, 1).data];
    };
    // What lets the mouse through is read too, and a button that waits as it is once it answers.
    const sheet = new CSSStyleSheet();
    sheet.replaceSync(':not(.layer, .fullscreen-notice) { pointer-events: auto !important; } [data-waits] { opacity: 1 !important; }');
    document.adoptedStyleSheets = [sheet];
    const found = [];
    const add = (text, owner, box, ink) => {
        if (!owner.checkVisibility({ opacityProperty: true, visibilityProperty: true }) || owner.closest(':disabled')) return;
        let [left, top, right, bottom] = [box.left, box.top, box.right, box.bottom];
        for (let one = owner; one; one = one.parentElement) {
            const { opacity, overflow, clipPath } = getComputedStyle(one);
            if (clipPath === 'inset(50%)') return;
            ink[3] *= opacity;
            if (overflow === 'visible') continue;
            const edge = one.getBoundingClientRect();
            [left, top] = [Math.max(left, edge.left), Math.max(top, edge.top)];
            [right, bottom] = [Math.min(right, edge.right), Math.min(bottom, edge.bottom)];
        }
        if (!ink[3] || right - left < 4 || bottom - top < 4) return;
        const middle = document.elementFromPoint((left + right) / 2, (top + bottom) / 2);
        if (!middle || !(owner.contains(middle) || middle.contains(owner))) return;
        found.push({ text, place: [left, top, right, bottom].map((one) => Math.round(one * devicePixelRatio)), ink });
    };
    const walker = document.createTreeWalker(document.body, NodeFilter.SHOW_TEXT);
    while (walker.nextNode()) {
        const { data, parentElement } = walker.currentNode;
        if (!/[\\p{L}\\d]/u.test(data)) continue;
        const range = document.createRange();
        range.selectNodeContents(walker.currentNode);
        add(data, parentElement, range.getBoundingClientRect(), colour(getComputedStyle(parentElement).color));
    }
    for (const field of document.querySelectorAll('input[placeholder]')) {
        const ink = field.value ? getComputedStyle(field).color : getComputedStyle(field, '::placeholder').color;
        const text = field.value || field.placeholder;
        const { font, paddingLeft } = getComputedStyle(field);
        paint.font = font;
        const { left, top, bottom } = field.getBoundingClientRect();
        const start = left + parseFloat(paddingLeft);
        add(text, field, { left: start, top, right: start + paint.measureText(text).width, bottom }, colour(ink));
    }
    document.adoptedStyleSheets = [];
    return found;
})()";

/// Hides what is written, to see what is behind it.
const HIDE: &str = "(() => {
    const sheet = new CSSStyleSheet();
    sheet.replaceSync('*, *::placeholder { color: transparent !important; caret-color: transparent !important; transition: none !important; } [data-waits] { opacity: 1 !important; }');
    document.adoptedStyleSheets = [sheet];
    return new Promise((done) => requestAnimationFrame(() => setTimeout(done, 200)));
})()";

fn light(colour: [f64; 3]) -> f64 {
    let part = |one: f64| match one / 255.0 {
        low if low <= 0.04045 => low / 12.92,
        high => ((high + 0.055) / 1.055).powf(2.4),
    };
    0.2126 * part(colour[0]) + 0.7152 * part(colour[1]) + 0.0722 * part(colour[2]) + 0.05
}

/// The worst contrast of this text with the points that are behind it.
fn worst(text: &Value, picture: &[u8]) -> f64 {
    let number = |at: usize| u32::from_le_bytes(picture[at..at + 4].try_into().unwrap()) as usize;
    let (start, width, height) = (number(10), number(18), number(22));
    let place: Vec<usize> = serde_json::from_value(text["place"].clone()).unwrap();
    let ink: Vec<f64> = serde_json::from_value(text["ink"].clone()).unwrap();
    let mut least = f64::MAX;
    for y in (place[1]..place[3].min(height)).step_by(2) {
        for x in (place[0]..place[2].min(width)).step_by(2) {
            let at = start + ((height - 1 - y) * width + x) * 4;
            let behind = [2, 1, 0].map(|part| f64::from(picture[at + part]));
            let part = ink[3] / 255.0;
            let front = [0, 1, 2].map(|one| ink[one] * part + behind[one] * (1.0 - part));
            let (one, other) = (light(front), light(behind));
            least = least.min(one.max(other) / one.min(other));
        }
    }
    least
}

/// Reads all that is shown now. What is too pale is told with its place.
fn read(scene: &Scene, name: &str, too_pale: &RefCell<Vec<String>>) {
    let interface = scene.browser.interface();
    interface.until("document.getAnimations().every((one) => one.playState !== 'running' || one.timeline !== document.timeline)");
    let texts = interface.eval(TEXTS);
    let texts = texts.as_array().unwrap();
    assert!(texts.len() > 3, "{name}: {texts:?}");
    interface.eval(HIDE);
    let picture = scene.browser.picture();
    interface.eval("document.adoptedStyleSheets = []; 0");
    let mut all: Vec<_> = texts
        .iter()
        .map(|text| (worst(text, &picture), text))
        .collect();
    all.sort_by(|one, other| one.0.total_cmp(&other.0));
    println!(
        "{name}: {} texts, {:.2} {}",
        all.len(),
        all[0].0,
        all[0].1["text"]
    );
    let pale = all.iter().filter(|(contrast, _)| *contrast < LEAST);
    too_pale
        .borrow_mut()
        .extend(pale.map(|(contrast, text)| format!("{name}: {contrast:.2} {text}")));
}

/// The bars and everything that opens above the page.
fn read_everything(scene: &Scene, name: &str, too_pale: &RefCell<Vec<String>>) {
    let interface = scene.browser.interface();
    let address = scene.browser.get("S.page.url");
    let page = scene.browser.page(address.as_str().unwrap());
    let see = |part: &str, shown: &str| {
        interface.until(&format!("document.querySelector('{shown}')"));
        read(scene, &format!("{name}, {part}"), too_pale);
        interface.eval("document.querySelector('.backdrop')?.onpointerdown({})");
        interface.until("!document.querySelector('.backdrop')");
    };
    see("bars", ".sidebar");
    page.right_click("h1");
    see("menu of the page", ".menu");
    interface.click("#menu-button");
    see("menu", ".menu");
    interface.click("#site-button");
    see("site", ".site-panel");
    scene.browser.run("palette");
    see("search", ".palette");
}

#[test]
fn what_is_written_on_the_glass_can_be_read_above_any_page() {
    const PAGES: [(&str, &str); 3] = [
        ("white", "#fff"),
        ("black", "#000"),
        (
            "colours",
            "repeating-linear-gradient(45deg, #f00 0 40px, #ff0 0 80px, #0f0 0 120px, #0ff 0 160px, #00f 0 200px, #f0f 0 240px)",
        ),
    ];
    let too_pale = RefCell::new(Vec::new());
    for theme in ["light", "dark"] {
        with_scene(json!({ "theme": theme, "glass": 0 }), |scene| {
            fill(scene);
            rest(scene);
            fold(scene, &["À lire", "Maison"]);
            scene.show("cotesauvage");
            let interface = scene.browser.interface();
            let address = scene.browser.get("S.page.url");
            let page = scene.browser.page(address.as_str().unwrap());
            let paint = |ground: &str| {
                page.eval(&format!(
                    "document.body.innerHTML = '<h1>Brume</h1>'; document.body.style = 'height: 100vh; margin: 0; background: {ground}'; 0"
                ));
            };
            for (name, ground) in PAGES {
                paint(ground);
                read_everything(scene, &format!("{theme}, clear, {name}"), &too_pale);
            }
            scene.browser.set("glass", json!(100));
            read_everything(scene, &format!("{theme}, tinted"), &too_pale);
            scene.browser.set("tabLayout", json!("horizontal"));
            interface.until("document.querySelector('.tab-strip')");
            read(scene, &format!("{theme}, tabs at the top"), &too_pale);
            scene.browser.set("tabLayout", json!("vertical"));
            interface.until("document.querySelector('.sidebar')");
            scene.browser.run("new-tab");
            interface.until("document.querySelector('.search')");
            read(scene, &format!("{theme}, new tab"), &too_pale);
            for part in ["Apparence", "Vie privée", "Mots de passe"] {
                open_settings(&scene.browser, part);
                read(scene, &format!("{theme}, {part}"), &too_pale);
            }
            scene.show("cotesauvage");
            for (feature, value) in [
                ("prefers-reduced-transparency", "reduce"),
                ("prefers-contrast", "more"),
            ] {
                let asked = json!({ "features": [{ "name": feature, "value": value }] });
                interface.call("Emulation.setEmulatedMedia", asked);
                interface.until("document.documentElement.hasAttribute('data-solid')");
                read_everything(scene, &format!("{theme}, {feature}"), &too_pale);
            }
        });
    }
    let too_pale = too_pale.into_inner();
    assert!(too_pale.is_empty(), "{}", too_pale.join("\n"));
}

/// The pages that warn are drawn above the hills, which take the colour of the user: the text goes down to them in a small window.
#[test]
fn a_warning_can_be_read_above_the_hills() {
    const PROBLEMS: [(&str, &str); 6] = [
        ("no encryption", "kind: 'unencrypted'"),
        (
            "fake site",
            "kind: 'phishing', address: 'https://un-nom-de-site-vraiment-tres-long-qui-prend-deux-lignes.avec-une-suite-aussi-longue-que-lui.example/'",
        ),
        (
            "blocked page",
            "kind: 'blocked', address: 'https://un-nom-de-site-vraiment-tres-long-qui-prend-deux-lignes.avec-une-suite-aussi-longue-que-lui.example/'",
        ),
        ("no page", "kind: 'load', error: 'name-not-found'"),
        ("certificate", "kind: 'load', error: 'certificate'"),
        ("stopped page", "kind: 'crashed'"),
    ];
    let too_pale = RefCell::new(Vec::new());
    for theme in ["light", "dark"] {
        let window = json!({ "x": 0, "y": 0, "width": 640, "height": 480, "maximized": false });
        with_scene(json!({ "theme": theme, "window": window }), |scene| {
            let interface = scene.browser.interface();
            pin(scene, &PINNED);
            scene.browser.run("new-tab");
            interface.until("document.querySelectorAll('.favourites li').length > 4");
            for accent in ["#1f3df0", "#f2b705", "#7a3ff2"] {
                scene.browser.set("accent", json!(accent));
                scene
                    .browser
                    .until(&format!("S.settings.accent === '{accent}'"));
                read(scene, &format!("{theme}, {accent}, new tab"), &too_pale);
                for (name, problem) in PROBLEMS {
                    interface.eval(&format!(
                        "(() => {{ const {{ state, change }} = FILES['bridge.js'];
                        state.page = {{ ...state.page, kind: 'page', url: 'https://un-nom-de-site-vraiment-tres-long-qui-prend-deux-lignes.avec-une-suite-aussi-longue-que-lui.example/', site: 'un-nom-de-site-vraiment-tres-long-qui-prend-deux-lignes.avec-une-suite-aussi-longue-que-lui.example', problem: {{ {problem} }} }};
                        change({{ risk: `${{state.page.tab}} https://un-nom-de-site-vraiment-tres-long-qui-prend-deux-lignes.avec-une-suite-aussi-longue-que-lui.example/` }}); }})(); 0"
                    ));
                    interface.until("document.querySelector('.problem')");
                    for place in ["top", "bottom"] {
                        let to = if place == "top" { "0" } else { "9999" };
                        interface.eval(&format!(
                            "document.querySelector('.problem').scrollTop = {to}; 0"
                        ));
                        read(
                            scene,
                            &format!("{theme}, {accent}, {name}, {place}"),
                            &too_pale,
                        );
                    }
                }
                interface.eval("(() => { const { state, change } = FILES['bridge.js'];
                    state.page = { ...state.page, kind: 'new-tab', problem: null }; change({}); })(); 0");
            }
        });
    }
    let too_pale = too_pale.into_inner();
    assert!(too_pale.is_empty(), "{}", too_pale.join("\n"));
}
