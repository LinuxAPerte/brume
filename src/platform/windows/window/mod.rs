//! The main window: a normal resizable window whose title bar is drawn by the interface.

use std::{
    cell::{Cell, RefCell},
    path::Path,
    rc::Rc,
};

use brume_native::Contrast;
use windows::{
    Win32::{
        Foundation::{COLORREF, HINSTANCE, HWND, LPARAM, POINT, RECT, WPARAM},
        Graphics::{
            Dwm::{
                DWMWA_USE_IMMERSIVE_DARK_MODE, DwmExtendFrameIntoClientArea, DwmSetWindowAttribute,
            },
            Gdi::{
                GetMonitorInfoW, InvalidateRect, MONITOR_DEFAULTTONEAREST, MONITOR_DEFAULTTONULL,
                MONITORINFO, MonitorFromRect, MonitorFromWindow,
            },
        },
        System::LibraryLoader::GetModuleHandleW,
        UI::{
            Controls::MARGINS,
            HiDpi::GetDpiForWindow,
            Input::KeyboardAndMouse::{GetFocus, ReleaseCapture, SetFocus},
            WindowsAndMessaging::*,
        },
    },
    core::{PCWSTR, Result, w},
};

use super::{capture, shell, surface::Surface, wake::Waker};
use crate::platform::{
    field::{TextField, Writer},
    surface::Client,
    window::{DragArea, Placement, WindowEvent},
};

mod cover;
mod host;
mod procedures;

pub use cover::Cover;
pub use host::ViewHost;
pub use procedures::run;
use procedures::{view_proc, window_proc};

pub const CLASS_NAME: PCWSTR = w!("BrumeWindow");
const VIEW_CLASS_NAME: PCWSTR = w!("BrumeView");
/// Smallest usable size, in logical pixels.
const MIN_SIZE: (i32, i32) = (480, 360);

type Handler = Box<dyn Fn(WindowEvent)>;

thread_local! {
    static HANDLER: RefCell<Option<Handler>> = const { RefCell::new(None) };
    static BACKGROUND: Cell<COLORREF> = const { Cell::new(COLORREF(0)) };
    static SCALE_OVERRIDE: Cell<Option<f64>> = const { Cell::new(None) };
}

pub struct Window {
    hwnd: HWND,
    /// Style and placement to restore when leaving full screen.
    before_fullscreen: Cell<Option<(WINDOW_STYLE, WINDOWPLACEMENT)>>,
}

impl Window {
    /// Creates the window without showing it. `handler` receives every event on this thread.
    pub fn create(
        placement: Option<Placement>,
        scale: Option<f64>,
        handler: impl Fn(WindowEvent) + 'static,
    ) -> Result<Self> {
        HANDLER.set(Some(Box::new(handler)));
        SCALE_OVERRIDE.set(scale);
        // SAFETY: the classes and the window are created with valid static names, and the window
        // procedures below match the expected signature.
        let hwnd = unsafe {
            let instance = HINSTANCE(GetModuleHandleW(None)?.0);
            let cursor = LoadCursorW(None, IDC_ARROW)?;
            // The icon has identifier 1 in the resources, see build.rs.
            let icon = LoadIconW(Some(instance), PCWSTR(1 as _)).unwrap_or_default();
            RegisterClassExW(&WNDCLASSEXW {
                cbSize: size_of::<WNDCLASSEXW>() as u32,
                lpfnWndProc: Some(window_proc),
                hInstance: instance,
                hCursor: cursor,
                hIcon: icon,
                lpszClassName: CLASS_NAME,
                ..Default::default()
            });
            RegisterClassExW(&WNDCLASSEXW {
                cbSize: size_of::<WNDCLASSEXW>() as u32,
                lpfnWndProc: Some(view_proc),
                hInstance: instance,
                hCursor: cursor,
                lpszClassName: VIEW_CLASS_NAME,
                ..Default::default()
            });
            CreateWindowExW(
                WINDOW_EX_STYLE(0),
                CLASS_NAME,
                w!("Brume"),
                WS_OVERLAPPEDWINDOW | WS_CLIPCHILDREN,
                CW_USEDEFAULT,
                CW_USEDEFAULT,
                CW_USEDEFAULT,
                CW_USEDEFAULT,
                None,
                None,
                Some(instance),
                None,
            )?
        };
        let window = Self {
            hwnd,
            before_fullscreen: Cell::new(None),
        };
        window.place(placement);
        // SAFETY: `hwnd` is the window created above.
        unsafe {
            // One pixel of system frame keeps the border and the shadow without a title bar.
            let margins = MARGINS {
                cyTopHeight: 1,
                ..Default::default()
            };
            DwmExtendFrameIntoClientArea(hwnd, &margins)?;
            SetWindowPos(
                hwnd,
                None,
                0,
                0,
                0,
                0,
                SWP_FRAMECHANGED | SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE,
            )?;
        }
        Ok(window)
    }

    fn place(&self, placement: Option<Placement>) {
        let scale = self.scale();
        // SAFETY: plain queries and moves on our own window.
        unsafe {
            if let Some(p) = placement {
                let rect = RECT {
                    left: p.x,
                    top: p.y,
                    right: p.x + p.width,
                    bottom: p.y + p.height,
                };
                // The screen may have been unplugged since the last start.
                if !MonitorFromRect(&rect, MONITOR_DEFAULTTONULL).is_invalid() {
                    let _ = MoveWindow(self.hwnd, p.x, p.y, p.width, p.height, false);
                    return;
                }
            }
            let monitor = MonitorFromWindow(self.hwnd, MONITOR_DEFAULTTONEAREST);
            let mut info = MONITORINFO {
                cbSize: size_of::<MONITORINFO>() as u32,
                ..Default::default()
            };
            if GetMonitorInfoW(monitor, &mut info).as_bool() {
                let area = info.rcWork;
                let (area_width, area_height) = (area.right - area.left, area.bottom - area.top);
                let width = ((1280.0 * scale) as i32).min(area_width);
                let height = ((840.0 * scale) as i32).min(area_height);
                let x = area.left + (area_width - width) / 2;
                let y = area.top + (area_height - height) / 2;
                let _ = MoveWindow(self.hwnd, x, y, width, height, false);
            }
        }
    }

    pub(in crate::platform) fn hwnd(&self) -> HWND {
        self.hwnd
    }

    pub fn waker(&self) -> Waker {
        Waker::new(self.hwnd)
    }

    /// Physical pixels per logical pixel.
    pub fn scale(&self) -> f64 {
        scale_of(self.hwnd)
    }

    pub fn show(&self, maximized: bool) {
        let command = if maximized { SW_SHOWMAXIMIZED } else { SW_SHOW };
        // SAFETY: plain call on our own window.
        let _ = unsafe { ShowWindow(self.hwnd, command) };
    }

    pub fn hide(&self) {
        // SAFETY: plain call on our own window.
        let _ = unsafe { ShowWindow(self.hwnd, SW_HIDE) };
    }

    /// Brings the window to the front after another start of the browser.
    pub fn activate(&self) {
        // SAFETY: plain calls on our own window.
        unsafe {
            if IsIconic(self.hwnd).as_bool() {
                let _ = ShowWindow(self.hwnd, SW_RESTORE);
            }
            let _ = SetForegroundWindow(self.hwnd);
        }
    }

    pub fn is_maximized(&self) -> bool {
        // SAFETY: plain query on our own window.
        unsafe { IsZoomed(self.hwnd).as_bool() }
    }

    pub fn is_minimized(&self) -> bool {
        // SAFETY: plain query on our own window.
        unsafe { IsIconic(self.hwnd).as_bool() }
    }

    pub fn minimize(&self) {
        // SAFETY: plain call on our own window.
        let _ = unsafe { ShowWindow(self.hwnd, SW_MINIMIZE) };
    }

    pub fn toggle_maximized(&self) {
        let command = if self.is_maximized() {
            SW_RESTORE
        } else {
            SW_MAXIMIZE
        };
        // SAFETY: plain call on our own window.
        let _ = unsafe { ShowWindow(self.hwnd, command) };
    }

    pub fn request_close(&self) {
        // SAFETY: plain call on our own window.
        let _ = unsafe { PostMessageW(Some(self.hwnd), WM_CLOSE, WPARAM(0), LPARAM(0)) };
    }

    /// Hands the mouse button being held to the system, to move or resize the window.
    pub fn start_drag(&self, area: DragArea) {
        let hit = match area {
            DragArea::Move => HTCAPTION,
            DragArea::ResizeTop => HTTOP,
        };
        // SAFETY: the documented way to start a move or resize from a custom title bar.
        unsafe {
            let _ = ReleaseCapture();
            let _ = PostMessageW(
                Some(self.hwnd),
                WM_NCLBUTTONDOWN,
                WPARAM(hit as usize),
                LPARAM(0),
            );
        }
    }

    /// Shows the system menu (move, resize, close) under the pointer.
    pub fn show_system_menu(&self) {
        // SAFETY: plain calls on our own window; the menu belongs to the system.
        unsafe {
            let menu = GetSystemMenu(self.hwnd, false);
            let mut point = POINT::default();
            if GetCursorPos(&mut point).is_err() {
                return;
            }
            let command = TrackPopupMenu(
                menu,
                TPM_RETURNCMD | TPM_NONOTIFY,
                point.x,
                point.y,
                None,
                self.hwnd,
                None,
            );
            if command.0 != 0 {
                let _ = PostMessageW(
                    Some(self.hwnd),
                    WM_SYSCOMMAND,
                    WPARAM(command.0 as usize),
                    LPARAM(0),
                );
            }
        }
    }

    pub fn set_fullscreen(&self, fullscreen: bool) {
        if fullscreen == self.is_fullscreen() {
            return;
        }
        // SAFETY: plain style and position changes on our own window.
        unsafe {
            if let Some((style, placement)) = self.before_fullscreen.take() {
                SetWindowLongPtrW(self.hwnd, GWL_STYLE, style.0 as isize);
                let _ = SetWindowPlacement(self.hwnd, &placement);
                let _ = SetWindowPos(
                    self.hwnd,
                    None,
                    0,
                    0,
                    0,
                    0,
                    SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_FRAMECHANGED,
                );
                return;
            }
            let mut placement = WINDOWPLACEMENT {
                length: size_of::<WINDOWPLACEMENT>() as u32,
                ..Default::default()
            };
            let mut info = MONITORINFO {
                cbSize: size_of::<MONITORINFO>() as u32,
                ..Default::default()
            };
            let monitor = MonitorFromWindow(self.hwnd, MONITOR_DEFAULTTONEAREST);
            if GetWindowPlacement(self.hwnd, &mut placement).is_err()
                || !GetMonitorInfoW(monitor, &mut info).as_bool()
            {
                return;
            }
            let style = WINDOW_STYLE(GetWindowLongPtrW(self.hwnd, GWL_STYLE) as u32);
            self.before_fullscreen.set(Some((style, placement)));
            let plain = style & !(WS_OVERLAPPEDWINDOW | WS_MAXIMIZE);
            SetWindowLongPtrW(self.hwnd, GWL_STYLE, plain.0 as isize);
            let area = info.rcMonitor;
            let _ = SetWindowPos(
                self.hwnd,
                Some(HWND_TOP),
                area.left,
                area.top,
                area.right - area.left,
                area.bottom - area.top,
                SWP_FRAMECHANGED,
            );
        }
    }

    pub fn is_fullscreen(&self) -> bool {
        let saved = self.before_fullscreen.take();
        self.before_fullscreen.set(saved);
        saved.is_some()
    }

    /// Position to store for the next start: the normal one, even when maximized or full screen.
    pub fn placement(&self) -> Option<Placement> {
        let mut current = WINDOWPLACEMENT {
            length: size_of::<WINDOWPLACEMENT>() as u32,
            ..Default::default()
        };
        // SAFETY: plain query on our own window.
        let mut maximized = unsafe {
            GetWindowPlacement(self.hwnd, &mut current).ok()?;
            self.is_maximized()
                || (self.is_minimized() && current.flags.contains(WPF_RESTORETOMAXIMIZED))
        };
        let saved = self.before_fullscreen.take();
        self.before_fullscreen.set(saved);
        if let Some((style, placement)) = saved {
            current = placement;
            maximized = style.contains(WS_MAXIMIZE);
        }
        let normal = current.rcNormalPosition;
        Some(Placement {
            x: normal.left,
            y: normal.top,
            width: normal.right - normal.left,
            height: normal.bottom - normal.top,
            maximized,
        })
    }

    pub fn set_title(&self, title: &str) {
        let title = super::text::wide(title);
        // SAFETY: `title` is a zero-terminated string that outlives the call.
        let _ = unsafe { SetWindowTextW(self.hwnd, PCWSTR(title.as_ptr())) };
    }

    /// Whether the other programs can see the window in what they record of the screen, with all that floats above it.
    pub fn set_captured(&self, is_captured: bool) -> Result<()> {
        capture::set(self.hwnd, is_captured)
    }

    /// Colour shown before the interface is painted, and shade of the window border.
    pub fn set_background(&self, (r, g, b): (u8, u8, u8), dark: bool) {
        BACKGROUND.set(COLORREF(u32::from_le_bytes([r, g, b, 0])));
        let dark = windows::core::BOOL::from(dark);
        // SAFETY: the attribute expects a pointer to a BOOL of this size.
        unsafe {
            let _ = DwmSetWindowAttribute(
                self.hwnd,
                DWMWA_USE_IMMERSIVE_DARK_MODE,
                (&raw const dark).cast(),
                size_of_val(&dark) as u32,
            );
            let _ = InvalidateRect(Some(self.hwnd), None, true);
        }
    }

    pub fn widget(&self) -> HWND {
        self.hwnd
    }

    pub fn set_timer(&self, id: usize, milliseconds: u32) {
        // SAFETY: plain call on our own window, without a callback.
        unsafe { SetTimer(Some(self.hwnd), id, milliseconds, None) };
    }

    pub fn stop_timer(&self, id: usize) {
        // SAFETY: plain call on our own window.
        let _ = unsafe { KillTimer(Some(self.hwnd), id) };
    }

    pub fn client_size(&self) -> (i32, i32) {
        let mut rect = RECT::default();
        // SAFETY: plain query on our own window.
        let _ = unsafe { GetClientRect(self.hwnd, &mut rect) };
        (rect.right, rect.bottom)
    }

    /// Creates a child window that will hold one web view.
    pub fn create_view_host(&self, see_through: bool) -> Result<ViewHost> {
        // A see-through window is painted after the windows below it, so that they stay visible
        // through its transparent areas.
        let style = if see_through {
            WS_EX_TRANSPARENT
        } else {
            WINDOW_EX_STYLE(0)
        };
        // SAFETY: the class was registered by `create`, and the parent is our own window.
        let hwnd = unsafe {
            CreateWindowExW(
                style,
                VIEW_CLASS_NAME,
                w!(""),
                WS_CHILD | WS_CLIPCHILDREN,
                0,
                0,
                0,
                0,
                Some(self.hwnd),
                None,
                None,
                None,
            )?
        };
        Ok(ViewHost(hwnd))
    }

    /// A place that Brume draws itself.
    pub fn create_surface(&self, client: Rc<dyn Client>) -> Result<Surface> {
        Surface::create(self.hwnd, client)
    }

    /// The same, above the page.
    pub fn create_panel(&self, client: Rc<dyn Client>) -> Result<Surface> {
        Surface::create_panel(self.hwnd, client)
    }

    /// A line where the user writes, which is hidden at first.
    pub fn create_field(&self, _folder: &Path, writer: Rc<dyn Writer>) -> Result<TextField> {
        TextField::create(self.hwnd, writer)
    }

    /// The colours of the contrast theme of the system, when the user has one.
    pub fn contrast(&self) -> Option<Contrast> {
        shell::contrast()
    }

    /// Pixels of the screen for one of `client_size`.
    pub fn density(&self) -> f64 {
        1.0
    }

    /// Takes the keyboard, when there is no view to give it to.
    pub fn focus(&self) {
        // SAFETY: plain call on our own window.
        let _ = unsafe { SetFocus(Some(self.hwnd)) };
    }

    /// Nothing in the window has the keyboard.
    pub fn has_keyboard(&self) -> bool {
        // SAFETY: plain query.
        unsafe { GetFocus() == self.hwnd }
    }

    /// Ends the message loop of `run`.
    pub fn quit(&self) {
        // SAFETY: called on the thread that runs the message loop.
        unsafe { PostQuitMessage(0) };
    }
}

fn scale_of(hwnd: HWND) -> f64 {
    SCALE_OVERRIDE.get().unwrap_or_else(|| {
        // SAFETY: plain query on our own window.
        let dpi = unsafe { GetDpiForWindow(hwnd) };
        if dpi == 0 { 1.0 } else { f64::from(dpi) / 96.0 }
    })
}
