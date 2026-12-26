//! With the colors that the user chose for the whole system, nothing is said by a color alone.

mod common;

use brume_native::{Contrast, Id, Theme};
use common::Screen;
use serde_json::{Value, json};

const YELLOW: Theme = Theme::Contrast(Contrast {
    paper: 0xff00_0000,
    ink: 0xffff_ffff,
    link: 0xffff_ff00,
    selection: 0xff1a_ebff,
    on_selection: 0xff00_0000,
});

/// What a button looks like in a small window, where it has no text.
fn button(id: Id, scale: f64, theme: Theme, changes: Value) -> Vec<u32> {
    let screen = Screen::new((560.0, 420.0), scale, theme, changes);
    let area = screen.area(id);
    let row = |y: i32| {
        let start = (y * screen.size.0) as usize;
        &screen.pixels[start + area.left as usize..start + area.right as usize]
    };
    (area.top..area.bottom).flat_map(row).copied().collect()
}

#[test]
fn an_alert_is_seen_without_its_color() {
    let mode = |proxy: &str| json!({ "settings": { "mullvad": proxy != "off" }, "proxy": proxy });
    let file = |state: &str| json!({ "downloads": [{ "id": 1, "name": "a.exe", "state": state }] });
    for scale in [1.0, 1.25, 1.5, 2.0] {
        for theme in [YELLOW, Theme::Light, Theme::Dark] {
            let look = |id, changes| button(id, scale, theme, changes);
            let gone = look(Id::Mullvad, mode("unreachable"));
            assert_ne!(gone, look(Id::Mullvad, mode("off")), "{scale}");
            let usual = look(Id::Downloads, file("done"));
            for state in ["dangerous", "failed"] {
                assert_ne!(
                    look(Id::Downloads, file(state)),
                    usual,
                    "{state} at {scale}"
                );
            }
        }
    }
}
