//! What a user does with the tabs of a browser: open one behind, and come back to one.

use std::{
    thread,
    time::{Duration, Instant},
};

use serde_json::json;
use windows::Win32::{
    Foundation::{LPARAM, WPARAM},
    System::Threading::{AttachThreadInput, GetCurrentThreadId},
    UI::{
        Input::KeyboardAndMouse::{
            GetKeyboardState, MAPVK_VK_TO_VSC, MapVirtualKeyW, SetKeyboardState, VK_0, VK_CONTROL,
        },
        WindowsAndMessaging::{
            GUITHREADINFO, GetGUIThreadInfo, GetWindowThreadProcessId, PostMessageW, WM_KEYDOWN,
            WM_KEYUP,
        },
    },
};

use super::{Kind, Session, picture};

/// A browser reads the modifiers when it receives the key: released too early, they are missed.
const HELD: Duration = Duration::from_millis(150);
/// Longest time left to a page that comes back.
const PATIENCE: Duration = Duration::from_secs(20);
/// Distance, in pixels, under which a page is at the same place.
const SAME_PLACE: u32 = 50;

/// What the user had in front of a page before leaving it.
pub struct Look {
    /// Points of the window where the pages are drawn.
    pub area: Vec<usize>,
    /// Colour of the page that hides the others.
    pub front: [u8; 3],
    pub common: [u8; 3],
    pub marks: usize,
    /// Pixels above the window.
    pub scroll: u32,
    /// Words near the middle of the window, and how far they are from its top. A page can grow or shrink
    /// above the window while it is hidden.
    pub words: String,
    pub top: u32,
}

/// Time from the key to each event, in milliseconds. `None` when it did not come.
pub struct Return {
    pub image: Option<f64>,
    pub usable: Option<f64>,
}

impl Session<'_> {
    /// Opens a link of the page at `from` in a tab that stays behind. Gives false if the user would have
    /// left the page.
    pub fn open_behind(&self, from: &str, link: &str) -> bool {
        if self.browser.kind == Kind::Brume {
            // On a desktop that is not shown, Windows says that no button is held, so Brume would put
            // the tab in front. This is the command of its interface for a tab behind.
            let request = json!({ "input": link, "newTab": true, "background": true });
            self.wait_for_brume(
                "the tab is opened",
                &format!("(send('navigate', {request}), true)"),
            );
        } else {
            let devtools = self.devtools();
            let page = devtools.page("the links", |url| url == from);
            let middle = page.eval(&format!(
                "(() => {{ const box = document.querySelector('a[href=\"{link}\"]')
                   .getBoundingClientRect(); return [box.x + 5, box.y + box.height / 2]; }})()"
            ));
            for (kind, buttons) in [("mousePressed", 4), ("mouseReleased", 0)] {
                let event = json!({
                    "type": kind, "x": middle[0], "y": middle[1],
                    "button": "middle", "buttons": buttons, "clickCount": 1,
                });
                page.call("Input.dispatchMouseEvent", event);
            }
        }
        thread::sleep(Duration::from_secs(1));
        let state = self.run_in(from, "document.visibilityState");
        let stayed = state.as_deref() == Some("visible");
        if !stayed {
            println!("{}, {link}: the links are {state:?}", self.browser.name);
        }
        stayed
    }

    /// Presses Ctrl and a digit, which shows a tab in every browser. The first one is 1.
    pub fn show_tab(&self, number: u16) {
        self.desktop.run(move || press_with_ctrl(VK_0.0 + number));
    }

    pub fn picture(&self) -> Option<picture::Picture> {
        self.desktop.run(picture::Picture::take)
    }

    /// Shows a tab again, and measures when the window looks like the page, then when the page is at the
    /// same place and answers a press.
    pub fn return_to(&self, number: u16, address: &str, look: &Look) -> Return {
        let start = Instant::now();
        thread::scope(|scope| {
            scope.spawn(|| self.show_tab(number));
            let image = scope.spawn(|| self.desktop.run(|| wait_for_image(look, start)));
            let usable = self.wait_until_usable(address, look, start);
            let image = image.join().expect("the window can be read");
            Return { image, usable }
        })
    }

    fn wait_until_usable(&self, address: &str, look: &Look, start: Instant) -> Option<f64> {
        let devtools = self.devtools();
        let (scroll, top, words) = (look.scroll, look.top, json!(look.words));
        // The press is kept from the page, which could follow a link. It avoids the frames, which would
        // take it: advertisements and requests for cookies.
        let ready = format!(
            "(() => {{
               const isThere = location.protocol.startsWith('http')
                 && document.visibilityState === 'visible' && document.readyState !== 'loading'
                 && performance.getEntriesByType('paint').length > 0;
               if (!isThere) return null;
               const isBack = (gap) => document.elementFromPoint(500, {top} + gap)
                 ?.textContent.trim().startsWith({words});
               let same = Math.abs(scrollY - {scroll}) <= {SAME_PLACE};
               for (let gap = -{SAME_PLACE}; {words} && !same && gap <= {SAME_PLACE}; gap += 10)
                 same = isBack(gap);
               if (!same) return null;
               if (window.pressSeen === undefined) {{
                 window.pressSeen = false;
                 for (const name of ['pointerdown', 'mousedown', 'pointerup', 'mouseup', 'click'])
                   addEventListener(name, (event) => {{
                     event.preventDefault();
                     event.stopImmediatePropagation();
                     window.pressSeen = true;
                   }}, true);
               }}
               for (const y of [400, 300, 500, 200, 600]) for (const x of [500, 300, 700, 100, 900]) {{
                 const element = document.elementFromPoint(x, y);
                 if (element && element.tagName !== 'IFRAME') return [x, y];
               }}
               return null;
             }})()"
        );
        while start.elapsed() < PATIENCE {
            let is_open = devtools.targets().iter().any(|(url, _)| url == address);
            if is_open {
                let page = devtools.page("the page", |url| url == address);
                let place = page.try_eval(&ready).unwrap_or_default();
                if place.is_array() {
                    for (kind, buttons) in [("mousePressed", 1), ("mouseReleased", 0)] {
                        let event = json!({
                            "type": kind, "x": place[0], "y": place[1],
                            "button": "left", "buttons": buttons, "clickCount": 1,
                        });
                        let _ = page.try_call("Input.dispatchMouseEvent", event);
                    }
                    if page.try_eval("window.pressSeen") == Ok(json!(true)) {
                        return Some(milliseconds(start));
                    }
                }
            }
            thread::sleep(Duration::from_millis(5));
        }
        let state = "[location.href, document.visibilityState, document.readyState, scrollY,
            document.elementFromPoint(500, 400)?.outerHTML.slice(0, 80), window.pressSeen].join()";
        let state = self.run_in(address, state);
        println!("not usable: {state:?}, instead of {scroll} px down");
        None
    }
}

/// The page is there when the window has its most common colour, and at least half as many points that
/// show something else: neither an empty page nor a waiting screen is enough.
fn wait_for_image(look: &Look, start: Instant) -> Option<f64> {
    let mut last = None;
    while start.elapsed() < PATIENCE {
        let picture = picture::Picture::take();
        let taken = milliseconds(start);
        if let Some(picture) = picture {
            let (common, marks) = picture.content(&look.area, look.front);
            if picture::is_same(common, look.common) && marks * 2 >= look.marks {
                return Some(taken);
            }
            last = Some((common, marks));
        }
    }
    let wanted = (look.common, look.marks);
    println!("not the page: colour and marks {last:?}, instead of {wanted:?}");
    None
}

fn milliseconds(start: Instant) -> f64 {
    start.elapsed().as_secs_f64() * 1000.0
}

/// Sends the key to the window that has the keyboard, without touching the one of the user.
fn press_with_ctrl(key: u16) {
    let (browser, ..) = picture::window_on_top().expect("the window is open");
    let mut focus = GUITHREADINFO {
        cbSize: size_of::<GUITHREADINFO>() as u32,
        ..Default::default()
    };
    // SAFETY: plain calls. Attaching gives access to the key state that the window reads. It is not the
    // one of the real keyboard, and it is put back before leaving.
    unsafe {
        let _ = GetGUIThreadInfo(GetWindowThreadProcessId(browser, None), &mut focus);
        let window = if focus.hwndFocus.is_invalid() {
            browser
        } else {
            focus.hwndFocus
        };
        let (own, thread) = (GetCurrentThreadId(), GetWindowThreadProcessId(window, None));
        AttachThreadInput(own, thread, true).expect("the threads can share their key state");
        let mut before = [0; 256];
        GetKeyboardState(&mut before).expect("the key state can be read");
        let mut state = before;
        state[VK_CONTROL.0 as usize] = 0x80;
        SetKeyboardState(&state).expect("the key state can be changed");
        let details = 1 | (MapVirtualKeyW(key.into(), MAPVK_VK_TO_VSC) as isize) << 16;
        let key = WPARAM(key.into());
        PostMessageW(Some(window), WM_KEYDOWN, key, LPARAM(details)).expect("the window is open");
        thread::sleep(HELD);
        let up = LPARAM(details | 0b11 << 30);
        let _ = PostMessageW(Some(window), WM_KEYUP, key, up);
        let _ = SetKeyboardState(&before);
        let _ = AttachThreadInput(own, thread, false);
    }
}
