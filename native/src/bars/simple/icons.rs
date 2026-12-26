//! The icons of the tabs and of the pinned sites.

use crate::{
    art::{Symbol, icons::symbols},
    bars::address::host_of,
    fonts::SYSTEM,
    geometry::Area,
    pen::{Ink, Pen},
    state::{Kind, Tab},
    theme::Color,
};

/// How large they are.
#[derive(Clone, Copy)]
pub struct Size {
    pub site: f64,
    /// Those of Brume.
    pub symbol: f64,
    /// Of the letter that stands for an icon.
    pub letter: f64,
    /// Of the corners.
    pub radius: f64,
}

pub const ROW: Size = Size {
    site: 18.0,
    symbol: 20.0,
    letter: 11.0,
    radius: 4.0,
};
pub const PIN: Size = Size {
    site: 22.0,
    symbol: 20.0,
    letter: 11.0,
    radius: 4.0,
};
/// Next to the name of a folded group.
pub const SMALL: Size = Size {
    site: 16.0,
    symbol: 16.0,
    letter: 11.0,
    radius: 4.0,
};
/// In a narrow column, four for each folded group.
pub const TILE: Size = Size {
    site: 15.0,
    symbol: 15.0,
    letter: 10.0,
    radius: 4.0,
};

/// Of a bookmark, in a new tab.
pub const CARD: Size = Size {
    site: 34.0,
    symbol: 34.0,
    letter: 18.0,
    radius: 8.0,
};

pub fn tab(pen: &mut Pen<'_>, tab: &Tab, area: Area, size: Size, color: Color) {
    let strength = pen.strength;
    if tab.waiting && !tab.veiled {
        pen.strength *= 0.45;
    }
    let is_page = !tab.veiled && tab.kind == Kind::Page;
    let icon = if tab.veiled {
        Some(&symbols::EYE_SLASH)
    } else if tab.kind == Kind::Settings {
        Some(&symbols::GEAR)
    } else if is_page && tab.loading {
        wait(pen, area.middle(size.site.min(16.0), size.site.min(16.0)));
        None
    } else if is_page && tab.problem {
        Some(&symbols::WARNING)
    } else if is_page && tab.bubble {
        Some(&symbols::BUBBLE)
    } else {
        of_site(pen, tab, area, size);
        None
    };
    if let Some(icon) = icon {
        pen.symbol(icon, area, size.symbol, color);
    }
    pen.strength = strength;
}

/// The icon that the site gave, the first letter of its name, or the sign of Brume for a new tab.
fn of_site(pen: &mut Pen<'_>, tab: &Tab, area: Area, size: Size) {
    let is_pale = tab.is_asleep();
    let strength = pen.strength;
    if is_pale {
        pen.strength *= 0.55;
    }
    let pixels = pen.units.pixels(size.site);
    let icon = if tab.kind == Kind::NewTab {
        pen.gallery.logo(pixels)
    } else {
        let version = tab.icon;
        version.and_then(|version| pen.gallery.icon(tab.id, version, pixels))
    };
    let place = area.middle(size.site, size.site);
    if let Some(icon) = icon {
        let frame = Some(pen.shape(place, size.radius));
        pen.framed_picture(&icon, (place.x, place.y), 1, (frame, is_pale));
    } else {
        letter(pen, &host_of(&tab.url), place, size);
    }
    pen.strength = strength;
}

/// The icon that Brume keeps for a site, by the name of its file.
pub fn kept(pen: &mut Pen<'_>, name: Option<&str>, title: &str, area: Area, size: Size) {
    let place = area.middle(size.site, size.site);
    // The others are only read once they are in sight.
    let is_seen = !pen.units.rect(place).common(pen.clip.area).is_empty();
    let name = name.filter(|_| is_seen);
    let pixels = pen.units.pixels(size.site);
    if let Some(icon) = name.and_then(|name| pen.gallery.kept_icon(name, pixels)) {
        let frame = Some(pen.shape(place, size.radius));
        pen.framed_picture(&icon, (place.x, place.y), 1, (frame, false));
    } else {
        letter(pen, title, place, size);
    }
}

fn letter(pen: &mut Pen<'_>, name: &str, place: Area, size: Size) {
    let name = name.strip_prefix("www.").unwrap_or(name).trim();
    let Some(letter) = name.chars().next() else {
        return pen.symbol(&symbols::GLOBE, place, size.symbol, pen.colors.ink);
    };
    pen.round(place, size.radius, pen.colors.press);
    let ink = Ink {
        weight: SYSTEM + 700,
        size: size.letter,
        line: size.site,
        ..pen.plain(pen.colors.ink)
    };
    let letter: String = letter.to_uppercase().collect();
    let width = pen.width(&letter, ink);
    pen.text(&letter, place.middle(width, size.site), ink);
}

/// A quarter of a circle, at each eighth of its way around.
const TURNS: [Symbol; 8] = [
    turn("M3.050 3.050A7 7 0 0 1 12.950 3.050"),
    turn("M8 1A7 7 0 0 1 15 8"),
    turn("M12.950 3.050A7 7 0 0 1 12.950 12.950"),
    turn("M15 8A7 7 0 0 1 8 15"),
    turn("M12.950 12.950A7 7 0 0 1 3.050 12.950"),
    turn("M8 15A7 7 0 0 1 1 8"),
    turn("M3.050 12.950A7 7 0 0 1 3.050 3.050"),
    turn("M1 8A7 7 0 0 1 8 1"),
];
static WAITING: [Symbol; 8] = TURNS;
/// Milliseconds of each one.
const TURN: u64 = 100;

const fn turn(path: &'static str) -> Symbol {
    Symbol {
        side: 16.0,
        line: 2.0,
        path,
    }
}

/// A page is on its way.
fn wait(pen: &mut Pen<'_>, area: Area) {
    let step = if pen.view.moves() {
        pen.wake_in((TURN - pen.view.now % TURN) as u32);
        pen.view.now / TURN % 8
    } else {
        0
    };
    pen.ring(area, area.width / 2.0, 2.0, pen.colors.press);
    let color = pen.colors.lamp;
    pen.symbol(&WAITING[step as usize], area, area.width, color);
}
