//! Message loop and window procedures.

use windows::Win32::{
    Foundation::{HWND, LPARAM, LRESULT, RECT, WPARAM},
    Graphics::Gdi::{CreateSolidBrush, DeleteObject, FillRect, HDC},
    UI::{
        HiDpi::{GetDpiForWindow, GetSystemMetricsForDpi},
        Input::KeyboardAndMouse::VK_F4,
        WindowsAndMessaging::*,
    },
};

use super::{BACKGROUND, HANDLER, MIN_SIZE, WindowEvent, closing, scale_of};
use crate::platform::{instance, system::field, wake::WM_WAKE};

/// Runs the message loop until `Window::quit`.
pub fn run() {
    let mut message = MSG::default();
    // SAFETY: the standard message loop.
    unsafe {
        while GetMessageW(&mut message, None, 0, 0).0 > 0 {
            let _ = TranslateMessage(&message);
            DispatchMessageW(&message);
        }
    }
}

fn emit(event: WindowEvent) {
    HANDLER.with_borrow(|handler| {
        if let Some(handler) = handler {
            handler(event);
        }
    });
}

pub(super) extern "system" fn view_proc(hwnd: HWND, message: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    match message {
        WM_ERASEBKGND => LRESULT(1),
        // SAFETY: forwards the parameters received from the system.
        _ => unsafe { DefWindowProcW(hwnd, message, w, l) },
    }
}

pub(super) extern "system" fn window_proc(
    hwnd: HWND,
    message: u32,
    w: WPARAM,
    l: LPARAM,
) -> LRESULT {
    match message {
        WM_WAKE => emit(WindowEvent::Wake),
        WM_SIZE => emit(WindowEvent::Resized),
        WM_MOVE => emit(WindowEvent::Moved),
        WM_TIMER => emit(WindowEvent::Timer(w.0)),
        WM_CLOSE => emit(WindowEvent::CloseRequested),
        WM_SYSCOMMAND if w.0 as u32 & 0xfff0 == SC_CLOSE => {
            emit(match closing::is_from_the_shell() {
                true => WindowEvent::CloseRequested,
                false => WindowEvent::CloseSuggested,
            });
        }
        WM_SYSKEYDOWN if w.0 == usize::from(VK_F4.0) => emit(WindowEvent::CloseRequested),
        WM_ACTIVATE => {
            let other = HWND(l.0 as *mut _);
            let is_ours = other == hwnd || field::is_above_page(other, hwnd);
            emit(WindowEvent::FocusChanged(w.0 & 0xffff != 0 || is_ours));
        }
        WM_COPYDATA => {
            // SAFETY: the system guarantees the structure during this message.
            unsafe { instance::receive(l) };
            emit(WindowEvent::Incoming);
            return LRESULT(1);
        }
        WM_SETTINGCHANGE | WM_SYSCOLORCHANGE => {
            emit(WindowEvent::ThemeChanged);
            // SAFETY: forwards the parameters received from the system.
            return unsafe { DefWindowProcW(hwnd, message, w, l) };
        }
        WM_NCCALCSIZE if w.0 != 0 => return remove_title_bar(hwnd, w, l),
        WM_ERASEBKGND => {
            let mut rect = RECT::default();
            // SAFETY: `w` holds the device context to paint for this message.
            unsafe {
                let _ = GetClientRect(hwnd, &mut rect);
                let brush = CreateSolidBrush(BACKGROUND.get());
                FillRect(HDC(w.0 as _), &rect, brush);
                let _ = DeleteObject(brush.into());
            }
            return LRESULT(1);
        }
        WM_GETMINMAXINFO => {
            let scale = scale_of(hwnd);
            // SAFETY: the system guarantees the structure during this message.
            let info = unsafe { &mut *(l.0 as *mut MINMAXINFO) };
            info.ptMinTrackSize.x = (f64::from(MIN_SIZE.0) * scale) as i32;
            info.ptMinTrackSize.y = (f64::from(MIN_SIZE.1) * scale) as i32;
        }
        WM_DPICHANGED => {
            // SAFETY: the system guarantees the suggested rectangle during this message.
            unsafe {
                let r = *(l.0 as *const RECT);
                let _ = SetWindowPos(
                    hwnd,
                    None,
                    r.left,
                    r.top,
                    r.right - r.left,
                    r.bottom - r.top,
                    SWP_NOZORDER | SWP_NOACTIVATE,
                );
            }
        }
        // Without this, Windows would keep the focus on a window that has nothing to type in.
        WM_SETFOCUS => emit(WindowEvent::FocusChanged(true)),
        // SAFETY: forwards the parameters received from the system.
        _ => return unsafe { DefWindowProcW(hwnd, message, w, l) },
    }
    LRESULT(0)
}

/// Keeps the system borders on three sides and gives the title bar area to the interface.
fn remove_title_bar(hwnd: HWND, w: WPARAM, l: LPARAM) -> LRESULT {
    // SAFETY: with a non-zero `w`, `l` points to this structure during the message.
    unsafe {
        let params = l.0 as *mut NCCALCSIZE_PARAMS;
        let top = (*params).rgrc[0].top;
        let style = WINDOW_STYLE(GetWindowLongPtrW(hwnd, GWL_STYLE) as u32);
        if !style.contains(WS_THICKFRAME) {
            return LRESULT(0);
        }
        let result = DefWindowProcW(hwnd, WM_NCCALCSIZE, w, l);
        // A maximized window extends beyond the screen by the thickness of its borders.
        let hidden = if IsZoomed(hwnd).as_bool() {
            let dpi = GetDpiForWindow(hwnd);
            GetSystemMetricsForDpi(SM_CYSIZEFRAME, dpi)
                + GetSystemMetricsForDpi(SM_CXPADDEDBORDER, dpi)
        } else {
            0
        };
        (*params).rgrc[0].top = top + hidden;
        result
    }
}
