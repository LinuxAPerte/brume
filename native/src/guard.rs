//! The buttons that give something to a page: its window, what the user typed, the camera. A page chooses when they
//! appear, so it could slide one under a click that is already on its way. Such a button does nothing until it has been
//! at the same place, saying the same thing, for a moment, and until the mouse has moved over it. The moment starts when
//! it is drawn, and ends when the hand moves, not when Brume hears of it. `ui/giving.js` does the same for the web
//! interface.

use crate::{
    geometry::{Rect, Units},
    interface::Interface,
    scene::{Id, Part},
};

/// Milliseconds during which a button that appears or moves does nothing.
const PATIENCE: u64 = 500;
/// The same after a press that came too early, for a finger, and for the keyboard. A key that is held down starts to repeat within a
/// second: its first repetition comes too early, and so does each of the next ones.
const LONG_PATIENCE: u64 = 1500;
/// In the unit of the style: a hand that clicks quickly shakes a little.
const MOVE: f64 = 8.0;

/// What `Guard` needs to know of the bars, or of what is above the page.
#[derive(Debug, Clone, Copy)]
pub struct Layer<'a> {
    pub parts: &'a [Part],
    pub is_over: bool,
    /// Something changed, which will be drawn.
    pub is_waiting: bool,
}

/// How the user presses a button.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Hand {
    Mouse,
    /// The keyboard, a finger or a screen reader: there is no movement to wait for.
    Still,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Answer {
    Yes,
    TooSoon,
    /// The mouse was there before the button.
    DidNotMove,
}

#[derive(Debug)]
struct Known {
    id: Id,
    area: Rect,
    name: String,
    value: String,
    /// Above the page, which is drawn apart.
    is_over: bool,
    /// Nothing before it has been drawn.
    since: Option<u64>,
    patience: u64,
    /// The first place of the mouse over it.
    first: Option<(i32, i32)>,
    is_touched: bool,
}

impl Known {
    fn start_again(&mut self, now: u64) {
        self.since = self.since.map(|_| now);
        self.patience = LONG_PATIENCE;
        self.first = None;
        self.is_touched = false;
    }

    fn answers(&self, hand: Hand, at: u64) -> Answer {
        let patience = match hand {
            Hand::Mouse => self.patience,
            Hand::Still => LONG_PATIENCE,
        };
        let waited = self.since.and_then(|since| at.checked_sub(since));
        if waited.is_none_or(|waited| waited < patience) {
            Answer::TooSoon
        } else if self.is_touched || hand == Hand::Still {
            Answer::Yes
        } else {
            Answer::DidNotMove
        }
    }
}

#[derive(Debug, Default)]
pub struct Guard {
    known: Vec<Known>,
    was_in_front: bool,
}

impl Guard {
    /// Compares the buttons with those that were there. Any difference starts again from nothing.
    /// So does the return of the window to the front.
    pub fn follow(&mut self, layers: &[Layer<'_>], now: u64, is_in_front: bool) {
        let mut former = std::mem::take(&mut self.known);
        let was_in_front = std::mem::replace(&mut self.was_in_front, is_in_front);
        if is_in_front && !was_in_front {
            former.clear();
        }
        let mut former: Vec<_> = former.into_iter().map(Some).collect();
        let parts = layers.iter().flat_map(|layer| {
            // One that starts to answer has only just come.
            let parts = (layer.parts.iter()).filter(|part| part.id.gives() && part.is_enabled);
            parts.map(move |part| (layer, part))
        });
        for (layer, part) in parts {
            let is_same = |known: &Known| {
                known.id == part.id
                    && known.area == part.area
                    && known.name == part.name
                    && known.value == part.value
            };
            let same = former
                .iter_mut()
                .find(|known| known.as_ref().is_some_and(is_same));
            self.known
                .push(same.and_then(Option::take).unwrap_or_else(|| Known {
                    id: part.id,
                    area: part.area,
                    name: part.name.clone(),
                    value: part.value.clone(),
                    is_over: layer.is_over,
                    // Without any difference to draw, nobody would say when it is there.
                    since: (!layer.is_waiting).then_some(now),
                    patience: PATIENCE,
                    first: None,
                    is_touched: false,
                }));
        }
    }

    pub fn drawn(&mut self, is_over: bool, now: u64) {
        for known in self
            .known
            .iter_mut()
            .filter(|known| known.is_over == is_over)
        {
            known.since.get_or_insert(now);
        }
    }

    /// The systems also send a place when something appears under a mouse that did not move: only the second one says
    /// that somebody holds it.
    pub fn moved(&mut self, over: Option<Id>, place: (i32, i32), units: Units, at: u64) {
        let least = units.pixels(MOVE);
        for known in &mut self.known {
            if Some(known.id) == over && known.since.is_some_and(|since| at >= since) {
                let (x, y) = *known.first.get_or_insert(place);
                let (x, y) = (place.0 - x, place.1 - y);
                known.is_touched |= x * x + y * y >= least * least;
            }
        }
    }

    fn press(&mut self, id: Id, hand: Hand, at: u64, now: u64) -> Answer {
        if !id.gives() {
            return Answer::Yes;
        }
        let known = self.known.iter_mut().find(|known| known.id == id);
        // The click that brings the window back comes before the news of it.
        let Some(known) = known.filter(|_| self.was_in_front) else {
            return Answer::TooSoon;
        };
        let answer = known.answers(hand, at);
        if answer != Answer::Yes {
            // Nobody has read what it says yet.
            known.start_again(now);
        }
        answer
    }

    pub fn used(&mut self, id: Id, now: u64) {
        for known in self.known.iter_mut().filter(|known| known.id == id) {
            known.start_again(now);
        }
    }
}

impl Interface {
    /// Whether a button may act now. Everything that presses a button asks this first.
    pub(crate) fn may_press(&mut self, id: Id, hand: Hand) -> bool {
        let now = self.view.now;
        let answer = self.guard.press(id, hand, self.view.hand_time(), now);
        if let Some(asking) = self.view.asking.as_mut().filter(|_| id == Id::Accept) {
            asking.refusal = answer;
        }
        answer == Answer::Yes
    }
}
