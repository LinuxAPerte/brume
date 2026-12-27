//! The pages with pictures on several screens, with their real fonts and their real controls.

use std::{env, path::Path};

use windows::core::w;

use super::{
    View,
    colors::{DAY, NIGHT},
    events::tests::out_of_sight,
    look::Look,
    page::{Page, Part},
    progress::Progress,
    window::{SCREEN, Window},
};
use crate::{
    install::Step,
    screens::{Language, Screen},
    styles::Style,
};

#[path = "../../../../tests/setup/harness/capture.rs"]
mod capture;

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

fn pages() -> [(&'static str, Screen<'static>, Option<Progress>); 5] {
    let version = "0.4.4";
    let styles = Screen::Styles {
        version,
        chosen: Style::Simple,
        can_try: true,
        is_tried: false,
        is_update: false,
    };
    let (from, to) = ("0.4.3", version);
    let installed = Screen::Installed {
        version,
        is_update: false,
    };
    [
        ("1-choix", styles, None),
        ("2-mise-a-jour", Screen::Update { from, to }, None),
        ("3-ancienne", Screen::UpdateWithStyle { from, to }, None),
        (
            "4-travail",
            Screen::Installing(Step::Replacement),
            Some(Progress::new(1, 4)),
        ),
        ("5-fin", installed, None),
    ]
}

#[test]
fn the_pages_fit_in_every_screen() {
    out_of_sight(w!("brume-setup-styles"), || {
        let window = Window::open().unwrap();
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
            let palette = if scale == 100 { DAY } else { NIGHT };
            let cell = window.look.borrow().cell;
            window.look.replace(Look::new(palette, cell));
            for language in [Language::English, Language::French] {
                for (name, screen, progress) in pages() {
                    let mut dialog = screen.dialog(language, None);
                    if screen.shows_brume() {
                        dialog.view = View::Rising(Style::ALL[usize::from(scale != 100)]);
                    }
                    window.show(&dialog, progress).unwrap();
                    let shown = window.shown.borrow();
                    let page = &shown.as_ref().unwrap().page;
                    let cell = window.look.borrow().cell;
                    check(page, cell);
                    assert!(page.width <= width && page.height <= height);
                    // What moves has its place on every screen, and the pictures can be read.
                    assert!(page.scene_height >= 66 * cell, "{width} {scale}");
                    assert!(page.picture.0 >= 260, "{width} {scale}: {:?}", page.picture);
                    let size = (page.width, page.height);
                    drop(shown);
                    if let Some(folder) = env::var_os("BRUME_PICTURES") {
                        let language = match language {
                            Language::French => "fr",
                            Language::English => "en",
                        };
                        let name = format!("{name}-{language}-{width}x{height}-{scale}.png");
                        capture::capture(window.handle, size, &Path::new(&folder).join(name));
                    }
                }
            }
        }
    });
}

#[test]
fn a_card_is_chosen_like_any_other_choice() {
    out_of_sight(w!("brume-setup-choice"), || {
        let window = Window::open().unwrap();
        let screen = |chosen| Screen::Styles {
            version: "0.4.0",
            chosen,
            can_try: true,
            is_tried: true,
            is_update: false,
        };
        for style in Style::ALL {
            let dialog = screen(style).dialog(Language::English, None);
            window.show(&dialog, None).unwrap();
            assert_eq!(window.choices().0, style as usize);
            // Back from a trial, the keyboard is where it was.
            assert_eq!(window.focused.get(), Part::Button(1));
        }
        window.choose(Style::Simple as usize);
        assert_eq!(window.choices().0, Style::Simple as usize);
    });
}
