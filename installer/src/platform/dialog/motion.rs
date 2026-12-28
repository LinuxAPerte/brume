//! What moves in the window, from one frame to the next. When the user has turned the animations of the system off, everything
//! is at its place at once.

use std::time::Instant;

use super::{
    Dialog, Mood, View,
    page::{Page, Part},
    paint,
};

/// Milliseconds that the scene takes to go where it goes, and a control to change its colours.
const SCENE_TIME: f32 = 900.0;
const LIGHT_TIME: f32 = 180.0;
/// Milliseconds before the next part of the page appears, and that each one takes.
const DELAY: f32 = 55.0;
const FADE_TIME: f32 = 260.0;
/// The parts that appear one after the other: see `rank`.
const RANKS: f32 = 5.0;
/// Cells that each hill climbs at the start, and that it wanders, from the farthest one.
const CLIMB: [f32; 3] = [34.0, 46.0, 58.0];
const WANDER: [f32; 3] = [3.0, 7.0, 12.0];
/// Milliseconds of the way of the hills, there and back.
const WANDER_TIME: f32 = 14_000.0;
/// The hills stop as slowly as they started, during these last milliseconds.
const SLOWING: f32 = 2_500.0;
/// The part of the picture that is out of the hills before the work.
const PEEK: f32 = 0.6;
/// A computer that was busy does not make everything jump.
const LONGEST_FRAME: f32 = 50.0;

/// The way that is left becomes shorter and shorter. Tells whether the value has changed.
fn follow(value: &mut f32, wanted: f32, elapsed: f32, time: f32) -> bool {
    let before = *value;
    let way = wanted - before;
    *value = if way.abs() < 0.002 {
        wanted
    } else {
        before + way * (1.0 - (-5.0 * elapsed / time).exp())
    };
    *value != before
}

/// Under the mouse, then chosen: what is wanted and what is shown, from 0 to 1.
struct Light {
    part: Part,
    wanted: [f32; 2],
    shown: [f32; 2],
}

/// Where the scene goes.
pub struct Goal {
    /// Pixels from the top of the window.
    pub shore: f32,
    /// The part of the picture that is out of the hills, from 0 to 1.
    pub rise: f32,
    /// Milliseconds before the hills have to be still.
    pub rest: f32,
}

impl Goal {
    /// `filled` is the part of the work that is done, and `start` the moment when the window showed something else.
    pub fn new(dialog: &Dialog, page: &Page, filled: f32, start: Instant) -> Self {
        Self {
            shore: page.scene_height as f32,
            rise: match (dialog.view, dialog.mood) {
                (View::Rising(_), Mood::Happy) => 1.0,
                (View::Rising(_), _) => PEEK + (1.0 - PEEK) * filled,
                _ => 0.0,
            },
            rest: paint::rest(start),
        }
    }
}

pub struct Motion {
    is_on: bool,
    last: Instant,
    /// When the page appeared, and when its text changed.
    page: Instant,
    text: Instant,
    is_fading: bool,
    shore: f32,
    climb: f32,
    rise: f32,
    wander: f32,
    lights: Vec<Light>,
}

impl Motion {
    pub fn new(is_on: bool) -> Self {
        let now = Instant::now();
        Self {
            is_on,
            last: now,
            page: now,
            text: now,
            is_fading: is_on,
            shore: 0.0,
            climb: if is_on { 1.0 } else { 0.0 },
            rise: 0.0,
            wander: 0.0,
            lights: Vec::new(),
        }
    }

    /// Without a new page, only its text has changed.
    pub fn change(&mut self, is_new_page: bool, shore: i32) {
        self.text = Instant::now();
        self.is_fading = self.is_on;
        if is_new_page {
            self.page = self.text;
            self.lights.clear();
        }
        // The first page has no other one to come from.
        if self.shore == 0.0 {
            self.shore = shore as f32;
            self.last = self.text;
        }
    }

    /// Goes to the next frame. Tells whether the scene has changed.
    pub fn advance(&mut self, goal: &Goal) -> bool {
        let now = Instant::now();
        let elapsed = (now - self.last).as_secs_f32() * 1000.0;
        self.is_fading = self.is_on && self.age(self.text) < DELAY * RANKS + FADE_TIME;
        self.last = now;
        if !self.is_on {
            let was = (self.shore, self.rise);
            (self.shore, self.rise) = (goal.shore, goal.rise);
            return was != (self.shore, self.rise);
        }
        let elapsed = elapsed.min(LONGEST_FRAME);
        let speed = (goal.rest / SLOWING).clamp(0.0, 1.0);
        self.wander = (self.wander + speed * elapsed / WANDER_TIME).fract();
        let moves = [
            follow(&mut self.shore, goal.shore, elapsed, SCENE_TIME),
            follow(&mut self.climb, 0.0, elapsed, SCENE_TIME),
            follow(&mut self.rise, goal.rise, elapsed, SCENE_TIME),
            speed > 0.0,
        ];
        for light in &mut self.lights {
            for (shown, wanted) in light.shown.iter_mut().zip(light.wanted) {
                follow(shown, wanted, elapsed, LIGHT_TIME);
            }
        }
        moves.contains(&true)
    }

    pub fn shore(&self) -> i32 {
        self.shore as i32
    }

    pub fn rise(&self) -> f32 {
        self.rise
    }

    /// Pixels between each hill and its usual place.
    pub fn hills(&self, cell: i32) -> [(i32, i32); 3] {
        let side = (self.wander * std::f32::consts::TAU).sin();
        [0, 1, 2].map(|hill| {
            let pixels = |cells: f32| (cells * cell as f32).round() as i32;
            (
                pixels(WANDER[hill] * side),
                pixels(CLIMB[hill] * self.climb),
            )
        })
    }

    /// Gives what a control has to show, out of 255, while it goes to what is wanted. A new control is there at once.
    pub fn light(&mut self, part: Part, wanted: [bool; 2]) -> [u32; 2] {
        let wanted = wanted.map(|is_on| f32::from(u8::from(is_on)));
        let known = self.lights.iter_mut().find(|light| light.part == part);
        let shown = match known {
            Some(light) if self.is_on => {
                light.wanted = wanted;
                light.shown
            }
            Some(_) => wanted,
            None => {
                self.lights.push(Light {
                    part,
                    wanted,
                    shown: wanted,
                });
                wanted
            }
        };
        shown.map(|part| (part * 255.0) as u32)
    }

    /// How much a part of the page has appeared, out of 255.
    pub fn presence(&self, part: Part) -> u32 {
        if !self.is_on {
            return 255;
        }
        let since = if part == Part::Text {
            self.text
        } else {
            self.page
        };
        let rest = self.age(since) - DELAY * rank(part);
        ((rest / FADE_TIME).clamp(0.0, 1.0) * 255.0) as u32
    }

    /// Whether this part has to be drawn again.
    pub fn is_changing(&self, part: Part) -> bool {
        let mut lights = self.lights.iter();
        self.is_fading || lights.any(|light| light.part == part && light.shown != light.wanted)
    }

    /// Milliseconds from this moment to the last frame.
    fn age(&self, moment: Instant) -> f32 {
        self.last.saturating_duration_since(moment).as_secs_f32() * 1000.0
    }
}

/// The parts of a page appear from the top to the bottom.
fn rank(part: Part) -> f32 {
    match part {
        Part::Title => 0.0,
        Part::Text => 1.0,
        Part::Fact(_) => 2.0,
        Part::Choice(index) => 2.0 + index as f32,
        Part::CheckBox | Part::Button(_) => RANKS - 1.0,
    }
}

#[cfg(test)]
mod tests {
    use std::{thread, time::Duration};

    use super::*;

    const GOAL: Goal = Goal {
        shore: 300.0,
        rise: 1.0,
        rest: 0.0,
    };

    #[test]
    fn everything_arrives_then_nothing_moves() {
        let mut motion = Motion::new(true);
        motion.change(true, 100);
        assert_eq!(motion.presence(Part::Title), 0);
        assert!(motion.hills(2)[2].1 > 0);
        motion.light(Part::Button(0), [false; 2]);
        motion.light(Part::Button(0), [true, false]);
        let mut frames = 0;
        while motion.advance(&GOAL) || motion.is_changing(Part::Button(0)) {
            assert!((100..=300).contains(&motion.shore()));
            thread::sleep(Duration::from_millis(5));
            frames += 1;
            assert!(frames < 2_000);
        }
        assert!(frames > 20);
        assert_eq!((motion.shore(), motion.rise()), (300, 1.0));
        assert_eq!(motion.hills(2), [(0, 0); 3]);
        assert_eq!(motion.light(Part::Button(0), [true, false]), [255, 0]);
        assert_eq!(motion.presence(Part::Button(0)), 255);
    }

    #[test]
    fn without_animations_everything_is_there_at_once() {
        let mut motion = Motion::new(false);
        motion.change(true, 100);
        assert!(motion.advance(&GOAL) && !motion.advance(&GOAL));
        assert_eq!((motion.shore(), motion.rise()), (300, 1.0));
        assert_eq!(motion.hills(2), [(0, 0); 3]);
        motion.light(Part::CheckBox, [false; 2]);
        assert_eq!(motion.light(Part::CheckBox, [false, true]), [0, 255]);
        assert_eq!(motion.presence(Part::Button(0)), 255);
        assert!(!motion.is_changing(Part::CheckBox));
    }
}
