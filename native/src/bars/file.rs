//! What is known of a file that can harm the computer, and what to do with it, under its line in the list of the
//! downloads. `file` says what is shown.

use super::{
    Look,
    controls::{CONTROL, button, follow, switch},
    icon_button,
    newtab::wrapped,
};
use crate::{
    downloads::Action,
    file::{self, Button, Fact, Lower, Network, Open, Sheet, Verdict},
    geometry::Area,
    pen::{Ink, Pen, SIZE},
    scene::{Id, Role},
    state::Download,
};

/// Between two parts, and between a box and what it holds.
const GAP: f64 = 12.0;
/// Between two facts.
const NEAR: f64 = 6.0;
/// Between two buttons.
const SPACE: f64 = 8.0;
/// Width of the names of the facts.
const NAMES: f64 = 80.0;
const SMALL: f64 = 12.0;
const SMALL_LINE: f64 = 18.0;
/// Letters of a fingerprint on each line.
const HASH: usize = 32;
/// The fingerprint has two lines: the buttons below do not move when it arrives.
const HASH_HEIGHT: f64 = 36.0;
const COPY: (f64, f64) = (36.0, 32.0);
const SWITCH: (f64, f64) = (44.0, 24.0);
/// Between a text and its switch.
const APART: f64 = 24.0;
const LEAST_BUTTON: f64 = 96.0;
/// Of the stroke, in cells.
const STROKE: (f64, f64) = (36.0, 28.0);

enum What {
    Lines(Vec<String>, Ink),
    Frame {
        is_bad: bool,
    },
    Stroke(&'static str),
    /// Read by a screen reader. The number is the place of the text in the sheet.
    Said(u8, String),
    Press(Button),
    Copy,
    Switch(Network),
}

struct Piece {
    area: Area,
    what: What,
}

/// Everything at its place, from the corner of the sheet.
pub struct Laid {
    file: u32,
    pieces: Vec<Piece>,
    pub height: f64,
    /// Keep or delete, from the corner of their bar, which is always in sight.
    decision: Vec<Piece>,
    /// The question that must be in sight with its buttons.
    question: Option<Area>,
}

struct Writer<'a, 'b> {
    pen: &'a Pen<'b>,
    pieces: Vec<Piece>,
    y: f64,
}

impl Writer<'_, '_> {
    fn add(&mut self, area: Area, what: What) {
        self.pieces.push(Piece { area, what });
    }

    /// Adds something behind the pieces that came since `start`: the last ones answer the mouse.
    fn under(&mut self, start: usize, area: Area, what: What) {
        self.pieces.insert(start, Piece { area, what });
    }

    fn small(&self, color: u32) -> Ink {
        Ink {
            size: SMALL,
            line: SMALL_LINE,
            ..self.pen.ink(color)
        }
    }

    /// Adds a text, and returns its height.
    fn text(&mut self, text: &str, x: f64, y: f64, wide: f64, ink: Ink) -> f64 {
        let lines = wrapped(text, letters(self.pen, wide, ink.size));
        let height = lines.len() as f64 * ink.line;
        self.add(Area::new(x, y, wide, height), What::Lines(lines, ink));
        height
    }

    fn facts(&mut self, facts: Vec<Fact>, wide: f64) {
        let colors = self.pen.colors;
        for (rank, fact) in (0..).zip(facts) {
            let (y, room) = (self.y, wide - NAMES);
            let start = self.pieces.len();
            let soft = self.small(colors.ink_soft);
            self.text(&fact.name, 0.0, y, NAMES, soft);
            let ink = self.small(if fact.is_bad {
                colors.danger
            } else {
                colors.ink
            });
            let mut height = if fact.can_copy {
                let room = (room - SPACE - COPY.0).min(HASH as f64 * self.pen.letter(SMALL));
                let height = self.text(&fact.text, NAMES, y, room, ink).max(COPY.1);
                let left = NAMES + room + SPACE;
                let middle = Area::new(left, y, COPY.0, height).middle(COPY.0, COPY.1);
                self.add(middle, What::Copy);
                height
            } else {
                self.text(&fact.text, NAMES, y, room, ink)
            };
            if rank == 3 {
                height = height.max(HASH_HEIGHT);
            }
            let said = format!("{}: {}", fact.name, fact.text);
            let area = Area::new(0.0, y, wide, height);
            self.under(start, area, What::Said(rank, said));
            self.y += height + NEAR;
        }
        self.y += GAP - NEAR;
    }

    fn verdict(&mut self, verdict: Verdict, wide: f64) {
        let colors = self.pen.colors;
        let cell = self.pen.cell();
        let edge = GAP + cell;
        let start = self.pieces.len();
        let top = self.y;
        let left = edge + STROKE.0 * cell + GAP;
        let room = wide - edge - left;
        let mut y = top + edge;
        let size = (STROKE.0 * cell, STROKE.1 * cell);
        self.add(
            Area::new(edge, y, size.0, size.1),
            What::Stroke(verdict.mood),
        );
        let title = Ink {
            weight: 650,
            ..self.small(if verdict.is_bad {
                colors.danger
            } else {
                colors.ink
            })
        };
        y += self.text(&verdict.title, left, y, room, title);
        let soft = self.small(colors.ink_soft);
        for text in &verdict.others {
            y += 4.0;
            y += self.text(text, left, y, room, soft);
        }
        if !verdict.links.is_empty() {
            y += 10.0;
            let mut x = left;
            for link in verdict.links {
                let size = (self.pen.measure(&link.name, SIZE) + 28.0 + 2.0 * cell).min(room);
                if x > left && x + size > left + room {
                    x = left;
                    y += CONTROL + SPACE;
                }
                self.add(Area::new(x, y, size, CONTROL), What::Press(link));
                x += size + SPACE;
            }
            y += CONTROL;
        }
        let bottom = y.max(top + edge + size.1) + edge;
        let all = Area::new(0.0, top, wide, bottom - top);
        let mut said = vec![verdict.title];
        said.extend(verdict.others);
        self.under(start, all, What::Said(4, said.join(". ")));
        let is_bad = verdict.is_bad;
        self.under(start, all, What::Frame { is_bad });
        self.y = bottom + GAP;
    }

    /// Two buttons that share the width, or one above the other when they are too long.
    fn pair(&mut self, buttons: Vec<Button>, wide: f64, are_equal: bool) {
        let cell = self.pen.cell();
        let need = |button: &Button| self.pen.measure(&button.name, SIZE) + 28.0 + 2.0 * cell;
        let half = (wide - SPACE) / 2.0;
        let needs: Vec<f64> = buttons.iter().map(need).collect();
        let last = needs.last().copied().unwrap_or_default();
        let second = if are_equal { half } else { half.max(last) };
        let first = wide - SPACE - second;
        let fits = needs.first().is_none_or(|&need| need <= first) && last <= second;
        let mut x = 0.0;
        for (rank, button) in buttons.into_iter().enumerate() {
            if !fits {
                if rank > 0 {
                    self.y += CONTROL + SPACE;
                }
                self.add(Area::new(0.0, self.y, wide, CONTROL), What::Press(button));
                continue;
            }
            let size = if rank == 0 { first } else { second };
            self.add(Area::new(x, self.y, size, CONTROL), What::Press(button));
            x += size + SPACE;
        }
        self.y += CONTROL;
    }

    fn network(&mut self, network: Network, left: f64, room: f64) {
        let top = self.y + GAP;
        let words = room - SWITCH.0 - APART;
        let ink = self.pen.ink(self.pen.colors.ink);
        let mut y = top + self.text(&network.name, left, top, words, ink);
        let soft = self.pen.ink(self.pen.colors.ink_soft);
        y += self.text(&network.detail, left, y, words, soft);
        let place = Area::new(left + room - SWITCH.0, top, SWITCH.0, y - top);
        self.add(place.middle(SWITCH.0, SWITCH.1), What::Switch(network));
        self.y = y + GAP;
    }

    /// Returns the place of the whole question.
    fn question(
        &mut self,
        title: &str,
        text: &str,
        network: Option<Network>,
        buttons: Vec<Button>,
        wide: f64,
    ) -> Area {
        let cell = self.pen.cell();
        let edge = GAP + cell;
        let room = wide - 2.0 * edge;
        let (start, top) = (self.pieces.len(), self.y);
        let ink = self.pen.ink(self.pen.colors.ink);
        self.y += edge;
        if !title.is_empty() {
            let title_ink = Ink { weight: 650, ..ink };
            self.y += self.text(title, edge, self.y, room, title_ink) + GAP;
        }
        self.y += self.text(text, edge, self.y, room, ink);
        let words = Area::new(edge, top + edge, room, self.y - top - edge);
        self.add(
            words,
            What::Said(5, format!("{title} {text}").trim_start().to_owned()),
        );
        self.y += GAP;
        if let Some(network) = network {
            self.network(network, edge, room);
            self.y += GAP;
        }
        let mut right = wide - edge;
        for button in buttons.into_iter().rev() {
            let size = (self.pen.measure(&button.name, SIZE) + 28.0 + 2.0 * cell).max(LEAST_BUTTON);
            right -= size;
            self.add(Area::new(right, self.y, size, CONTROL), What::Press(button));
            right -= SPACE;
        }
        self.y += CONTROL + edge;
        let all = Area::new(0.0, top, wide, self.y - top);
        self.under(start, all, What::Frame { is_bad: false });
        all
    }
}

fn letters(pen: &Pen<'_>, room: f64, size: f64) -> usize {
    // A part of a pixel is not a reason to cut.
    ((room / pen.letter(size) + 0.01) as usize).max(1)
}

/// Nothing when only the line of the file is shown.
pub fn lay(pen: &Pen<'_>, item: &Download, open: Open, wide: f64) -> Option<Laid> {
    if !file::is_shown(item, open) {
        return None;
    }
    let Sheet {
        facts,
        verdict,
        lower,
        decision,
    } = file::sheet(item, open, pen.state, pen.texts);
    let mut writer = Writer {
        pen,
        pieces: Vec::new(),
        y: 0.0,
    };
    writer.facts(facts, wide);
    if let Some(verdict) = verdict {
        writer.verdict(verdict, wide);
    }
    let question = match lower {
        Lower::Choices(buttons) => {
            writer.pair(buttons, wide, false);
            None
        }
        Lower::Question {
            title,
            text,
            network,
            buttons,
        } => Some(writer.question(&title, &text, network, buttons, wide)),
    };
    let height = writer.y;
    let pieces = std::mem::take(&mut writer.pieces);
    writer.y = pen.cell() + GAP;
    if !decision.is_empty() {
        writer.pair(decision, wide, true);
    }
    Some(Laid {
        file: item.id,
        pieces,
        height,
        decision: writer.pieces,
        question,
    })
}

impl Laid {
    /// Of the bar where the user keeps or deletes the file, up to the end of its buttons. It has a line above it.
    pub fn bar(&self) -> f64 {
        self.decision
            .iter()
            .map(|piece| piece.area.bottom())
            .fold(0.0, f64::max)
    }

    /// What must be in sight to use this part with the keyboard, unless it always is.
    pub fn place_of(&self, action: Action) -> Option<Area> {
        let piece = self.pieces.iter().find(|piece| match &piece.what {
            What::Press(button) => button.action == action,
            What::Copy => action == Action::CopyHash,
            What::Switch(_) => action == Action::Network,
            _ => false,
        })?;
        let question = self
            .question
            .filter(|all| all.y <= piece.area.y && piece.area.bottom() <= all.bottom());
        Some(question.unwrap_or(piece.area))
    }

    /// `x` and `y` are the corner of the sheet.
    pub fn draw(&self, pen: &mut Pen<'_>, current: Option<Id>, x: f64, y: f64) {
        self.pieces_at(pen, &self.pieces, current, x, y);
    }

    pub fn draw_decision(&self, pen: &mut Pen<'_>, current: Option<Id>, x: f64, y: f64) {
        self.pieces_at(pen, &self.decision, current, x, y);
    }

    fn pieces_at(&self, pen: &mut Pen<'_>, pieces: &[Piece], current: Option<Id>, x: f64, y: f64) {
        for piece in pieces {
            let area = Area::new(
                piece.area.x + x,
                piece.area.y + y,
                piece.area.width,
                piece.area.height,
            );
            self.piece(pen, &piece.what, current, area);
        }
    }

    fn piece(&self, pen: &mut Pen<'_>, what: &What, current: Option<Id>, area: Area) {
        let colors = pen.colors;
        let id = |action: Action| Id::UseDownload(self.file, action);
        match what {
            What::Lines(lines, ink) => {
                for (rank, line) in lines.iter().enumerate() {
                    let y = area.y + rank as f64 * ink.line;
                    pen.text(line, Area::new(area.x, y, area.width, ink.line), *ink);
                }
            }
            What::Frame { is_bad } => {
                let border = if *is_bad { colors.danger } else { colors.line };
                pen.framed(area, border, colors.surface);
            }
            What::Stroke(mood) => stroke(pen, mood, area),
            What::Said(rank, said) => {
                let id = Id::FileText(self.file, *rank);
                pen.part(id, area, Role::Status, said.clone());
            }
            What::Press(press) => {
                let id = id(press.action);
                let is_current = current == Some(id);
                let strength = pen.strength;
                if !press.is_enabled {
                    pen.strength *= 0.45;
                }
                let name = press.name.clone();
                let part = button(pen, id, area, name, press.is_primary, is_current);
                part.is_enabled = press.is_enabled;
                part.name.clone_from(&press.said);
                pen.strength = strength;
            }
            What::Copy => {
                let name = Action::CopyHash.name(pen.texts);
                let icon = Action::CopyHash.icon();
                let id = id(Action::CopyHash);
                icon_button(pen, id, area, icon, name, Look::default());
                follow(pen, id, current, area);
            }
            What::Switch(network) => {
                let id = id(Action::Network);
                let (is_on, is_enabled) = (network.is_on, network.is_enabled);
                let name = format!("{}. {}", network.name, network.detail);
                switch(pen, id, area, area, is_on, is_enabled).name = name;
                follow(pen, id, current, area);
            }
        }
    }
}

fn stroke(pen: &mut Pen<'_>, mood: &str, area: Area) {
    let drawing = pen.gallery.stroke(&format!("trait-{mood}"));
    // An answer stays there for long: only the wait for it moves.
    let picture = if pen.view.moves() && matches!(mood, "searching" | "loading") {
        let (picture, next) = drawing.at(pen.view.now);
        pen.wake_in(next);
        picture
    } else {
        &drawing.still
    };
    pen.picture(picture, area.x, area.y, pen.units.cell);
}
