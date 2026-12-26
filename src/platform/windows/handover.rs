//! Takes the keyboard back from a page, on the spot.
//!
//! The engine asks Brume about a shortcut and waits for the answer: the keys that follow are for the window that has the keyboard
//! when it goes on. The keyboard must have left the page by then. The main thread cannot do it: Windows would wait for the window
//! of the engine, which waits for the main thread. Another thread asks, and Windows gives the keyboard before it waits.

use std::{
    cell::OnceCell,
    sync::mpsc::{self, Sender},
    thread,
    time::{Duration, Instant},
};

use windows::Win32::{
    Foundation::HWND,
    System::Threading::{AttachThreadInput, GetCurrentThreadId},
    UI::{
        Input::KeyboardAndMouse::{EnableWindow, GetFocus, SetFocus},
        WindowsAndMessaging::{GetParent, GetWindowThreadProcessId, IsChild, IsGUIThread},
    },
};

use crate::timeline::mark;

/// The engine waits meanwhile. Windows only needs a fraction of it.
const LONGEST: Duration = Duration::from_millis(100);

#[derive(Default)]
pub struct Handover {
    asker: OnceCell<Sender<()>>,
}

impl Handover {
    /// Must be called on the thread of `window`, before the first shortcut. The two threads share their keyboard from now on:
    /// Windows forgets which keys are held when this begins.
    pub fn prepare(&self, window: HWND) {
        let (sender, asked) = mpsc::channel();
        let (say, ready) = mpsc::channel();
        let window = window.0 as isize;
        // SAFETY: plain query.
        let main = unsafe { GetCurrentThreadId() };
        thread::spawn(move || {
            // SAFETY: plain calls. The window may be gone, which is only an error.
            let is_shared = unsafe {
                let _ = IsGUIThread(true);
                AttachThreadInput(GetCurrentThreadId(), main, true).as_bool()
            };
            let _ = say.send(is_shared);
            while is_shared && asked.recv().is_ok() {
                // SAFETY: see above.
                let _ = unsafe { SetFocus(Some(HWND(window as _))) };
            }
        });
        if ready.recv() == Ok(true) {
            let _ = self.asker.set(sender);
        }
    }

    /// Gives the keyboard to `window` if something in it has the keyboard, even if the engine waits for an answer.
    pub fn take(&self, window: HWND) {
        // SAFETY: plain queries.
        let focused = unsafe { GetFocus() };
        // SAFETY: see above.
        if !unsafe { IsChild(window, focused) }.as_bool() {
            return;
        }
        // SAFETY: see above.
        if unsafe { GetWindowThreadProcessId(focused, None) == GetCurrentThreadId() } {
            // The first of the two steps of the engine. Its view cannot be reached any more, and Windows refuses the second one.
            // SAFETY: plain calls on our own windows.
            unsafe {
                if let Ok(view) = GetParent(focused) {
                    let _ = EnableWindow(view, false);
                }
                let _ = SetFocus(Some(window));
            }
            return;
        }
        let is_asked = self.asker.get().is_some_and(|asker| asker.send(()).is_ok());
        let start = Instant::now();
        // SAFETY: plain query.
        while is_asked && unsafe { GetFocus() } != window && start.elapsed() < LONGEST {
            thread::yield_now();
        }
        // SAFETY: plain query.
        let is_taken = unsafe { GetFocus() } == window;
        mark(if is_taken {
            "the page has lost the keyboard"
        } else {
            "the page keeps the keyboard"
        });
    }
}

#[cfg(test)]
mod tests {
    use windows::{
        Win32::{
            Foundation::{LPARAM, LRESULT, WPARAM},
            UI::WindowsAndMessaging::*,
        },
        core::w,
    };

    use super::*;

    const WAIT: u32 = WM_APP + 1;

    thread_local! {
        static WAITING: OnceCell<(Sender<()>, mpsc::Receiver<()>)> = const { OnceCell::new() };
    }

    /// As the window of the engine: it answers nothing while it waits for Brume.
    extern "system" fn engine(window: HWND, message: u32, w: WPARAM, l: LPARAM) -> LRESULT {
        if message == WAIT {
            WAITING.with(|waiting| {
                let (say, answer) = waiting.get().unwrap();
                say.send(()).unwrap();
                let _ = answer.recv();
            });
            return LRESULT(0);
        }
        // SAFETY: forwards the arguments of the message.
        unsafe { DefWindowProcW(window, message, w, l) }
    }

    fn window(parent: Option<HWND>) -> HWND {
        let style = parent.map_or(WS_OVERLAPPEDWINDOW, |_| WS_CHILD) | WS_VISIBLE;
        let class = w!("STATIC");
        let name = w!("handover");
        // SAFETY: plain call with constant names.
        unsafe {
            CreateWindowExW(
                WINDOW_EX_STYLE(0),
                class,
                name,
                style,
                0,
                0,
                300,
                200,
                parent,
                None,
                None,
                None,
            )
        }
        .unwrap()
    }

    fn pump(is_over: impl Fn() -> bool) {
        let start = Instant::now();
        while !is_over() && start.elapsed() < Duration::from_secs(5) {
            let mut message = MSG::default();
            // SAFETY: plain message loop of this thread.
            while unsafe { PeekMessageW(&raw mut message, None, 0, 0, PM_REMOVE) }.as_bool() {
                // SAFETY: see above.
                unsafe { DispatchMessageW(&raw const message) };
            }
            thread::sleep(Duration::from_millis(1));
        }
    }

    #[test]
    fn the_keyboard_leaves_an_engine_that_waits() {
        let main = window(None);
        let handover = Handover::default();
        handover.prepare(main);
        let (say, said) = mpsc::channel();
        let (answer, answered) = mpsc::channel();
        let (tell, told) = mpsc::channel();
        let parent = main.0 as isize;
        let other = thread::spawn(move || {
            WAITING.with(|waiting| drop(waiting.set((say, answered))));
            let child = window(Some(HWND(parent as _)));
            // SAFETY: plain calls on the window of this thread.
            unsafe {
                SetWindowLongPtrW(child, GWLP_WNDPROC, engine as *const () as isize);
                let _ = SetFocus(Some(child));
            }
            tell.send(child.0 as isize).unwrap();
            // SAFETY: plain query.
            pump(|| !unsafe { IsWindow(Some(HWND(parent as _))) }.as_bool());
        });
        let child = std::cell::Cell::new(None);
        pump(|| {
            child.set(child.get().or(told.try_recv().ok()));
            child.get().is_some()
        });
        let child = HWND(child.get().expect("the other window is there") as _);
        // SAFETY: plain query.
        let focused = || unsafe { GetFocus() };
        pump(|| focused() == child);
        assert_eq!(focused(), child, "the engine has the keyboard");

        // SAFETY: plain call.
        unsafe { PostMessageW(Some(child), WAIT, WPARAM(0), LPARAM(0)) }.unwrap();
        said.recv().unwrap();
        let start = Instant::now();
        handover.take(main);
        let time = start.elapsed();
        assert_eq!(focused(), main, "it leaves at once");
        assert!(time < LONGEST, "{time:?}");
        println!("the keyboard has left after {time:?}");
        answer.send(()).unwrap();
        pump(|| start.elapsed() > Duration::from_millis(300));
        assert_eq!(focused(), main, "and does not come back");
        // SAFETY: plain call on our own window.
        unsafe { DestroyWindow(main) }.unwrap();
        other.join().unwrap();
    }
}
