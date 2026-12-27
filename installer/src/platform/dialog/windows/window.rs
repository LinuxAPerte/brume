//! The window. It stays open from the first question to the last message, and its content changes.

use std::{
    cell::{Cell, RefCell},
    rc::Rc,
    time::Instant,
};

use windows::{
    Win32::{
        Foundation::{HWND, RECT},
        Graphics::{
            Dwm::{
                DWMWA_CAPTION_COLOR, DWMWA_TEXT_COLOR, DWMWA_USE_IMMERSIVE_DARK_MODE,
                DWMWINDOWATTRIBUTE, DwmSetWindowAttribute,
            },
            Gdi::{
                GetDC, GetMonitorInfoW, InvalidateRect, MONITOR_DEFAULTTONEAREST, MONITORINFO,
                MonitorFromWindow, ReleaseDC,
            },
        },
        System::LibraryLoader::GetModuleHandleW,
        UI::{
            HiDpi::{AdjustWindowRectExForDpi, GetDpiForWindow},
            Input::KeyboardAndMouse::{EnableWindow, SetFocus},
            WindowsAndMessaging::{
                CW_USEDEFAULT, CreateWindowExW, DestroyWindow, EnableMenuItem, GetMessageW,
                GetSystemMenu, GetWindowRect, IDC_ARROW, IsIconic, IsWindowVisible, LoadCursorW,
                LoadIconW, MF_BYCOMMAND, MF_ENABLED, MF_GRAYED, MSG, RegisterClassW, SC_CLOSE,
                SW_HIDE, SW_SHOWNOACTIVATE, SW_SHOWNORMAL, SWP_NOACTIVATE, SWP_NOZORDER,
                SetForegroundWindow, SetTimer, SetWindowPos, SetWindowTextW, ShowWindow,
                WINDOW_STYLE, WNDCLASSW, WS_CAPTION, WS_CLIPCHILDREN, WS_EX_CONTROLPARENT,
                WS_MINIMIZEBOX, WS_SYSMENU,
            },
        },
    },
    core::{BOOL, HSTRING, PCWSTR, Result, w},
};

use super::{
    Answer, Dialog, Mood, View,
    canvas::measure,
    colors::Palette,
    controls,
    events::on_message,
    look::{Look, has_animations, load_fonts, to_windows},
    motion::{Goal, Motion},
    page::{self, Area, Measure, Page, Part},
    paint,
    pictures::Pictures,
    progress::Progress,
};
use crate::styles::Style;

const CLASS: PCWSTR = w!("BrumeSetup");
const STYLE: WINDOW_STYLE =
    WINDOW_STYLE(WS_CAPTION.0 | WS_SYSMENU.0 | WS_MINIMIZEBOX.0 | WS_CLIPCHILDREN.0);
/// Milliseconds asked between two frames. Windows gives about 60 of them each second.
const TICK: u32 = 10;
/// The part of the picture that is out of the hills before the work.
const PEEK: f32 = 0.6;

thread_local! {
    static WINDOW: RefCell<Option<Rc<Window>>> = const { RefCell::new(None) };
}

#[cfg(test)]
thread_local! {
    /// Width, height and dots per inch of the screen that the tests pretend to have.
    pub static SCREEN: Cell<Option<(i32, i32, u32)>> = const { Cell::new(None) };
}

pub struct Shown {
    pub dialog: Dialog,
    pub page: Page,
    pub controls: Vec<(Part, HWND)>,
    /// Nothing for a question. The buttons are disabled during a work.
    pub progress: Option<Progress>,
}

pub struct Window {
    pub handle: HWND,
    /// When the window showed something else.
    pub start: Cell<Instant>,
    pub has_animations: bool,
    pub look: RefCell<Look>,
    /// Nothing while the content changes. No borrow is kept during a call that sends messages.
    pub shown: RefCell<Option<Shown>>,
    pressed: Cell<Option<usize>>,
    /// The control that has the keyboard, or that receives it when the window comes back.
    pub focused: Cell<Part>,
    pub frame: Cell<Option<usize>>,
    pub motion: RefCell<Motion>,
    /// Whether the frames follow one another.
    pub is_awake: Cell<bool>,
    pub pictures: Pictures,
}

impl Window {
    /// The window of this thread, which is still hidden when it is new.
    pub fn open() -> Result<Rc<Self>> {
        if let Some(window) = current() {
            return Ok(window);
        }
        load_fonts();
        let palette = Palette::of_system();
        // SAFETY: plain calls. The class and the names are constants. The icon has the number that
        // `build/main.rs` gives it.
        let handle = unsafe {
            let program = GetModuleHandleW(None)?;
            let class = WNDCLASSW {
                lpfnWndProc: Some(on_message),
                hInstance: program.into(),
                hIcon: LoadIconW(Some(program.into()), PCWSTR(1 as _))?,
                hCursor: LoadCursorW(None, IDC_ARROW)?,
                lpszClassName: CLASS,
                ..Default::default()
            };
            RegisterClassW(&class);
            CreateWindowExW(
                WS_EX_CONTROLPARENT,
                CLASS,
                w!("Brume"),
                STYLE,
                CW_USEDEFAULT,
                CW_USEDEFAULT,
                0,
                0,
                None,
                None,
                Some(program.into()),
                None,
            )?
        };
        color_title(handle, &palette);
        // The tests look at the page as soon as it is there.
        let has_animations = has_animations() && !cfg!(test);
        let window = Rc::new(Self {
            handle,
            start: Cell::new(Instant::now()),
            has_animations,
            look: RefCell::new(Look::new(palette, 2)),
            shown: RefCell::new(None),
            pressed: Cell::new(None),
            focused: Cell::new(Part::Button(0)),
            frame: Cell::default(),
            motion: RefCell::new(Motion::new(has_animations)),
            is_awake: Cell::default(),
            pictures: Pictures::default(),
        });
        WINDOW.with(|slot| slot.replace(Some(window.clone())));
        Ok(window)
    }

    /// Shows the dialog and waits for the answer. The window stays when the answer is not the last button:
    /// something comes next.
    pub fn ask(&self, dialog: &Dialog) -> Result<Answer> {
        self.show(dialog, None)?;
        self.pressed.set(None);
        let last = dialog.buttons.len().saturating_sub(1);
        let button = loop {
            if let Some(button) = self.answer() {
                break button;
            }
            let mut message = MSG::default();
            // SAFETY: the message goes in a value that outlives the call.
            if unsafe { GetMessageW(&mut message, None, 0, 0) }.0 <= 0 {
                break last;
            }
            self.handle_message(&message);
        };
        let (choice, is_checked) = self.choices();
        if button == last {
            // SAFETY: plain call.
            let _ = unsafe { ShowWindow(self.handle, SW_HIDE) };
        } else {
            self.enable(false);
        }
        Ok(Answer {
            button,
            choice,
            is_checked,
        })
    }

    /// Replaces the content of the window.
    pub fn show(&self, dialog: &Dialog, progress: Option<Progress>) -> Result<()> {
        self.show_at(None, dialog, progress)
    }

    /// Without a corner, the window stays where it is, or appears in the middle of the screen.
    fn show_at(
        &self,
        corner: Option<(i32, i32)>,
        dialog: &Dialog,
        progress: Option<Progress>,
    ) -> Result<()> {
        // SAFETY: plain query.
        let is_new = !unsafe { IsWindowVisible(self.handle) }.as_bool();
        // The window does not become smaller, so that its buttons stay in place.
        let mut smallest = 0;
        let mut is_new_page = true;
        if let Some(old) = self.shown.take() {
            if !is_new {
                smallest = old.page.height / self.look.borrow().cell;
            }
            // Only the text goes from one step of a work to the next.
            is_new_page = old.dialog.title != dialog.title;
            for (_, control) in old.controls {
                // SAFETY: this window made the control, and nothing uses it any more.
                let _ = unsafe { DestroyWindow(control) };
            }
        }
        let (work_area, dpi) = self.screen()?;
        let mut frame = RECT::default();
        // SAFETY: the rectangle outlives the call.
        unsafe { AdjustWindowRectExForDpi(&mut frame, STYLE, false, WS_EX_CONTROLPARENT, dpi)? };
        let borders = (frame.right - frame.left, frame.bottom - frame.top);
        let room = (
            work_area.right - work_area.left - borders.0,
            work_area.bottom - work_area.top - borders.1,
        );
        let room = page::fit(dpi as i32, room);
        if self.look.borrow().cell != room.cell {
            let palette = self.look.borrow().palette;
            self.look.replace(Look::new(palette, room.cell));
        }
        let page =
            self.measured(|measure| Page::new(dialog, room, smallest, progress.is_some(), measure));
        self.prepare_pictures(dialog, &page);
        let (width, height) = (page.width + borders.0, page.height + borders.1);
        let controls = {
            let look = self.look.borrow();
            let create = |&place: &(Part, Area)| {
                Ok((
                    place.0,
                    controls::create(self.handle, &look, dialog, &page, place)?,
                ))
            };
            page.controls
                .iter()
                .map(create)
                .collect::<Result<Vec<_>>>()?
        };
        (self.motion.borrow_mut()).change(is_new_page, page.scene_height);
        self.shown.replace(Some(Shown {
            dialog: dialog.clone(),
            page,
            controls,
            progress,
        }));
        self.start.set(Instant::now());
        self.enable(progress.is_none());
        // SAFETY: plain calls on live windows.
        unsafe {
            // For the screen readers and the bar of Windows.
            SetWindowTextW(self.handle, &HSTRING::from(&dialog.title))?;
            if IsIconic(self.handle).as_bool() {
                let _ = ShowWindow(self.handle, SW_SHOWNOACTIVATE);
            }
            let mut place = RECT::default();
            GetWindowRect(self.handle, &mut place)?;
            let (x, y) = match corner {
                Some(corner) => corner,
                None if is_new => (
                    work_area.left + (work_area.right - work_area.left - width) / 2,
                    work_area.top + (work_area.bottom - work_area.top - height) / 2,
                ),
                None => {
                    // A page of another width takes the middle of the last one.
                    let wider = width - (place.right - place.left);
                    let higher = match wider {
                        0 => 0,
                        _ => height - (place.bottom - place.top),
                    };
                    let x = (place.left - wider / 2).min(work_area.right - width);
                    (x.max(work_area.left), place.top - higher / 2)
                }
            };
            // The buttons stay on the screen when the content becomes higher.
            let y = y.min(work_area.bottom - height).max(work_area.top);
            let how = SWP_NOZORDER | SWP_NOACTIVATE;
            SetWindowPos(self.handle, None, x, y, width, height, how)?;
            if is_new {
                let _ = ShowWindow(self.handle, SW_SHOWNORMAL);
                let _ = SetForegroundWindow(self.handle);
            }
            let _ = InvalidateRect(Some(self.handle), None, false);
        }
        self.animate();
        self.wake();
        self.focused.set(Part::Button(dialog.focused));
        self.give_focus();
        Ok(())
    }

    /// Asks for the frames again, after the window went to rest.
    pub fn wake(&self) {
        if !self.is_awake.replace(true) {
            // SAFETY: plain call on a live window.
            unsafe { SetTimer(Some(self.handle), 1, TICK, None) };
        }
    }

    /// Where the scene goes from here.
    pub fn goal(&self, shown: &Shown) -> Goal {
        let part = shown
            .progress
            .map_or(0.0, |progress| progress.filled(self.has_animations));
        Goal {
            shore: shown.page.scene_height as f32,
            rise: match (shown.dialog.view, shown.dialog.mood) {
                (View::Rising(_), Mood::Happy) => 1.0,
                (View::Rising(_), _) => PEEK + (1.0 - PEEK) * part,
                _ => 0.0,
            },
            rest: paint::rest(self.start.get()),
        }
    }

    /// Reads the pictures of the page before its first frame.
    fn prepare_pictures(&self, dialog: &Dialog, page: &Page) {
        let styles = match dialog.view {
            View::None => &[][..],
            View::Choices => &Style::ALL,
            View::Rising(style) => &[style],
        };
        for &style in styles {
            let is_dark = self.look.borrow().palette.is_dark;
            self.pictures.get(style, is_dark, page.picture);
        }
    }

    /// Gives the keyboard to the control that had it. Windows gives it to the window when it comes back.
    pub fn give_focus(&self) {
        let focused = self.shown.borrow().as_ref().and_then(|shown| {
            let wanted = |&&(part, _): &&(Part, HWND)| part == self.focused.get();
            let control = shown.controls.iter().find(wanted);
            control
                .filter(|_| shown.progress.is_none())
                .map(|known| known.1)
        });
        // SAFETY: plain call on a live window.
        let _ = unsafe { SetFocus(focused.or(Some(self.handle))) };
    }

    /// The part of the screen that is free for windows, and the dots per inch.
    fn screen(&self) -> Result<(RECT, u32)> {
        #[cfg(test)]
        if let Some((right, bottom, dpi)) = SCREEN.get() {
            let work_area = RECT {
                right,
                bottom,
                ..Default::default()
            };
            return Ok((work_area, dpi));
        }
        let mut monitor = MONITORINFO {
            cbSize: size_of::<MONITORINFO>() as u32,
            ..Default::default()
        };
        // SAFETY: the description outlives the call.
        unsafe {
            GetMonitorInfoW(
                MonitorFromWindow(self.handle, MONITOR_DEFAULTTONEAREST),
                &mut monitor,
            )
            .ok()?;
            Ok((monitor.rcWork, GetDpiForWindow(self.handle)))
        }
    }

    /// Gives what `lay_out` needs to measure the texts.
    fn measured(&self, lay_out: impl FnOnce(Measure) -> Page) -> Page {
        let look = self.look.borrow();
        // SAFETY: plain calls. The context is released once, after its last use.
        unsafe {
            let dc = GetDC(Some(self.handle));
            let page = lay_out(&|font, text, width| measure(dc, look.font(font), text, width));
            ReleaseDC(Some(self.handle), dc);
            page
        }
    }

    /// The number of the chosen choice, and whether the box is ticked.
    pub fn choices(&self) -> (usize, bool) {
        let is_checked = |control| controls::state(control).1[1];
        let shown = self.shown.borrow();
        let mut chosen = (0, false);
        for &(part, control) in shown.iter().flat_map(|shown| &shown.controls) {
            match part {
                Part::Choice(index) if is_checked(control) => chosen.0 = index,
                Part::CheckBox => chosen.1 = is_checked(control),
                _ => {}
            }
        }
        chosen
    }

    /// While the work is done, nothing can be pressed and the window cannot be closed.
    fn enable(&self, is_enabled: bool) {
        let controls: Vec<_> = (self.shown.borrow().iter())
            .flat_map(|shown| shown.controls.clone())
            .collect();
        let state = if is_enabled { MF_ENABLED } else { MF_GRAYED };
        // SAFETY: plain calls on live windows.
        unsafe {
            for (part, control) in controls {
                if !controls::is_text(part) {
                    let _ = EnableWindow(control, is_enabled);
                }
            }
            let menu = GetSystemMenu(self.handle, false);
            let _ = EnableMenuItem(menu, SC_CLOSE, MF_BYCOMMAND | state);
        }
    }

    /// The part of the page that this control stands for.
    pub fn part_of(&self, control: HWND) -> Option<Part> {
        let shown = self.shown.borrow();
        let mut controls = shown.iter().flat_map(|shown| &shown.controls);
        controls.find_map(|&(part, known)| (known == control).then_some(part))
    }

    /// Answers with this button, or with the last one. Nothing answers for a work that is not finished.
    pub fn press(&self, button: Option<usize>) {
        if let Some(shown) = self
            .shown
            .borrow()
            .as_ref()
            .filter(|shown| shown.progress.is_none())
        {
            let last = shown.dialog.buttons.len().saturating_sub(1);
            self.pressed.set(Some(button.unwrap_or(last)));
        }
    }

    pub fn answer(&self) -> Option<usize> {
        self.pressed.get()
    }

    /// Shows the same dialog on a screen with another scale.
    pub fn show_again(&self, corner: (i32, i32)) {
        let (choice, is_checked) = self.choices();
        let focused = self.focused.get();
        let shown = self.shown.borrow();
        let Some((mut dialog, progress)) =
            (shown.as_ref()).map(|shown| (shown.dialog.clone(), shown.progress))
        else {
            return;
        };
        drop(shown);
        if let Some(check_box) = &mut dialog.check_box {
            check_box.1 = is_checked;
        }
        if self.show_at(Some(corner), &dialog, progress).is_ok() {
            self.choose(choice);
            self.focused.set(focused);
            self.give_focus();
        }
    }

    pub fn choose(&self, choice: usize) {
        let controls: Vec<_> = (self.shown.borrow().iter())
            .flat_map(|shown| shown.controls.clone())
            .collect();
        for (part, control) in controls {
            if let Part::Choice(index) = part {
                controls::tick(control, index == choice);
            }
        }
    }
}

/// The window of this thread.
pub fn current() -> Option<Rc<Window>> {
    WINDOW.with(|window| window.borrow().clone())
}

/// Gives the bar of the title the colours of the window. Windows 10 keeps its own.
fn color_title(handle: HWND, palette: &Palette) {
    let set = |attribute: DWMWINDOWATTRIBUTE, value: u32| {
        // SAFETY: all these attributes take four bytes, which outlive the call.
        let _ = unsafe { DwmSetWindowAttribute(handle, attribute, (&raw const value).cast(), 4) };
    };
    set(
        DWMWA_USE_IMMERSIVE_DARK_MODE,
        BOOL::from(palette.is_dark).0 as u32,
    );
    set(DWMWA_CAPTION_COLOR, to_windows(palette.surface).0);
    set(DWMWA_TEXT_COLOR, to_windows(palette.ink).0);
}
