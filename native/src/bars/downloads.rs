//! The list of the downloads, under its button.

use super::{
    BAR, Look,
    controls::{follow, scroll_mark},
    file::{self, Laid},
    icon_button,
    newtab::{key, wrapped},
};
use crate::{
    canvas::Clip,
    downloads::{self, Action, Row},
    fonts::TITLE,
    geometry::Area,
    list::List,
    pen::{Ink, LINE, Pen, SIZE},
    scene::{Id, Role},
    state::Download,
};

const WIDE: f64 = 432.0;
const PADDING: f64 = 16.0;
/// Between the title and the list.
const GAP: f64 = 12.0;
const HEADER: f64 = 28.0;
/// Between the list and the edges of the window, on its sides and under it.
const EDGE: f64 = 8.0;
const UNDER: f64 = 16.0;
/// How far the lines go out of the usual margins.
const OUT: f64 = 8.0;
const BETWEEN: f64 = 4.0;
/// Around what a line says.
const TOP: f64 = 6.0;
const LEFT: f64 = 8.0;
const RIGHT: f64 = 4.0;
const SPACE: f64 = 10.0;
const CONTROL: (f64, f64) = (36.0, 32.0);
const DETAIL: f64 = 12.0;
const DETAIL_LINE: f64 = 18.0;
/// Above what is known of the file, and under it when another file follows.
const ABOVE: f64 = 8.0;
const AFTER: f64 = 12.0;
/// Milliseconds of each step of the light that goes along the blocks when nobody knows how much is left.
const STEP: u64 = 100;

/// A file, with its texts cut in lines.
struct Line<'a> {
    item: &'a Download,
    row: Row,
    names: Vec<String>,
    details: Vec<String>,
    /// Without the blocks of its progress.
    height: f64,
    /// What is known of the file, and what to do with it.
    laid: Option<Laid>,
    is_last: bool,
    whole: f64,
}

impl Line<'_> {
    /// The top of the sheet, from the one of the line.
    fn sheet(&self) -> f64 {
        TOP + self.height + ABOVE
    }

    /// The top of the bar where the user keeps or deletes the file.
    fn bar(&self) -> f64 {
        self.sheet() + self.laid.as_ref().map_or(0.0, |laid| laid.height) + AFTER
    }
}

fn line<'a>(pen: &Pen<'_>, list: &List, item: &'a Download, wide: f64, is_last: bool) -> Line<'a> {
    let row = downloads::row(item, pen.texts);
    let room = wide - text_left(pen) - controls_width(&row) - SPACE - RIGHT;
    let fits = |size: f64| ((room / pen.letter(size)) as usize).max(1);
    let name = item.name.as_deref().unwrap_or_default();
    // Never cut: the end of the name tells what the file is.
    let names = wrapped(name, fits(SIZE));
    let details = wrapped(&row.detail, fits(DETAIL));
    let texts = names.len() as f64 * LINE + details.len() as f64 * DETAIL_LINE;
    let height = texts.max(CONTROL.1);
    let blocks = if row.progress.is_some() {
        TOP + 3.0 * pen.cell() + 4.0
    } else {
        0.0
    };
    let laid = file::lay(pen, item, list.open, wide - 2.0 * OUT);
    let mut line = Line {
        item,
        row,
        names,
        details,
        height,
        laid,
        is_last,
        whole: height + blocks + 2.0 * TOP,
    };
    if let Some(laid) = &line.laid {
        let bar = laid.bar();
        line.whole = match (bar > 0.0, is_last) {
            (false, true) => line.sheet() + laid.height,
            (false, false) => line.sheet() + laid.height + AFTER,
            (true, true) => line.bar() + bar,
            // The next file starts under a line.
            (true, false) => line.bar() + bar + AFTER + pen.cell(),
        };
    }
    line
}

fn text_left(pen: &Pen<'_>) -> f64 {
    LEFT + pen.icon_side() + SPACE
}

fn controls_width(row: &Row) -> f64 {
    row.controls.len() as f64 * CONTROL.0
}

/// Draws the list, and returns the place that it takes, with its shadow. `page` is under it.
pub fn draw(pen: &mut Pen<'_>, list: &List, page: Area) -> Area {
    let cell = pen.cell();
    let edge = PADDING + cell;
    let wide = WIDE.min(pen.width - 2.0 * EDGE);
    let inside = wide - 2.0 * edge;
    let state = pen.state;
    let count = state.downloads.len();
    let lines: Vec<Line<'_>> = (1..)
        .zip(&state.downloads)
        .map(|(rank, item)| line(pen, list, item, inside + 2.0 * OUT, rank == count))
        .collect();
    let rows = lines.iter().map(|line| line.whole + BETWEEN).sum::<f64>() - BETWEEN;
    let empty = pen.texts.get("download.empty");
    let empty = wrapped(&empty, (inside / pen.letter(SIZE)) as usize);
    let content = if lines.is_empty() {
        EDGE + 48.0 * cell + 8.0 + empty.len() as f64 * LINE + 4.0
    } else {
        rows
    };

    let sharp = |length: f64| (length / cell).floor() * cell;
    // Without its button, in the full screen, it is in the middle of the page.
    let middle = (page.x + (page.width + wide) / 2.0, 0.22 * pen.height);
    let (right, top) = pen.anchor.map_or(middle, |button| {
        (button.right(), button.y + (button.height + BAR) / 2.0)
    });
    let (left, top) = (sharp((right - wide).max(EDGE)), sharp(top));
    let around = 2.0 * edge + HEADER + GAP;
    let shown = content.min(pen.height - top - UNDER - around).max(LINE);
    let all = Area::new(left, top, wide, around + shown);
    let shadow = Area::new(all.x + 2.0 * cell, all.y + 2.0 * cell, wide, all.height);
    let colors = pen.colors;
    pen.rounded(shadow, colors.shade);
    pen.rounded_frame(all, colors.line_strong, colors.raised);
    pen.part(Id::ListFrame, all, Role::None, String::new());
    header(
        pen,
        list,
        Area::new(all.x + edge, all.y + edge, inside, HEADER),
    );

    let y = all.y + edge + HEADER + GAP;
    if lines.is_empty() {
        let plateau = pen.gallery.stroke("trait-plateau");
        let size = (52.0 * cell, 48.0 * cell);
        let place = Area::new(all.x, y + EDGE, wide, size.1).middle(size.0, size.1);
        pen.picture(
            &plateau.still,
            sharp(place.x),
            sharp(place.y),
            2 * pen.units.cell,
        );
        let mut y = y + EDGE + size.1 + 8.0;
        for line in &empty {
            let place = Area::new(all.x, y, wide, LINE).middle(pen.measure(line, SIZE), LINE);
            pen.text(line, place, pen.ink(colors.ink_soft));
            y += LINE;
        }
    } else {
        let area = Area::new(all.x + edge - OUT, y, inside + 2.0 * OUT, shown);
        let across = Area::new(all.x + cell, y, wide - 2.0 * cell, shown);
        rows_of(pen, list, &lines, [area, across], rows);
    }
    all.around(shadow)
}

fn header(pen: &mut Pen<'_>, list: &List, area: Area) {
    let title = Ink {
        weight: TITLE,
        size: 11.0 * pen.cell(),
        line: HEADER,
        ..pen.ink(pen.colors.ink)
    };
    let name = pen.texts.get("download.title");
    pen.text(&name, area, title);
    if !downloads::can_forget_all(&pen.state.downloads) {
        return;
    }
    let name = pen.texts.get("download.forget-all");
    let size = pen.measure(&name, SIZE) + 16.0 + 2.0 * pen.cell();
    let place = Area::new(area.right() - size, area.y, size, HEADER);
    key(pen, Id::ForgetDownloads, place, name, 8.0);
    follow(pen, Id::ForgetDownloads, list.current, place);
}

/// Where the keyboard is in a line, as its top and its bottom from the one of the line. Nothing when it is always in sight.
fn followed(line: &Line<'_>, current: Option<Id>) -> Option<(f64, f64)> {
    let Some(laid) = &line.laid else {
        return Some((0.0, line.whole));
    };
    match current {
        Some(Id::UseDownload(_, Action::Keep | Action::Delete)) => None,
        Some(Id::UseDownload(_, action)) if !line.row.controls.contains(&action) => {
            let place = laid.place_of(action)?;
            let top = line.sheet() + place.y;
            Some((top, top + place.height))
        }
        _ => Some((0.0, line.sheet())),
    }
}

/// The part of the lines that is in sight. `whole` is the height of all of them. `across` goes from one side of the panel to
/// the other.
fn rows_of(
    pen: &mut Pen<'_>,
    list: &List,
    lines: &[Line<'_>],
    [area, across]: [Area; 2],
    whole: f64,
) {
    let hidden = (whole - area.height).max(0.0);
    let mut scroll = list.scroll.clamp(0.0, hidden);
    let mut top = 0.0;
    for line in lines.iter().filter(|_| list.is_followed) {
        if file_of(list.current) == Some(line.item.id)
            && let Some((start, end)) = followed(line, list.current)
        {
            // The bar at the bottom hides what is behind.
            let bar = line.laid.as_ref().map_or(0.0, Laid::bar);
            scroll = (scroll.max(top + end + bar - area.height))
                .min(top + start)
                .clamp(0.0, hidden);
        }
        top += line.whole + BETWEEN;
    }
    pen.scrolls.list = scroll;
    let former = pen.clip;
    pen.clip = Clip::sharp(pen.units.rect(area));
    let mut y = area.y - scroll;
    for line in lines {
        let place = Area::new(area.x, y, area.width, line.whole);
        if line.laid.is_some() {
            draw_known(pen, list, line, place, [area, across]);
        } else {
            draw_line(pen, list, line, place);
        }
        y += line.whole + BETWEEN;
    }
    pen.clip = former;
    let cell = pen.cell();
    let side = Area::new(area.right() + 2.0 * cell, area.y, cell, area.height);
    scroll_mark(pen, side, area.height, whole, scroll);
}

/// A line with what is known of its file. The user keeps or deletes it in a bar that is always in sight.
fn draw_known(
    pen: &mut Pen<'_>,
    list: &List,
    line: &Line<'_>,
    place: Area,
    [area, across]: [Area; 2],
) {
    let Some(laid) = &line.laid else { return };
    let cell = pen.cell();
    let size = laid.bar();
    let left = place.x + OUT;
    let top = (place.y + line.sheet()).max((place.y + line.bar()).min(area.bottom() - size));
    let former = pen.clip;
    if size > 0.0 {
        // What the bar hides must not answer.
        let shown = Area {
            height: (top - area.y).clamp(0.0, area.height),
            ..area
        };
        pen.clip = Clip::sharp(pen.units.rect(shown));
    }
    draw_line(pen, list, line, place);
    laid.draw(pen, list.current, left, place.y + line.sheet());
    if size == 0.0 {
        return;
    }
    pen.clip = Clip::sharp(pen.units.rect(across));
    let end = if line.is_last { size } else { size + AFTER };
    let bar = Area::new(across.x, top, across.width, end);
    let colors = pen.colors;
    pen.fill(bar, colors.raised);
    pen.fill(
        Area {
            height: cell,
            ..bar
        },
        colors.line,
    );
    if !line.is_last {
        pen.fill(Area::new(bar.x, bar.bottom(), bar.width, cell), colors.line);
    }
    laid.draw_decision(pen, list.current, left, top);
    pen.clip = former;
}

const fn file_of(id: Option<Id>) -> Option<u32> {
    match id {
        Some(Id::DownloadRow(file) | Id::Download(file) | Id::UseDownload(file, _)) => Some(file),
        _ => None,
    }
}

fn draw_line(pen: &mut Pen<'_>, list: &List, line: &Line<'_>, area: Area) {
    let colors = pen.colors;
    let (file, row) = (line.item.id, &line.row);
    if line.laid.is_none() && file_of(pen.view.hover) == Some(file) {
        pen.touched(area, colors.hover);
    }
    pen.part(Id::DownloadRow(file), area, Role::None, String::new());
    let inner = Area::new(area.x, area.y + TOP, area.width, line.height);
    let color = if row.needs_care {
        colors.danger
    } else if row.is_unsure {
        colors.lamp_strong
    } else {
        colors.ink_soft
    };
    let icon = Area::new(inner.x + LEFT, inner.y, pen.icon_side(), inner.height);
    pen.icon(row.icon, icon, color);

    let left = area.x + text_left(pen);
    let right = area.right() - RIGHT - controls_width(row);
    let height = line.names.len() as f64 * LINE + line.details.len() as f64 * DETAIL_LINE;
    let text = Area::new(left, inner.y, right - SPACE - left, inner.height);
    let text = text.middle(text.width, height);
    let id = Id::Download(file);
    let mut y = text.y;
    for name in &line.names {
        let place = Area::new(left, y, text.width, LINE);
        pen.text(name, place, pen.ink(colors.ink));
        if row.main.is_some() && pen.view.hover == Some(id) {
            pen.fill(
                Area::new(left, y + LINE - 3.0, pen.measure(name, SIZE), 1.0),
                colors.ink,
            );
        }
        y += LINE;
    }
    let ink = Ink {
        size: DETAIL,
        line: DETAIL_LINE,
        ..pen.ink(colors.ink_soft)
    };
    for detail in &line.details {
        pen.text(detail, Area::new(left, y, text.width, DETAIL_LINE), ink);
        y += DETAIL_LINE;
    }
    let name = format!(
        "{}, {}",
        line.item.name.as_deref().unwrap_or_default(),
        row.detail
    );
    pen.part(id, text, Role::Option, name).is_enabled = row.main.is_some();
    follow(pen, id, list.current, text);

    let mut x = right;
    for &action in &row.controls {
        let id = Id::UseDownload(file, action);
        let place = Area::new(x, inner.y, CONTROL.0, inner.height).middle(CONTROL.0, CONTROL.1);
        icon_button(
            pen,
            id,
            place,
            action.icon(),
            action.name(pen.texts),
            Look {
                is_open: action == Action::Details && line.laid.is_some(),
                ..Look::default()
            },
        );
        follow(pen, id, list.current, place);
        x += CONTROL.0;
    }
    if let Some(done) = row.progress {
        let under = Area::new(
            left,
            inner.bottom() + TOP,
            area.right() - RIGHT - 8.0 - left,
            0.0,
        );
        let color = if line.item.state == "paused" {
            colors.ink_soft
        } else {
            colors.lamp
        };
        blocks(pen, under, done, color);
    }
}

/// Whole blocks only.
fn blocks(pen: &mut Pen<'_>, area: Area, done: Option<f64>, color: u32) {
    let cell = pen.cell();
    let count = (area.width / (4.0 * cell)) as u64;
    let lit = match done {
        Some(done) => 0..(done * count as f64).round() as u64,
        None => {
            // It goes to the end, and comes back.
            let size = (count * 2 / 5).max(1);
            let way = (count - size.min(count)).max(1);
            if pen.view.moves() {
                let now = pen.view.now;
                pen.wake_in((STEP - now % STEP) as u32);
                let start = way - way.abs_diff(now / STEP % (2 * way));
                start..start + size
            } else {
                // A light that stays there would look like what is done.
                0..0
            }
        }
    };
    for block in 0..count {
        let place = Area::new(
            area.x + block as f64 * 4.0 * cell,
            area.y,
            3.0 * cell,
            3.0 * cell,
        );
        let color = if lit.contains(&block) {
            color
        } else {
            pen.colors.line
        };
        pen.touched(place, color);
    }
}
