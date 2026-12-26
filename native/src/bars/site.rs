//! The panel of the site, under its button.

use super::{
    BAR,
    controls::{follow, frame, scroll_mark, switch},
    newtab::{key, wrapped},
};
use crate::{
    art::{Icon, icons},
    canvas::Clip,
    fonts::{self, TITLE},
    geometry::Area,
    pen::{Ink, LINE, Pen, SIZE},
    scene::{Id, Role},
    site::{self, Panel},
};

/// Width under the button, and in the middle of the page.
const DOCKED: f64 = 384.0;
const CENTRED: f64 = 440.0;
const PADDING: f64 = 16.0;
/// Between two parts.
const GAP: f64 = 12.0;
const TITLE_LINE: f64 = 28.0;
/// Between the box and the edge of the window, on its sides and under it.
const EDGE: f64 = 8.0;
const UNDER: f64 = 16.0;
/// Between an icon and its text.
const SPACE: f64 = 10.0;
/// Between a text and its switch.
const APART: f64 = 24.0;
const SWITCH: (f64, f64) = (44.0, 24.0);
const HEADING: f64 = 24.0;
const PERMISSION: f64 = 28.0;
/// The box of the addresses, at most.
const HOSTS: f64 = 176.0;
const AROUND: (f64, f64) = (10.0, 6.0);

/// A part of the panel, with its texts cut in lines.
enum Block {
    Title(Vec<String>),
    Connection {
        icon: &'static Icon,
        title: String,
        details: Vec<String>,
    },
    Choice {
        line: site::Line,
        names: Vec<String>,
        details: Vec<String>,
    },
    ShowHosts,
    Hosts(Vec<Host>),
    Heading,
    Permission {
        rank: usize,
        name: String,
        is_allowed: bool,
    },
}

struct Host {
    said: String,
    lines: Vec<String>,
    count: String,
}

impl Block {
    fn height(&self) -> f64 {
        let lines = |lines: &[String]| lines.len() as f64 * LINE;
        match self {
            Self::Title(title) => title.len() as f64 * TITLE_LINE,
            Self::Connection { details, .. } => LINE + lines(details),
            Self::Choice { names, details, .. } => lines(names) + lines(details),
            Self::ShowHosts => LINE,
            Self::Hosts(hosts) => whole(hosts).min(HOSTS),
            Self::Heading => HEADING,
            Self::Permission { .. } => PERMISSION,
        }
    }

    /// What is above it.
    const fn gap(&self) -> f64 {
        match self {
            Self::Title(_) => 0.0,
            Self::Hosts(_) | Self::Permission { .. } => 8.0,
            _ => GAP,
        }
    }

    fn holds(&self, id: Id) -> bool {
        match (self, id) {
            (Self::Choice { line, .. }, Id::Choice(choice)) => line.choice == choice,
            (Self::ShowHosts, Id::ShowHosts) | (Self::Hosts(_), Id::Hosts) => true,
            (Self::Permission { rank, .. }, Id::Permission(id) | Id::ForgetPermission(id)) => {
                *rank == id
            }
            _ => false,
        }
    }
}

/// The height of all the addresses, with the margins of their box.
fn whole(hosts: &[Host]) -> f64 {
    let lines = hosts
        .iter()
        .map(|host| host.lines.len() as f64 * LINE + 4.0);
    lines.sum::<f64>() + 2.0 * AROUND.1
}

/// From top to bottom.
fn blocks(pen: &Pen<'_>, panel: &Panel, inside: f64) -> Vec<Block> {
    let Some(page) = &pen.state.page else {
        return Vec::new();
    };
    let cut = |text: &str, room: f64| wrapped(text, ((room / pen.letter(SIZE)) as usize).max(1));
    let letters = (inside / (fonts::advance(TITLE) * 11.0 * pen.cell())) as usize;
    let host = super::address::host_of(&page.url);
    let name = page.site.as_ref().unwrap_or(&host);
    let (icon, title, detail) = site::connection(page);
    let mut blocks = vec![
        Block::Title(wrapped(name, letters.max(1))),
        Block::Connection {
            icon,
            title: pen.texts.get(title),
            details: cut(&pen.texts.get(detail), inside - pen.icon_side() - SPACE),
        },
    ];
    let hosts = site::hosts(pen.state);
    let room = inside - SWITCH.0 - APART;
    for line in site::lines(pen.state, pen.texts) {
        let is_blocker = line.choice == site::Choice::Blocker;
        blocks.push(Block::Choice {
            names: cut(&line.name, room),
            details: cut(&line.detail, room),
            line,
        });
        if !is_blocker || hosts.is_empty() {
            continue;
        }
        blocks.push(Block::ShowHosts);
        if panel.shows_hosts {
            let room = inside - 2.0 * (AROUND.0 + pen.cell()) - GAP;
            let hosts = hosts.iter().map(|&(name, count)| Host {
                said: format!("{name}, {count}"),
                lines: cut(name, room - pen.measure(&count.to_string(), SIZE)),
                count: count.to_string(),
            });
            blocks.push(Block::Hosts(hosts.collect()));
        }
    }
    let permissions = site::permissions(pen.state);
    if !permissions.is_empty() {
        blocks.push(Block::Heading);
    }
    for (rank, (name, is_allowed)) in permissions.into_iter().enumerate() {
        blocks.push(Block::Permission {
            rank,
            name: name.to_owned(),
            is_allowed,
        });
    }
    blocks
}

/// Draws the panel, and returns the place that it takes, with its shadow. `page` is under it.
pub fn draw(pen: &mut Pen<'_>, panel: &Panel, page: Area) -> Area {
    let cell = pen.cell();
    let edge = PADDING + cell;
    // Without its button, in the full screen, it is in the middle.
    let wide = if pen.field.is_some() { DOCKED } else { CENTRED };
    let wide = wide.min(pen.width - 2.0 * EDGE);
    let inside = wide - 2.0 * edge;
    let sharp = |length: f64| (length / cell).floor() * cell;
    let (left, top) = match pen.field {
        Some(field) => (field.x, field.y + (field.height + BAR) / 2.0),
        None => (page.x + (page.width - wide) / 2.0, 0.22 * pen.height),
    };
    let left = left.min(pen.width - wide - EDGE).max(EDGE);

    let blocks = blocks(pen, panel, inside);
    // Where each one starts, from the top of the first one.
    let mut tops = Vec::new();
    let mut content = 0.0;
    for block in &blocks {
        tops.push(content + block.gap());
        content += block.gap() + block.height();
    }
    let room = pen.height - top - UNDER - 2.0 * edge;
    let shown = content.min(room).max(LINE);
    let all = Area::new(sharp(left), sharp(top), wide, shown + 2.0 * edge);
    let whole = frame(pen, all, Id::SiteFrame);

    let hidden = (content - shown).max(0.0);
    let mut scroll = panel.scroll.clamp(0.0, hidden);
    for (block, top) in blocks.iter().zip(&tops).filter(|_| panel.is_followed) {
        if panel.current.is_some_and(|current| block.holds(current)) {
            scroll = scroll.min(*top).max(top + block.height() - shown);
        }
    }
    pen.scrolls.site = scroll;
    let former = pen.clip;
    if hidden > 0.0 {
        pen.clip = Clip::sharp(pen.units.rect(all.inside(cell)));
    }
    let first = all.y + edge - scroll;
    for (block, top) in blocks.into_iter().zip(tops) {
        let area = Area::new(all.x + edge, first + top, inside, block.height());
        draw_block(pen, panel, block, area);
    }
    pen.clip = former;
    // Away from the corners of the panel, which have the same color.
    let long = all.height - 6.0 * cell;
    let side = Area::new(all.right() - 3.0 * cell, all.y + 3.0 * cell, cell, long);
    scroll_mark(pen, side, shown, content, scroll);
    whole
}

/// Writes lines from the top of `area`, and returns where the next one goes.
fn write(pen: &mut Pen<'_>, lines: &[String], area: Area, ink: Ink) -> f64 {
    let mut y = area.y;
    for line in lines {
        pen.text(line, Area::new(area.x, y, area.width, ink.line), ink);
        y += ink.line;
    }
    y
}

fn draw_block(pen: &mut Pen<'_>, panel: &Panel, block: Block, area: Area) {
    let colors = pen.colors;
    match block {
        Block::Title(lines) => {
            let title = Ink {
                weight: TITLE,
                size: 11.0 * pen.cell(),
                line: TITLE_LINE,
                ..pen.ink(colors.ink)
            };
            write(pen, &lines, area, title);
            pen.part(Id::SiteName, area, Role::Status, lines.concat());
        }
        Block::Connection {
            icon,
            title,
            details,
        } => {
            let side = pen.icon_side();
            let place = Area::new(area.x, area.y - 2.0, side, side);
            pen.icon(icon, place, colors.ink);
            let left = area.x + side + SPACE;
            let place = Area::new(left, area.y, area.right() - left, LINE);
            let strong = Ink {
                weight: 650,
                ..pen.ink(colors.ink)
            };
            pen.text(&title, place, strong);
            let under = Area::new(left, area.y + LINE, place.width, 0.0);
            write(pen, &details, under, pen.ink(colors.ink_soft));
            let said = format!("{title}. {}", details.join(" "));
            pen.part(Id::SiteConnection, area, Role::Status, said);
        }
        Block::Choice {
            line,
            names,
            details,
        } => {
            let text = Area {
                width: area.width - SWITCH.0 - APART,
                ..area
            };
            let y = write(pen, &names, text, pen.ink(colors.ink));
            let under = Area::new(text.x, y, text.width, 0.0);
            write(pen, &details, under, pen.ink(colors.ink_soft));
            let left = area.right() - SWITCH.0;
            let place = Area::new(left, area.y, SWITCH.0, area.height);
            let place = place.middle(SWITCH.0, SWITCH.1);
            let id = Id::Choice(line.choice);
            // Its name presses it too.
            let part = switch(pen, id, place, area, line.is_on, line.is_enabled);
            part.name = format!("{}. {}", line.name, line.detail);
            follow(pen, id, panel.current, place);
        }
        Block::ShowHosts => show_hosts(pen, panel, area),
        Block::Hosts(hosts) => draw_hosts(pen, panel, &hosts, area),
        Block::Heading => {
            let ink = Ink {
                weight: 650,
                ..pen.ink(colors.ink)
            };
            let name = pen.texts.get("site.permissions");
            pen.text(
                &name,
                Area::new(area.x, area.y + 4.0, area.width, LINE),
                ink,
            );
        }
        Block::Permission {
            rank,
            name,
            is_allowed,
        } => permission(pen, panel, area, rank, &name, is_allowed),
    }
}

/// The line that shows the addresses, or hides them.
fn show_hosts(pen: &mut Pen<'_>, panel: &Panel, area: Area) {
    let colors = pen.colors;
    let name = pen.texts.get("blocker.details");
    let side = pen.icon_side();
    let size = pen.measure(&name, SIZE);
    let place = Area::new(area.x, area.y, side + 4.0 + size, area.height);
    let is_hovered = pen.view.hover == Some(Id::ShowHosts);
    let color = if is_hovered {
        colors.ink
    } else {
        colors.ink_soft
    };
    let icon = if panel.shows_hosts {
        &icons::CARET_UP
    } else {
        &icons::CARET_DOWN
    };
    pen.icon(icon, Area::new(area.x, area.y, side, area.height), color);
    let text = Area::new(area.x + side + 4.0, area.y, size, area.height);
    pen.text(&name, text, pen.ink(color));
    let line = Area::new(text.x, text.bottom() - 2.0, size, 1.0);
    pen.fill(line, colors.line_strong);
    pen.part(Id::ShowHosts, place, Role::Button, name);
    follow(pen, Id::ShowHosts, panel.current, place);
}

fn draw_hosts(pen: &mut Pen<'_>, panel: &Panel, hosts: &[Host], area: Area) {
    let colors = pen.colors;
    let cell = pen.cell();
    pen.framed(area, colors.line, colors.surface);
    pen.part(Id::Hosts, area, Role::None, String::new());
    let all = whole(hosts);
    let hidden = (all - area.height).max(0.0);
    let scroll = panel.hosts_scroll.clamp(0.0, hidden);
    pen.scrolls.hosts = scroll;
    let former = pen.clip;
    let inner = pen.units.rect(area.inside(cell));
    pen.clip = Clip::sharp(inner.common(former.area));
    let left = area.x + cell + AROUND.0;
    let right = area.right() - cell - AROUND.0;
    let mut y = area.y + AROUND.1 - scroll;
    for (rank, host) in hosts.iter().enumerate() {
        let place = Area::new(left, y, right - left, host.lines.len() as f64 * LINE + 4.0);
        let text = Area::new(left, y + 2.0, right - left, LINE);
        write(pen, &host.lines, text, pen.ink(colors.ink));
        let size = pen.measure(&host.count, SIZE);
        let count = Area::new(right - size, y + 2.0, size, LINE);
        pen.text(&host.count, count, pen.ink(colors.ink_soft));
        pen.part(Id::Host(rank), place, Role::Option, host.said.clone());
        y += place.height;
    }
    pen.clip = former;
    let long = area.height - 2.0 * cell;
    let side = Area::new(area.right() - 2.0 * cell, area.y + cell, cell, long);
    scroll_mark(pen, side, area.height, all, scroll);
    if panel.current == Some(Id::Hosts) {
        pen.focus(area);
    }
}

fn permission(pen: &mut Pen<'_>, panel: &Panel, area: Area, rank: usize, name: &str, is_on: bool) {
    let colors = pen.colors;
    let side = pen.icon_side();
    let icon = Area::new(area.x, area.y, side, area.height);
    pen.icon(site::permission_icon(name), icon, colors.ink);
    let name = pen.texts.get(&format!("permission.{name}"));
    let forget = pen.texts.get("site.forget");
    let size = pen.measure(&forget, SIZE) + 16.0 + 2.0 * pen.cell();
    let button = Area::new(area.right() - size, area.y, size, PERMISSION);
    let place = Area::new(button.x - SPACE - SWITCH.0, area.y, SWITCH.0, area.height)
        .middle(SWITCH.0, SWITCH.1);
    let left = icon.right() + SPACE;
    let text = Area::new(left, area.y, place.x - SPACE - left, area.height);
    pen.shortened(&name, text, pen.ink(colors.ink));
    let id = Id::Permission(rank);
    switch(pen, id, place, place, is_on, true)
        .name
        .clone_from(&name);
    follow(pen, id, panel.current, place);
    let id = Id::ForgetPermission(rank);
    key(pen, id, button, forget, 8.0);
    if let Some(part) = pen.scene.parts.last_mut() {
        part.name = format!("{} {name}", part.name);
    }
    follow(pen, id, panel.current, button);
}
