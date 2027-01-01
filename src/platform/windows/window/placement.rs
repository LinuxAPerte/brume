//! Where the window is on the screens, from one start to the next.

use windows::Win32::{
    Foundation::RECT,
    Graphics::Gdi::{
        GetMonitorInfoW, MONITOR_DEFAULTTONEAREST, MONITOR_DEFAULTTONULL, MONITORINFO,
        MonitorFromRect, MonitorFromWindow,
    },
    UI::WindowsAndMessaging::*,
};

use super::Window;
use crate::platform::window::Placement;

impl Window {
    pub(super) fn place(&self, placement: Option<Placement>) {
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
                    // A screen with another scale changes the size of what arrives there: the second time, it is already there.
                    for _ in 0..2 {
                        let _ = MoveWindow(self.hwnd, p.x, p.y, p.width, p.height, false);
                    }
                    return;
                }
            }
            if let Some(screen) = self.screen() {
                let area = screen.rcWork;
                let (area_width, area_height) = (area.right - area.left, area.bottom - area.top);
                let width = ((1280.0 * scale) as i32).min(area_width);
                let height = ((840.0 * scale) as i32).min(area_height);
                let x = area.left + (area_width - width) / 2;
                let y = area.top + (area_height - height) / 2;
                let _ = MoveWindow(self.hwnd, x, y, width, height, false);
            }
        }
    }

    /// The one that shows most of the window.
    pub(super) fn screen(&self) -> Option<MONITORINFO> {
        let mut screen = MONITORINFO {
            cbSize: size_of::<MONITORINFO>() as u32,
            ..Default::default()
        };
        // SAFETY: plain queries about our own window.
        unsafe {
            let monitor = MonitorFromWindow(self.hwnd, MONITOR_DEFAULTTONEAREST);
            GetMonitorInfoW(monitor, &mut screen).as_bool()
        }
        .then_some(screen)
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
        // These places are counted from what the bars of the system leave free, and not from the corner of the screen.
        let screen = self.screen()?;
        Some(Placement {
            x: normal.left + screen.rcWork.left - screen.rcMonitor.left,
            y: normal.top + screen.rcWork.top - screen.rcMonitor.top,
            width: normal.right - normal.left,
            height: normal.bottom - normal.top,
            maximized,
        })
    }
}
