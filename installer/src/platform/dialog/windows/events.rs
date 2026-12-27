//! What the window does when something happens in it.

use std::time::Duration;

use windows::Win32::{
    Foundation::{HWND, LPARAM, LRESULT, RECT, WPARAM},
    Graphics::Gdi::{BeginPaint, EndPaint, InvalidateRect, PAINTSTRUCT},
    UI::{
        Controls::{CDRF_SKIPDEFAULT, DRAWITEMSTRUCT, NM_CUSTOMDRAW, NMCUSTOMDRAW},
        Input::KeyboardAndMouse::{GetFocus, VIRTUAL_KEY, VK_ESCAPE, VK_RETURN},
        WindowsAndMessaging::{
            BN_CLICKED, BN_SETFOCUS, DefWindowProcW, DispatchMessageW, IsDialogMessageW, KillTimer,
            MSG, MWMO_INPUTAVAILABLE, MsgWaitForMultipleObjectsEx, PM_REMOVE, PeekMessageW,
            QS_ALLINPUT, TranslateMessage, WM_CLOSE, WM_COMMAND, WM_DPICHANGED, WM_DRAWITEM,
            WM_ERASEBKGND, WM_KEYDOWN, WM_NOTIFY, WM_PAINT, WM_SETFOCUS, WM_TIMER,
        },
    },
};

use super::{
    View,
    canvas::{Canvas, WRAPPED},
    cards, controls,
    page::{Area, Part},
    paint::{self, Scene},
    window::{Shown, Window, current},
};
use crate::styles::Style;

impl Window {
    pub fn handle_message(&self, message: &MSG) {
        // A key that stays down does not answer to the next question.
        let is_repeated = message.lParam.0 & 1 << 30 != 0;
        if message.message == WM_KEYDOWN {
            match VIRTUAL_KEY(message.wParam.0 as u16) {
                VK_ESCAPE | VK_RETURN if is_repeated => return,
                VK_ESCAPE => return self.press(None),
                VK_RETURN => {
                    // SAFETY: plain query.
                    return match self.part_of(unsafe { GetFocus() }) {
                        Some(Part::Button(index)) => self.press(Some(index)),
                        Some(_) => self.press(Some(0)),
                        None => {}
                    };
                }
                _ => {}
            }
        }
        // SAFETY: the message comes from the queue of this thread.
        unsafe {
            if !IsDialogMessageW(self.handle, message).as_bool() {
                let _ = TranslateMessage(message);
                DispatchMessageW(message);
            }
        }
    }

    fn paint(&self) {
        let mut paint = PAINTSTRUCT::default();
        // SAFETY: the description outlives both calls, which go together.
        let dc = unsafe { BeginPaint(self.handle, &mut paint) };
        if let Some(shown) = self.shown.borrow().as_ref() {
            let (page, look) = (&shown.page, self.look.borrow());
            // What is under the part to draw is not drawn.
            if let Ok(mut canvas) = Canvas::new(dc, page.width, paint.rcPaint.bottom) {
                let motion = self.motion.borrow();
                let moment = paint::moment(self.start.get(), self.has_animations);
                let scene = Scene {
                    frame: shown.dialog.mood.frame(moment),
                    shore: motion.shore(),
                    hills: motion.hills(look.cell),
                    card: motion.presence(Part::Fact(0)),
                };
                let filled = shown
                    .progress
                    .map(|progress| progress.filled(self.has_animations));
                let draw_behind = |canvas: &mut Canvas| {
                    if let View::Rising(style) = shown.dialog.view
                        && let Some(picture) =
                            (self.pictures).get(style, look.palette.is_dark, page.picture)
                    {
                        cards::draw_rising(canvas, &look, page, &picture, &motion);
                    }
                };
                let dialog = &shown.dialog;
                paint::window(
                    &mut canvas,
                    &look,
                    dialog,
                    page,
                    &scene,
                    filled,
                    draw_behind,
                );
                canvas.show(dc, &paint.rcPaint);
            }
        }
        // SAFETY: see above.
        let _ = unsafe { EndPaint(self.handle, &paint) };
    }

    /// Goes to the next frame, and asks for what has changed to be drawn again. The window goes to rest once nothing moves.
    pub fn animate(&self) {
        let shown = self.shown.borrow();
        let Some(shown) = shown.as_ref() else {
            return;
        };
        let (page, moment) = (
            &shown.page,
            paint::moment(self.start.get(), self.has_animations),
        );
        let mut motion = self.motion.borrow_mut();
        let before = motion.shore();
        let has_moved = motion.advance(&self.goal(shown));
        let frame = Some(shown.dialog.mood.frame(moment));
        let mut changed = Vec::new();
        if self.frame.replace(frame) != frame || has_moved {
            let lowest = before.max(motion.shore()).max(page.scene_height);
            changed.push((0, lowest + self.look.borrow().cell));
        }
        changed.extend(page.bar.map(|bar| (bar.y, bar.y + bar.height)));
        if motion.is_changing(Part::Fact(0)) {
            changed.extend(page.card.map(|card| (card.y, card.y + card.height)));
        }
        for (top, bottom) in changed {
            let place = RECT {
                left: 0,
                top,
                right: page.width,
                bottom,
            };
            // SAFETY: the rectangle outlives the call, which only takes note of it.
            let _ = unsafe { InvalidateRect(Some(self.handle), Some(&place), false) };
        }
        let mut is_still = !has_moved && shown.progress.is_none() && moment.is_none();
        for &(part, control) in &shown.controls {
            if motion.is_changing(part) {
                is_still = false;
                // SAFETY: see above.
                let _ = unsafe { InvalidateRect(Some(control), None, false) };
            }
        }
        if is_still && self.is_awake.replace(false) {
            // SAFETY: plain call on a live window.
            let _ = unsafe { KillTimer(Some(self.handle), 1) };
        }
    }

    fn draw_text(&self, canvas: &mut Canvas, part: Part, all: Area) {
        let (shown, look) = (self.shown.borrow(), self.look.borrow());
        let palette = &look.palette;
        let words =
            (shown.as_ref()).and_then(|shown| paint::text(&look, &shown.dialog, &shown.page, part));
        if let Some((font, ink, words)) = words {
            let ground = match part {
                Part::Fact(_) => palette.raised,
                _ => palette.surface,
            };
            canvas.fill(all, ground);
            canvas.text(look.font(font), ink, all, words, WRAPPED);
            canvas.fade(palette.surface, self.motion.borrow().presence(part));
        }
    }

    fn draw_control(&self, canvas: &mut Canvas, part: Part, control: HWND, all: Area) {
        let (shown, look) = (self.shown.borrow(), self.look.borrow());
        let Some(Shown { dialog, page, .. }) = shown.as_ref() else {
            return;
        };
        let (mut state, wanted) = controls::state(control);
        let mut motion = self.motion.borrow_mut();
        [state.light, state.checked] = motion.light(part, wanted);
        match (part, dialog.view) {
            (Part::Choice(index), View::Choices) => {
                let is_dark = look.palette.is_dark;
                let picture = self.pictures.get(Style::ALL[index], is_dark, page.picture);
                let picture = (page.picture, picture.as_deref());
                cards::draw(canvas, &look, &dialog.choices[index], picture, all, state);
            }
            _ => paint::control(canvas, &look, dialog, part, all, state),
        }
        canvas.fade(look.palette.surface, motion.presence(part));
        if motion.is_changing(part) {
            self.wake();
        }
    }

    /// Nothing when Windows has to do what it usually does.
    fn on_message(&self, message: u32, first: WPARAM, second: LPARAM) -> Option<LRESULT> {
        match message {
            WM_PAINT => self.paint(),
            WM_ERASEBKGND => return Some(LRESULT(1)),
            WM_TIMER => self.animate(),
            WM_CLOSE => self.press(None),
            WM_DPICHANGED => {
                // SAFETY: Windows gives the place that suits the new scale, which lives during the call.
                let place = unsafe { *(second.0 as *const RECT) };
                self.show_again((place.left, place.top));
            }
            WM_SETFOCUS => self.give_focus(),
            WM_DRAWITEM => {
                // SAFETY: the description lives during the call.
                let event = unsafe { &*(second.0 as *const DRAWITEMSTRUCT) };
                let part = self.part_of(event.hwndItem)?;
                controls::draw(event.hDC, &event.rcItem, |canvas, all| {
                    self.draw_text(canvas, part, all);
                });
            }
            WM_COMMAND => {
                let part = self.part_of(HWND(second.0 as _))?;
                match ((first.0 >> 16) as u32, part) {
                    (BN_SETFOCUS, _) => self.focused.set(part),
                    (BN_CLICKED, Part::Button(index)) => self.press(Some(index)),
                    _ => return None,
                }
            }
            WM_NOTIFY => {
                // SAFETY: every notification starts with this header, and lives during the call. The one
                // of a drawing has the longer type.
                let event = unsafe {
                    let event = second.0 as *const NMCUSTOMDRAW;
                    if (*event).hdr.code != NM_CUSTOMDRAW {
                        return None;
                    }
                    &*event
                };
                let control = event.hdr.hwndFrom;
                let part = self.part_of(control)?;
                controls::draw(event.hdc, &event.rc, |canvas, all| {
                    self.draw_control(canvas, part, control, all);
                });
                return Some(LRESULT(CDRF_SKIPDEFAULT as isize));
            }
            _ => return None,
        }
        Some(LRESULT(0))
    }
}

pub unsafe extern "system" fn on_message(
    handle: HWND,
    message: u32,
    first: WPARAM,
    second: LPARAM,
) -> LRESULT {
    current()
        .and_then(|window| window.on_message(message, first, second))
        // SAFETY: Windows gave these values for this window.
        .unwrap_or_else(|| unsafe { DefWindowProcW(handle, message, first, second) })
}

/// Waits for something to happen in the window, during this time at most, and answers to it. It answers
/// only once: on a slow computer, the animations ask for the next frame before the end of the last one.
pub fn wait(time: Duration) {
    // SAFETY: plain calls. The message goes in a value that outlives them.
    unsafe {
        let time = time.as_millis() as u32;
        MsgWaitForMultipleObjectsEx(None, time, QS_ALLINPUT, MWMO_INPUTAVAILABLE);
        let mut message = MSG::default();
        if PeekMessageW(&mut message, None, 0, 0, PM_REMOVE).as_bool() {
            match current() {
                Some(window) => window.handle_message(&message),
                None => {
                    DispatchMessageW(&message);
                }
            }
        }
    }
}

#[cfg(test)]
pub mod tests {
    use std::thread;

    use windows::{
        Win32::{
            Foundation::GENERIC_ALL,
            System::{
                StationsAndDesktops::{CreateDesktopW, DESKTOP_CONTROL_FLAGS, SetThreadDesktop},
                Threading::GetCurrentThreadId,
            },
            UI::{
                Input::KeyboardAndMouse::VK_TAB,
                WindowsAndMessaging::{
                    GetWindowRect, PM_NOREMOVE, PostMessageW, PostThreadMessageW, SendMessageW,
                    WM_APP,
                },
            },
        },
        core::{PCWSTR, w},
    };

    use super::{super::progress::Progress, *};
    use crate::{
        install::Step,
        screens::{Language, Screen},
    };

    /// Does the work on a thread whose windows are not on the screen of the user.
    pub fn out_of_sight(desktop: PCWSTR, work: impl FnOnce() + Send + 'static) {
        let name = desktop.0 as usize;
        let thread = thread::spawn(move || {
            let name = PCWSTR(name as _);
            // SAFETY: plain calls. The thread has no window yet. The desktop lives as long as the tests.
            unsafe {
                let access = GENERIC_ALL.0;
                let desktop =
                    CreateDesktopW(name, None, None, DESKTOP_CONTROL_FLAGS(0), access, None);
                SetThreadDesktop(desktop.unwrap()).unwrap();
            }
            work();
        });
        thread.join().unwrap();
    }

    #[test]
    fn waiting_ends_even_when_something_always_happens() {
        // SAFETY: plain calls. The message goes in a value that outlives them.
        unsafe {
            for _ in 0..2 {
                PostThreadMessageW(GetCurrentThreadId(), WM_APP, WPARAM(0), LPARAM(0)).unwrap();
            }
            wait(Duration::ZERO);
            let mut message = MSG::default();
            assert!(PeekMessageW(&mut message, None, 0, 0, PM_NOREMOVE).as_bool());
        }
    }

    #[test]
    fn another_screen_keeps_the_choice() {
        out_of_sight(w!("brume-setup-another-screen"), || {
            let window = Window::open().unwrap();
            let screen = Screen::Uninstall { has_data: true };
            let dialog = screen.dialog(Language::English, Some(false));
            window.show(&dialog, None).unwrap();
            window.choose(1);
            window.focused.set(Part::Button(1));
            window.give_focus();
            let wanted = RECT {
                left: 30,
                top: 40,
                right: 700,
                bottom: 600,
            };
            let mut place = RECT::default();
            // SAFETY: the rectangles outlive the calls.
            unsafe {
                let wanted = LPARAM(&raw const wanted as isize);
                SendMessageW(window.handle, WM_DPICHANGED, None, Some(wanted));
                GetWindowRect(window.handle, &mut place).unwrap();
            }
            assert_eq!((place.left, place.top), (30, 40));
            assert_eq!(window.choices(), (1, false));
            // SAFETY: plain query.
            let focus = unsafe { GetFocus() };
            assert_eq!(window.part_of(focus), Some(Part::Button(1)));
        });
    }

    #[test]
    fn nothing_answers_during_the_work() {
        out_of_sight(w!("brume-setup-work"), || {
            let window = Window::open().unwrap();
            window
                .show(
                    &Screen::Installing(Step::Files).dialog(Language::English, None),
                    Some(Progress::new(0, 1)),
                )
                .unwrap();
            for key in [VK_TAB, VK_RETURN, VK_ESCAPE] {
                let key = WPARAM(key.0.into());
                // SAFETY: plain call.
                unsafe { PostMessageW(Some(window.handle), WM_KEYDOWN, key, LPARAM(1)) }.unwrap();
            }
            // SAFETY: plain call.
            unsafe { PostMessageW(Some(window.handle), WM_CLOSE, WPARAM(0), LPARAM(0)) }.unwrap();
            for _ in 0..50 {
                wait(Duration::from_millis(2));
            }
            assert_eq!(window.answer(), None);
        });
    }
}
