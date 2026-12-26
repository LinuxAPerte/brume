//! The page where the user chooses the styles: a picture of each one, that can be seen larger, a box to tick, and the
//! demonstration.

use windows::{
    Win32::{
        Graphics::Gdi::InvalidateRect, UI::Input::KeyboardAndMouse::EnableWindow,
        UI::WindowsAndMessaging::SetWindowTextW,
    },
    core::{HSTRING, Result},
};

use super::{
    Answer, Dialog,
    canvas::Canvas,
    colors::Palette,
    controls,
    look::Look,
    page::{Area, Part, RING},
    paint::{self, State},
    pictures::Pictures,
    window::Window,
};
use crate::styles::Style;

/// The texts of the page, in one language. Those that go by two are in the order of `Style::ALL`.
pub struct StyleWords {
    pub labels: [&'static str; 2],
    /// Says to a screen reader what a press on the picture does.
    pub pictures: [&'static str; 2],
    pub trials: [&'static str; 2],
    /// To see the pictures in the dark, then in the light.
    pub shades: [&'static str; 2],
    /// Without any style, with the first one, with the second one, then with both.
    pub hints: [&'static str; 4],
    pub face_to_face: &'static str,
    pub back: &'static str,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum StylePart {
    Picture(Style),
    Tick(Style),
    Try(Style),
    Shade,
    Hint,
}

/// What the page of the styles adds to a dialog.
#[derive(Clone)]
pub struct Cards {
    pub words: &'static StyleWords,
    pub can_try: bool,
    /// Shows nothing but the pictures, as large as the screen allows.
    pub is_large: bool,
    ticked: [bool; 2],
    is_dark: bool,
    /// What was pressed, when it is not one of the buttons of the dialog.
    pressed: Option<StylePart>,
}

impl Cards {
    pub fn new(words: &'static StyleWords, chosen: &[Style], can_try: bool) -> Self {
        Self {
            words,
            can_try,
            is_large: false,
            ticked: Style::ALL.map(|style| chosen.contains(&style)),
            is_dark: Palette::of_system().is_dark,
            pressed: None,
        }
    }

    pub fn chosen(&self) -> Vec<Style> {
        let is_ticked = |style: &Style| self.ticked[*style as usize];
        Style::ALL.into_iter().filter(is_ticked).collect()
    }

    /// The style that the user wants to try, which is not an answer to the question.
    pub fn trial(&self) -> Option<Style> {
        match self.pressed {
            Some(StylePart::Try(style)) => Some(style),
            _ => None,
        }
    }

    /// Whether the first button of the dialog can be pressed.
    pub fn can_accept(&self) -> bool {
        self.is_large || self.pressed.is_some() || self.ticked.contains(&true)
    }

    /// Leaves only the pictures. Gives the dialog that goes with them.
    pub fn enlarge(&mut self, dialog: &Dialog) -> Dialog {
        self.is_large = true;
        Dialog {
            title: self.words.face_to_face.into(),
            text: String::new(),
            check_box: None,
            buttons: vec![self.words.back.into()],
            ..dialog.clone()
        }
    }

    /// Whether something else comes after this page, whatever the answer is.
    pub fn is_followed(&self) -> bool {
        self.is_large || self.pressed.is_some()
    }

    pub fn take_pressed(&mut self) -> Option<StylePart> {
        self.pressed.take()
    }

    pub fn words_of(&self, part: StylePart) -> &'static str {
        match part {
            StylePart::Picture(style) => self.words.pictures[style as usize],
            StylePart::Tick(style) => self.words.labels[style as usize],
            StylePart::Try(style) => self.words.trials[style as usize],
            StylePart::Shade => self.words.shades[usize::from(self.is_dark)],
            StylePart::Hint => {
                let [first, second] = self.ticked.map(usize::from);
                self.words.hints[first + 2 * second]
            }
        }
    }

    /// Draws a control in a canvas of its size.
    pub fn draw(
        &self,
        canvas: &mut Canvas,
        look: &Look,
        pictures: &Pictures,
        (part, all): (StylePart, Area),
        state: State,
    ) {
        let area = paint::background(canvas, look, all, state);
        match part {
            StylePart::Picture(style) => {
                let (cell, palette) = (look.cell, &look.palette);
                let border = if state.is_under_mouse {
                    palette.lamp
                } else {
                    palette.line_strong
                };
                let inside = area.grown((RING - 1) * cell);
                canvas.fill(inside, border);
                let size = (area.width, area.height);
                if let Some(picture) = pictures.get(style, self.is_dark, size) {
                    copy(canvas, area, &picture);
                }
            }
            StylePart::Tick(_) => {
                paint::choice(canvas, look, self.words_of(part), area, state, true);
            }
            StylePart::Try(_) | StylePart::Shade => {
                paint::button(canvas, look, self.words_of(part), false, area, state);
            }
            // Windows draws the texts.
            StylePart::Hint => {}
        }
    }
}

/// `picture` has the size of the area, which is in the canvas.
fn copy(canvas: &mut Canvas, area: Area, picture: &[u32]) {
    let width = canvas.size().0 as usize;
    let lines = canvas.pixels().chunks_exact_mut(width);
    let sources = picture.chunks_exact(area.width as usize);
    for (line, source) in lines.skip(area.y as usize).zip(sources) {
        line[area.x as usize..][..source.len()].copy_from_slice(source);
    }
}

impl Window {
    /// Shows the page of the styles and waits for the answer, or for a style to try. `cards` keeps what the user did.
    pub fn ask_styles(&self, dialog: &Dialog, cards: &mut Cards) -> Result<Answer> {
        let mut dialog = dialog.clone();
        loop {
            let answer = self.ask_with(&dialog, Some(cards))?;
            if !matches!(cards.pressed, Some(StylePart::Picture(_))) {
                return Ok(answer);
            }
            if let Some(check_box) = &mut dialog.check_box {
                check_box.1 = answer.is_checked;
            }
            let picture = cards.pressed.take();
            let large = cards.enlarge(&dialog);
            self.ask_with(&large, Some(cards))?;
            cards.is_large = false;
            // The focus comes back where it was.
            cards.pressed = picture;
        }
    }

    pub fn click(&self, part: StylePart) {
        if let Some(cards) =
            (self.shown.borrow_mut().as_mut()).and_then(|shown| shown.cards.as_mut())
        {
            match part {
                StylePart::Tick(style) => cards.ticked[style as usize] ^= true,
                StylePart::Shade => cards.is_dark ^= true,
                // A large picture only goes back.
                StylePart::Picture(_) | StylePart::Try(_) if !cards.is_large => {
                    cards.pressed = Some(part);
                }
                _ => {}
            }
        }
        match part {
            StylePart::Picture(_) | StylePart::Try(_) => self.press(Some(0)),
            _ => self.refresh_cards(),
        }
    }

    /// Shows what the user has chosen on the page of the styles.
    pub fn refresh_cards(&self) {
        let Some((cards, controls)) = (self.shown.borrow().as_ref())
            .and_then(|shown| Some((shown.cards.clone()?, shown.controls.clone())))
        else {
            return;
        };
        for (part, control) in controls {
            // SAFETY: plain calls on live windows. The text is zero-terminated and copied.
            unsafe {
                match part {
                    Part::Style(StylePart::Tick(style)) => {
                        controls::tick(control, cards.ticked[style as usize]);
                    }
                    Part::Style(part @ (StylePart::Shade | StylePart::Hint)) => {
                        let _ = SetWindowTextW(control, &HSTRING::from(cards.words_of(part)));
                    }
                    Part::Button(0) => {
                        let _ = EnableWindow(control, cards.can_accept());
                    }
                    Part::Style(StylePart::Picture(_)) => {}
                    _ => continue,
                }
                let _ = InvalidateRect(Some(control), None, false);
            }
        }
    }
}
