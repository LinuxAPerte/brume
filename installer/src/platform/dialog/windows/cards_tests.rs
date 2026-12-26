//! The page of the styles on several screens, with its real fonts and its real controls.

use std::{env, path::Path};

use windows::{Win32::UI::WindowsAndMessaging::GetWindowTextW, core::w};

use super::{
    cards::{Cards, StylePart},
    events::tests::out_of_sight,
    page::{Page, Part},
    window::{SCREEN, Window},
};
use crate::{
    screens::{Language, Screen, style_words},
    styles::Style,
};

#[path = "../../../../tests/setup/harness/capture.rs"]
mod capture;

const PICTURES: [StylePart; 2] = [
    StylePart::Picture(Style::Simple),
    StylePart::Picture(Style::Pixel),
];

/// Everything is in the window, and nothing covers anything else: only the rings of the focus can meet.
fn check(page: &Page, cell: i32) {
    for (index, (part, area)) in page.controls.iter().enumerate() {
        let area = area.grown(-2 * cell);
        assert!(area.width > 0 && area.height > 0, "{part:?}");
        assert!(area.x >= 0 && area.x + area.width <= page.width, "{part:?}");
        assert!(area.y >= page.scene_height && area.y + area.height <= page.height);
        for (other, place) in &page.controls[index + 1..] {
            let place = place.grown(-2 * cell);
            let is_apart = area.x + area.width <= place.x
                || place.x + place.width <= area.x
                || area.y + area.height <= place.y
                || place.y + place.height <= area.y;
            assert!(is_apart, "{part:?} covers {other:?}");
        }
    }
}

fn text_of(window: &Window, wanted: Part) -> String {
    let shown = window.shown.borrow();
    let mut controls = shown.iter().flat_map(|shown| &shown.controls);
    let control = controls.find(|(part, _)| *part == wanted).unwrap().1;
    let mut text = [0; 200];
    // SAFETY: plain query of a control of this thread.
    let length = unsafe { GetWindowTextW(control, &mut text) } as usize;
    String::from_utf16_lossy(&text[..length])
}

#[test]
fn the_page_fits_in_every_screen() {
    out_of_sight(w!("brume-setup-styles"), || {
        let window = Window::open().unwrap();
        let folder = Path::new(r"C:\Users\Zoe\AppData\Local\Programs\Brume");
        let screen = Screen::Styles {
            version: "0.4.0",
            folder,
            is_update: false,
        };
        for (width, height, scale) in [
            (1920, 1040, 100),
            (1920, 1032, 125),
            (2560, 1392, 150),
            (3840, 2080, 200),
            (1920, 1032, 200),
            (1366, 728, 100),
            (1024, 728, 100),
        ] {
            SCREEN.set(Some((width, height, 96 * scale / 100)));
            for language in [Language::English, Language::French] {
                for is_large in [false, true] {
                    let mut dialog = screen.dialog(language, Some(true));
                    let words = style_words(language);
                    let mut cards = Cards::new(words, &[Style::Simple], true);
                    if is_large {
                        dialog = cards.enlarge(&dialog);
                    }
                    window.show_styles(&dialog, cards).unwrap();
                    let shown = window.shown.borrow();
                    let page = &shown.as_ref().unwrap().page;
                    let cell = window.look.borrow().cell;
                    check(page, cell);
                    assert!(page.width <= width && page.height <= height);
                    let pictures = (page.controls.iter())
                        .filter(|(part, _)| PICTURES.map(Part::Style).contains(part));
                    for (_, area) in pictures {
                        let smallest = if is_large { width / 3 } else { 260 };
                        assert!(area.width >= smallest, "{width} {scale}: {area:?}");
                    }
                    let size = (page.width, page.height);
                    drop(shown);
                    if let (Some(folder), Language::French) =
                        (env::var_os("BRUME_PICTURES"), language)
                    {
                        let kind = if is_large { "grand" } else { "choix" };
                        let name = format!("styles-{kind}-{width}x{height}-{scale}.png");
                        capture::capture(window.handle, size, &Path::new(&folder).join(name));
                    }
                }
            }
        }
    });
}

#[test]
fn the_page_says_what_the_choice_does() {
    out_of_sight(w!("brume-setup-choice"), || {
        let window = Window::open().unwrap();
        let words = style_words(Language::English);
        let dialog = Screen::Styles {
            version: "0.4.0",
            folder: Path::new(r"C:\folder"),
            is_update: false,
        }
        .dialog(Language::English, None);
        let cards = Cards::new(words, &[Style::Simple], false);
        window.show_styles(&dialog, cards).unwrap();
        let hint = || text_of(&window, Part::Style(StylePart::Hint));
        assert_eq!(hint(), words.hints[1]);
        window.click(StylePart::Tick(Style::Pixel));
        assert_eq!(hint(), words.hints[3]);
        window.click(StylePart::Tick(Style::Simple));
        assert_eq!(hint(), words.hints[2]);
        // Without any style, the first button does nothing.
        window.click(StylePart::Tick(Style::Pixel));
        assert_eq!(hint(), words.hints[0]);
        window.press(Some(0));
        assert_eq!(window.answer(), None);
        let shade = || text_of(&window, Part::Style(StylePart::Shade));
        let before = shade();
        window.click(StylePart::Shade);
        assert!(shade() != before && words.shades.contains(&shade().as_str()));
        window.press(Some(1));
        assert_eq!(window.answer(), Some(1));
    });
}
