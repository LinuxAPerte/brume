//! A place of the window that Brume draws itself. The system keeps what was drawn, asks for the parts that it
//! lost, and gives the mouse. Nothing runs while nothing changes.

use brume_native::{MenuKey, Part, Rect};

pub use super::system::surface::Surface;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Button {
    Left,
    Middle,
    Right,
}

/// What the mouse does, in pixels from the top left corner of the surface.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Pointer {
    Moved(i32, i32),
    Left,
    Pressed(Button, i32, i32),
    Released(Button, i32, i32),
    /// Another program took the mouse: the press is forgotten.
    Lost,
    /// Steps of the wheel, positive towards the user.
    Wheel(f64),
}

/// How the user made an event of the mouse.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Gesture {
    /// See the function of this name.
    pub lateness: u32,
    /// On a touch screen, which the systems show as a mouse that does not move.
    pub is_finger: bool,
}

pub trait Client {
    /// Fills `pixels`, which hold `area` line after line, as alpha, red, green and blue from the highest byte.
    fn draw(&self, area: Rect, pixels: &mut [u32]);
    fn pointer(&self, event: Pointer, gesture: Gesture);
    /// Returns false when nothing here uses the key. `lateness` is the one of a gesture.
    fn key(&self, key: MenuKey, lateness: u32) -> bool;
    /// The keyboard went to something else.
    fn lost_keyboard(&self);
    /// The time asked with `Surface::set_alarm` has passed.
    fn rang(&self);
    /// What a screen reader says and uses here, in pixels of the surface.
    #[cfg_attr(target_os = "linux", expect(dead_code, reason = "not told to GTK yet"))]
    fn parts(&self) -> Vec<Part>;
    /// A screen reader uses the part that has this number.
    #[cfg_attr(target_os = "linux", expect(dead_code, reason = "not told to GTK yet"))]
    fn used(&self, number: u64);
}

/// Milliseconds between a gesture and now, when Brume reads it. The clock of the system turns every 49 days.
pub fn lateness(now: u32, gesture: u32) -> u32 {
    /// More than this is not a late program: the gesture has no time, or it is the one of another clock.
    const POSSIBLE: u32 = 60_000;
    let late = now.wrapping_sub(gesture);
    if gesture == 0 || late > POSSIBLE {
        0
    } else {
        late
    }
}

#[cfg(test)]
mod tests {
    use super::lateness;

    #[test]
    fn a_gesture_can_be_late_but_not_early() {
        assert_eq!(lateness(1_700, 1_000), 700);
        assert_eq!(lateness(200, u32::MAX - 99), 300, "the clock turned");
        assert_eq!(lateness(1_000, 1_001), 0, "in the future");
        assert_eq!(lateness(1_000, 0), 0, "no time");
        assert_eq!(lateness(3_000_000, 1_000), 0, "another clock");
    }
}
