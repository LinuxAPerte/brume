//! What the window does when something happens in it.

use std::time::Duration;

use windows::Win32::{
    Foundation::{HWND, LPARAM, LRESULT, RECT, WPARAM},
    Graphics::Gdi::{
        BeginPaint, EndPaint, HDC, InvalidateRect, PAINTSTRUCT, SetBkMode, SetTextColor,
        TRANSPARENT,
    },
    UI::{
        Controls::{CDRF_SKIPDEFAULT, NM_CUSTOMDRAW, NMCUSTOMDRAW},
        Input::KeyboardAndMouse::{GetFocus, VIRTUAL_KEY, VK_ESCAPE, VK_RETURN},
        WindowsAndMessaging::{
            BN_CLICKED, BN_SETFOCUS, DefWindowProcW, DispatchMessageW, IsDialogMessageW, MSG,
            MWMO_INPUTAVAILABLE, MsgWaitForMultipleObjectsEx, PM_REMOVE, PeekMessageW, QS_ALLINPUT,
            TranslateMessage, WM_CLOSE, WM_COMMAND, WM_CTLCOLORSTATIC, WM_DPICHANGED,
            WM_ERASEBKGND, WM_KEYDOWN, WM_NOTIFY, WM_PAINT, WM_SETFOCUS, WM_TIMER,
        },
    },
};

use super::{
    canvas::Canvas,
    cards::StylePart,
    controls,
    look::to_windows,
    page::Part,
    paint,
    window::{Shown, Window, current},
};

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
                        Some(Part::Style(part)) if !matches!(part, StylePart::Tick(_)) => {
                            self.click(part);
                        }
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
            if let Ok(mut canvas) = Canvas::new(dc, page.width, page.height) {
                let filled = shown
                    .progress
                    .map(|progress| progress.filled(self.has_animations));
                paint::window(
                    &mut canvas,
                    &look,
                    &shown.dialog,
                    page,
                    paint::moment(self.start.get(), self.has_animations),
                    filled,
                );
                canvas.show(dc, &paint.rcPaint);
            }
        }
        // SAFETY: see above.
        let _ = unsafe { EndPaint(self.handle, &paint) };
    }

    /// Draws the hills and the stroke again when it has changed, and the bar.
    fn animate(&self) {
        let shown = self.shown.borrow();
        let Some(shown) = shown.as_ref() else {
            return;
        };
        let moment = paint::moment(self.start.get(), self.has_animations);
        let frame = Some(shown.dialog.mood.frame(moment));
        let mut changed = Vec::new();
        if self.frame.replace(frame) != frame {
            changed.push((0, shown.page.scene_height));
        }
        changed.extend(shown.page.bar.map(|bar| (bar.y, bar.y + bar.height)));
        for (top, bottom) in changed {
            let place = RECT {
                left: 0,
                top,
                right: shown.page.width,
                bottom,
            };
            // SAFETY: the rectangle outlives the call, which only takes note of it.
            let _ = unsafe { InvalidateRect(Some(self.handle), Some(&place), false) };
        }
    }

    /// The colours of a text drawn by Windows. Gives the brush of its background.
    fn color_text(&self, dc: HDC, control: HWND) -> LRESULT {
        let (look, part) = (self.look.borrow(), self.part_of(control));
        let (ink, brush) = match part {
            Some(Part::Text | Part::Style(_)) => (look.palette.ink_soft, look.brushes[0]),
            Some(Part::Fact(_)) => (look.palette.ink, look.brushes[1]),
            _ => (look.palette.ink, look.brushes[0]),
        };
        // SAFETY: plain calls on the context that Windows gave for this control.
        unsafe {
            SetTextColor(dc, to_windows(ink));
            SetBkMode(dc, TRANSPARENT);
        }
        LRESULT(brush.0 as isize)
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
            WM_COMMAND => {
                let part = self.part_of(HWND(second.0 as _))?;
                match ((first.0 >> 16) as u32, part) {
                    (BN_SETFOCUS, _) => self.focused.set(part),
                    (BN_CLICKED, Part::Button(index)) => self.press(Some(index)),
                    (BN_CLICKED, Part::Style(part)) => self.click(part),
                    _ => return None,
                }
            }
            WM_CTLCOLORSTATIC => {
                return Some(self.color_text(HDC(first.0 as _), HWND(second.0 as _)));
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
                let state = controls::state(control);
                let shown = self.shown.borrow();
                let Shown { dialog, cards, .. } = shown.as_ref()?;
                let look = &self.look.borrow();
                controls::draw(event.hdc, &event.rc, |canvas, all| match (part, cards) {
                    (Part::Style(part), Some(cards)) => {
                        cards.draw(canvas, look, &self.pictures, (part, all), state);
                    }
                    _ => paint::control(canvas, look, dialog, part, all, state),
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
