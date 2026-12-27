//! The address bar. It always names the page on the screen.

use url::Url;

use super::{Look, icon_button};
use crate::{
    art::{Icon, icons},
    geometry::Area,
    pen::{Ink, Pen, SIZE, width},
    scene::{Id, Role},
    state::{Kind, Page, Tab},
    texts::Texts,
    vault,
};

pub const HEIGHT: f64 = 36.0;

/// The host and the port of an address, or nothing.
pub fn host_of(address: &str) -> String {
    let Ok(url) = Url::parse(address) else {
        return String::new();
    };
    match (url.host_str(), url.port()) {
        (Some(host), Some(port)) => format!("{host}:{port}"),
        (Some(host), None) => host.to_owned(),
        _ => String::new(),
    }
}

/// Address without what everyone expects: the encrypted protocol and an empty path.
pub fn short(address: &str) -> &str {
    let address = address.strip_prefix("https://").unwrap_or(address);
    match address.strip_suffix('/') {
        Some(host) if !host.is_empty() && !host.contains(['/', '?', '#']) => host,
        _ => address,
    }
}

pub fn title_of(tab: &Tab, texts: Texts) -> String {
    if tab.veiled {
        return texts.get("tab.veiled");
    }
    match tab.kind {
        Kind::NewTab => return texts.get("tab.new"),
        Kind::Settings => return texts.get("settings.title"),
        Kind::Page => {}
    }
    if !tab.title.is_empty() {
        return tab.title.clone();
    }
    // The tabs opened from one site would all have the same name.
    let host = host_of(&tab.url);
    if tab.waiting || host.is_empty() {
        short(&tab.url).to_owned()
    } else {
        host
    }
}

pub fn draw(pen: &mut Pen<'_>, area: Area) {
    let colors = pen.colors;
    pen.field = Some(area);
    let is_typing = pen.view.typing.is_some();
    let is_hovered = is_typing
        || matches!(
            pen.view.hover,
            Some(Id::Site | Id::Address | Id::Zoom | Id::Blocked | Id::Logins | Id::Bookmark)
        );
    let inside = if is_hovered {
        colors.raised
    } else {
        colors.surface
    };
    pen.framed(area, colors.line_strong, inside);
    let cell = pen.cell();
    let box_ = Area::new(
        area.x + cell,
        area.y + cell,
        area.width - 2.0 * cell,
        area.height - 2.0 * cell,
    );
    let state = pen.state;
    let Some(page) = state.page.as_ref().filter(|page| page.kind == Kind::Page) else {
        let side = 12.0 + pen.icon_side();
        let icon = Area::new(box_.x, box_.y, side, box_.height);
        pen.icon(&icons::MAGNIFYING_GLASS, icon, colors.ink_soft);
        let field = Area::new(
            icon.right(),
            box_.y,
            box_.right() - icon.right(),
            box_.height,
        );
        let name = pen.texts.get("address.label");
        pen.part(Id::Address, field, Role::Field, name);
        let text = pen.texts.get("address.placeholder");
        let ink = pen.ink(colors.ink_soft);
        pen.text(
            &text,
            Area::new(field.x + 6.0, field.y, field.width - 12.0, field.height),
            ink,
        );
        return;
    };
    let left = site_button(pen, page, box_, area.width > 324.0);
    let right = chips(pen, page, box_);
    let field = Area::new(left, box_.y, (right - left).max(0.0), box_.height);
    let name = pen.texts.get("address.label");
    let part = pen.part(Id::Address, field, Role::Field, name);
    part.value.clone_from(&page.url);
    let place = Area::new(field.x + 6.0, field.y, field.width - 12.0, field.height);
    if !is_typing {
        readable(pen, page, place);
    }
}

/// The state of the connection: its icon and its name, then what it says when it is a risk.
pub fn connection(page: &Page) -> (&'static Icon, &'static str, Option<&'static str>) {
    let is_broken = page
        .problem
        .as_ref()
        .is_some_and(|problem| problem.error == "certificate");
    if is_broken {
        return (&icons::WARNING, "site.broken", Some("site.broken-short"));
    }
    match page.connection.as_str() {
        "secure" => (&icons::LOCK_SIMPLE, "site.secure", None),
        "insecure" => {
            let warning = Some("site.insecure-short");
            (&icons::LOCK_SIMPLE_OPEN, "site.insecure", warning)
        }
        "none" => (&icons::GLOBE, "site.none", None),
        _ => (&icons::GLOBE, "site.local", None),
    }
}

/// Returns where it ends.
fn site_button(pen: &mut Pen<'_>, page: &Page, inside: Area, has_room: bool) -> f64 {
    let colors = pen.colors;
    let (icon, key, warning) = connection(page);
    let is_risky = warning.is_some();
    let warning = warning
        .filter(|_| has_room)
        .map(|warning| pen.texts.get(warning));
    let text = warning
        .as_deref()
        .map_or(0.0, |text| 4.0 + width(text, SIZE));
    let side = pen.icon_side();
    let area = Area::new(inside.x, inside.y, 12.0 + side + text, inside.height);
    let behind = pen.behind(Id::Site, pen.view.site.is_some());
    if let Some(color) = behind {
        pen.fill(area, color);
    }
    let color = if is_risky && behind.is_none() {
        colors.danger
    } else if behind.is_some() {
        colors.ink
    } else {
        colors.ink_soft
    };
    pen.icon(
        icon,
        Area::new(area.x + 6.0, area.y, side, area.height),
        color,
    );
    if let Some(text) = warning {
        let left = area.x + 6.0 + side + 4.0;
        let place = Area::new(left, area.y, area.right() - 6.0 - left, area.height);
        let ink = Ink {
            weight: 650,
            ..pen.ink(color)
        };
        pen.text(&text, place, ink);
    }
    let name = format!("{}. {}", pen.texts.get(key), pen.texts.get("site.open"));
    pen.part(Id::Site, area, Role::Button, name);
    if pen.view.focus == Some(Id::Site) {
        pen.focus(area);
    }
    area.right()
}

/// The shield: its icon, its name, how much it stopped, and whether it is off.
pub fn shield(pen: &Pen<'_>, page: &Page) -> (&'static Icon, String, Option<String>, bool) {
    let is_on = pen.state.settings.blocker;
    if page.blocker_off || !is_on {
        let why = if is_on {
            "blocker.off-here"
        } else {
            "blocker.off-everywhere"
        };
        return (&icons::SHIELD_SLASH, pen.texts.get(why), None, true);
    }
    let name = pen.texts.count("blocker.count", page.blocked);
    let count = (page.blocked > 0).then(|| page.blocked.to_string());
    (&icons::SHIELD_CHECK, name, count, false)
}

/// The zoom, when it is not the usual one.
pub fn zoom(pen: &Pen<'_>, page: &Page) -> Option<String> {
    let is_other = (page.zoom - 100.0).abs() > 0.01 && page.zoom > 0.0;
    is_other.then(|| pen.texts.percent(page.zoom.round() as u64))
}

/// The star of the bookmarks, and its name.
pub fn star(page: &Page) -> (&'static Icon, &'static str) {
    if page.bookmark.is_some() {
        (&icons::STAR_FILL, "action.bookmark-edit")
    } else {
        (&icons::STAR, "action.bookmark")
    }
}

/// The form of the bookmark of the page is open.
pub fn is_form_open(pen: &Pen<'_>) -> bool {
    let form = pen.view.form.as_ref();
    form.is_some_and(|form| form.chosen.is_none())
}

/// What is known about the page, on the right. Returns where it starts.
fn chips(pen: &mut Pen<'_>, page: &Page, inside: Area) -> f64 {
    let button = |end: f64| Area::new(end - 32.0, inside.y, 32.0, inside.height);
    let mut end = inside.right();
    let look = Look {
        color: page.bookmark.map(|_| pen.colors.lamp),
        is_open: is_form_open(pen),
        ..Look::default()
    };
    let (icon, key) = star(page);
    let name = pen.texts.get(key);
    icon_button(pen, Id::Bookmark, button(end), icon, name, look);
    end -= 32.0;
    if vault::accounts(pen.state).next().is_some() {
        let look = Look {
            is_open: pen.view.accounts.is_some(),
            ..Look::default()
        };
        let name = pen.texts.get("vault.open");
        icon_button(pen, Id::Logins, button(end), &icons::KEY, name, look);
        end -= 32.0;
    }
    let (icon, name, text, is_off) = shield(pen, page);
    end = chip(
        pen,
        Id::Blocked,
        (inside, end),
        Some(icon),
        text,
        (name, is_off),
    );
    if let Some(text) = zoom(pen, page) {
        let name = pen.texts.get("zoom.reset");
        end = chip(
            pen,
            Id::Zoom,
            (inside, end),
            None,
            Some(text),
            (name, false),
        );
    }
    end
}

/// A small button with an icon, a text or both, that ends at `end`. Returns where it starts.
fn chip(
    pen: &mut Pen<'_>,
    id: Id,
    (inside, end): (Area, f64),
    icon: Option<&'static Icon>,
    text: Option<String>,
    (name, is_off): (String, bool),
) -> f64 {
    let letters = text.as_deref().map_or(0.0, |text| width(text, SIZE));
    let picture = if icon.is_some() { pen.icon_side() } else { 0.0 };
    let gap = if icon.is_some() && text.is_some() {
        4.0
    } else {
        0.0
    };
    let size = 12.0 + picture + gap + letters;
    let area = Area::new(end - size, inside.y, size, inside.height);
    let behind = pen.behind(id, false);
    if let Some(color) = behind {
        pen.fill(area, color);
    }
    let color = if is_off {
        pen.colors.danger
    } else if behind.is_some() {
        pen.colors.ink
    } else {
        pen.colors.ink_soft
    };
    if let Some(icon) = icon {
        pen.icon(
            icon,
            Area::new(area.x + 6.0, area.y, picture, area.height),
            color,
        );
    }
    if let Some(text) = text {
        let place = Area::new(area.x + 6.0 + picture + gap, area.y, letters, area.height);
        pen.text(&text, place, pen.ink(color));
    }
    pen.part(id, area, Role::Button, name);
    if pen.view.focus == Some(id) {
        pen.focus(area);
    }
    area.x
}

/// The address with its site standing out, the last part to be cut.
fn readable(pen: &mut Pen<'_>, page: &Page, area: Area) {
    let soft = pen.ink(pen.colors.ink_soft);
    let (start, site, rest) = parts(&page.url, page.site.as_deref());
    if site.is_empty() {
        pen.text(&page.url, area, soft);
        return;
    }
    let (first, middle) = (width(start, SIZE), width(site, SIZE).min(area.width));
    // The end gives up its place first, then what is before the site.
    let first = first.min(area.width - middle);
    let last = (area.width - middle - first).max(0.0);
    let ink = Ink {
        is_cut_left: true,
        ..soft
    };
    pen.text(start, Area::new(area.x, area.y, first, area.height), ink);
    let ink = Ink {
        weight: 600,
        ..pen.ink(pen.colors.ink)
    };
    pen.text(
        site,
        Area::new(area.x + first, area.y, middle, area.height),
        ink,
    );
    pen.text(
        rest,
        Area::new(area.x + first + middle, area.y, last, area.height),
        soft,
    );
}

/// What comes before the site, the site with its port, and the rest. Without a host, only the first one.
pub fn parts<'a>(address: &'a str, site: Option<&str>) -> (&'a str, &'a str, &'a str) {
    let whole = (address, "", "");
    let Ok(url) = Url::parse(address) else {
        return whole;
    };
    let host = host_of(address);
    let Some(start) = address.find(&host).filter(|_| !host.is_empty()) else {
        return whole;
    };
    let end = start + host.len();
    let name = url.host_str().unwrap_or_default();
    let site = site.filter(|site| name.ends_with(site)).unwrap_or(name);
    let site_start = start + name.len() - site.len();
    let first = if url.scheme() == "https" { start } else { 0 };
    let rest = &address[end..];
    let rest = if rest == "/" { "" } else { rest };
    (&address[first..site_start], &address[site_start..end], rest)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_site_stands_out() {
        for (address, site, expected) in [
            (
                "https://www.a.test/x?y",
                Some("a.test"),
                ("www.", "a.test", "/x?y"),
            ),
            ("https://a.test/", Some("a.test"), ("", "a.test", "")),
            (
                "http://a.test:8080/",
                Some("a.test"),
                ("http://", "a.test:8080", ""),
            ),
            // The site does not come from this address: all of the host stands out.
            (
                "https://www.a.test/",
                Some("b.test"),
                ("", "www.a.test", ""),
            ),
            ("about:blank", None, ("about:blank", "", "")),
        ] {
            assert_eq!(parts(address, site), expected, "{address}");
        }
    }

    #[test]
    fn addresses_are_shortened() {
        assert_eq!(short("https://a.test/"), "a.test");
        assert_eq!(short("https://a.test/x/"), "a.test/x/");
        assert_eq!(short("http://a.test/"), "http://a.test/");
    }
}
