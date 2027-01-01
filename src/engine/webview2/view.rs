//! One web view: a page, the interface, or the control page of the blocker.

use std::{
    cell::Cell,
    ptr,
    rc::Rc,
    time::{Duration, Instant},
};

use serde_json::json;
use webview2_com::{
    CreateCoreWebView2ControllerCompletedHandler, Microsoft::Web::WebView2::Win32::*,
    ProfileAddBrowserExtensionCompletedHandler,
};
use windows::{
    Win32::Foundation::RECT,
    core::{Interface, PCWSTR, Result, w},
};

use super::{
    content, environment::Environment, find::Finder, forms::Forms, keys, listeners, protocol::call,
};
use crate::{
    engine::{
        ViewClient,
        view::{Bounds, ColorScheme, Role},
    },
    platform::{text::wide, window::ViewHost},
};

/// The engine takes the keyboard in two steps. Longer than this, the second one will never come.
const SECOND_STEP: Duration = Duration::from_millis(500);

pub struct View {
    pub(super) controller: ICoreWebView2Controller,
    view: ICoreWebView2,
    finder: Option<Finder>,
    forms: Rc<Forms>,
    host: ViewHost,
    /// When the engine was last asked to take the keyboard.
    asked: Cell<Option<Instant>>,
}

impl View {
    /// Creates a view inside `host`, then calls `created`.
    pub fn create(
        environment: &Environment,
        host: ViewHost,
        role: Role,
        scale: Option<f64>,
        client: Rc<dyn ViewClient>,
        created: impl FnOnce(Result<View>) + 'static,
    ) -> Result<()> {
        let environment = environment.0.clone();
        let window = host.hwnd();
        // SAFETY: the profile name is copied by the call.
        let options = unsafe {
            let options = environment
                .cast::<ICoreWebView2Environment10>()?
                .CreateCoreWebView2ControllerOptions()?;
            options.SetProfileName(PCWSTR(wide(role.profile()).as_ptr()))?;
            options
        };
        let raw = environment.clone();
        let handler = CreateCoreWebView2ControllerCompletedHandler::create(Box::new(
            move |status, controller| {
                let view = status.and_then(|()| {
                    let controller = controller.ok_or(windows::core::Error::empty())?;
                    // SAFETY: called on the main thread with a live controller.
                    unsafe { Self::set_up(&raw, controller, host, role, scale, &client) }
                });
                created(view);
                Ok(())
            },
        ));
        // SAFETY: the parent window lives as long as `host`, owned by the handler, then by the view.
        unsafe {
            environment
                .cast::<ICoreWebView2Environment10>()?
                .CreateCoreWebView2ControllerWithOptions(window, &options, &handler)
        }
    }

    unsafe fn set_up(
        environment: &ICoreWebView2Environment,
        controller: ICoreWebView2Controller,
        host: ViewHost,
        role: Role,
        scale: Option<f64>,
        client: &Rc<dyn ViewClient>,
    ) -> Result<Self> {
        // SAFETY: plain calls on live objects.
        unsafe {
            let view = controller.CoreWebView2()?;
            let is_page = matches!(role, Role::Page { .. });
            let settings: ICoreWebView2Settings9 = view.Settings()?.cast()?;
            settings.SetIsBuiltInErrorPageEnabled(false)?;
            settings.SetAreHostObjectsAllowed(false)?;
            settings.SetAreDefaultScriptDialogsEnabled(false)?;
            settings.SetIsWebMessageEnabled(!is_page && !matches!(role, Role::Extension))?;
            settings.SetAreBrowserAcceleratorKeysEnabled(false)?;
            settings.SetIsPasswordAutosaveEnabled(false)?;
            settings.SetIsGeneralAutofillEnabled(false)?;
            // SmartScreen sends the visited addresses to Microsoft.
            settings.SetIsReputationCheckingRequired(false)?;
            if let Some(scale) = scale {
                let controller: ICoreWebView2Controller3 = controller.cast()?;
                controller.SetShouldDetectMonitorScaleChanges(false)?;
                controller.SetRasterizationScale(scale)?;
            }
            let forms = listeners::listen(&controller, &view, client)?;
            if let Some(door) = host.door() {
                keys::listen_at_the_door(door, client);
            }
            let mut finder = None;
            match role {
                Role::Interface(source) => {
                    settings.SetIsZoomControlEnabled(false)?;
                    settings.SetIsPinchZoomEnabled(false)?;
                    settings.SetIsSwipeNavigationEnabled(false)?;
                    settings.SetIsStatusBarEnabled(false)?;
                    controller
                        .cast::<ICoreWebView2Controller2>()?
                        .SetDefaultBackgroundColor(COREWEBVIEW2_COLOR {
                            A: 0,
                            R: 0,
                            G: 0,
                            B: 0,
                        })?;
                    content::serve(environment, &view, content::interface(source))?;
                }
                Role::Page {
                    is_proxied,
                    answers,
                } => {
                    super::dialogs::quiet_frames(&view)?;
                    if is_proxied {
                        super::shares::refuse(environment, &view)?;
                    }
                    if let Some(answers) = answers {
                        content::serve(environment, &view, answers)?;
                    }
                    super::outgoing::listen(environment, &view, client, &forms)?;
                    finder = Finder::new(environment, &view, client).ok();
                }
                Role::Blocker | Role::Extension => {}
            }
            Ok(Self {
                controller,
                view,
                finder,
                forms,
                host,
                asked: Cell::default(),
            })
        }
    }

    pub(super) fn raw(&self) -> &ICoreWebView2 {
        &self.view
    }

    pub fn navigate(&self, url: &str) -> Result<()> {
        let url = wide(url);
        // SAFETY: `url` is zero-terminated and copied by the call.
        unsafe { self.view.Navigate(PCWSTR(url.as_ptr())) }
    }

    /// Opens an address in a view that has no page yet, or the one of an address chosen by the user. When it
    /// `is_foreign`, the visit comes from the empty page of the view, which belongs to no site: the engine
    /// treats it like the link of another site.
    pub fn open(&self, url: &str, is_foreign: bool) -> Result<()> {
        if !is_foreign {
            return self.navigate(url);
        }
        let expression = format!("location.replace({})", json!(url));
        // Without the press of the user, a script would seem to have chosen the address.
        let press = json!({ "expression": expression, "userGesture": true });
        call(&self.view, "Runtime.evaluate", &press, drop);
        Ok(())
    }

    pub fn url(&self) -> Option<String> {
        text!(self.view, Source).ok()
    }

    /// The page that can ask for a password, even being opened: the engine then already shows an empty page of its site.
    pub fn asking_pages(&self) -> Vec<String> {
        self.url().into_iter().collect()
    }

    pub fn back(&self) {
        // SAFETY: plain call on a live object, as in the methods below.
        let _ = unsafe { self.view.GoBack() };
    }

    pub fn forward(&self) {
        // SAFETY: see `back`.
        let _ = unsafe { self.view.GoForward() };
    }

    pub fn reload(&self) {
        self.forms.expect_reload();
        // SAFETY: see `back`.
        let _ = unsafe { self.view.Reload() };
    }

    pub fn stop(&self) {
        // SAFETY: see `back`.
        let _ = unsafe { self.view.Stop() };
    }

    /// Lets the page ask for a confirmation. If it agrees, `ViewEvent::CloseRequested` follows.
    pub fn ask_to_close(&self) -> Result<()> {
        // SAFETY: see `back`.
        unsafe {
            self.view
                .CallDevToolsProtocolMethod(w!("Page.close"), w!("{}"), None)
        }
    }

    /// A page can replace this function, and then only believes that it still fills the screen.
    pub fn exit_fullscreen(&self) {
        // SAFETY: see `back`.
        let _ = unsafe {
            self.view
                .ExecuteScript(w!("document.exitFullscreen().catch(() => {})"), None)
        };
    }

    pub fn set_muted(&self, muted: bool) {
        // SAFETY: see `back`.
        let _ = unsafe {
            self.view
                .cast::<ICoreWebView2_8>()
                .and_then(|v| v.SetIsMuted(muted))
        };
    }

    /// Each request of the page then waits for an answer to `ViewEvent::Outgoing`.
    pub fn hold_requests(&self, is_held: bool) -> Result<()> {
        super::outgoing::hold(&self.view, is_held)
    }

    pub fn set_zoom(&self, factor: f64) {
        // SAFETY: see `back`.
        let _ = unsafe { self.controller.SetZoomFactor(factor) };
    }

    pub fn finder(&self) -> Option<&Finder> {
        self.finder.as_ref()
    }

    pub fn print(&self) {
        // SAFETY: see `back`.
        let _ = unsafe {
            self.view
                .cast::<ICoreWebView2_16>()
                .and_then(|v| v.ShowPrintUI(COREWEBVIEW2_PRINT_DIALOG_KIND_BROWSER))
        };
    }

    pub fn open_dev_tools(&self) {
        // SAFETY: see `back`.
        let _ = unsafe { self.view.OpenDevToolsWindow() };
    }

    pub fn post(&self, json: &str) {
        let json = wide(json);
        // SAFETY: `json` is zero-terminated and copied by the call.
        let _ = unsafe { self.view.PostWebMessageAsJson(PCWSTR(json.as_ptr())) };
    }

    /// Sends bytes next to a message, without turning them into text.
    pub fn post_bytes(&self, bytes: &[u8], json: &str) -> Result<()> {
        let json = wide(json);
        let mut start = ptr::null_mut();
        // SAFETY: the buffer has the size of `bytes`, and nobody else knows it before it is posted.
        unsafe {
            let environment = self.view.cast::<ICoreWebView2_2>()?.Environment()?;
            let environment: ICoreWebView2Environment12 = environment.cast()?;
            let buffer = environment.CreateSharedBuffer(bytes.len() as u64)?;
            buffer.Buffer(&mut start)?;
            ptr::copy_nonoverlapping(bytes.as_ptr(), start, bytes.len());
            self.view
                .cast::<ICoreWebView2_17>()?
                .PostSharedBufferToScript(
                    &buffer,
                    COREWEBVIEW2_SHARED_BUFFER_ACCESS_READ_ONLY,
                    PCWSTR(json.as_ptr()),
                )?;
            buffer.Close()
        }
    }

    pub fn set_bounds(&self, bounds: Bounds) {
        self.host
            .set_bounds(bounds.x, bounds.y, bounds.width, bounds.height);
        self.host
            .cut_corners(bounds.width, bounds.height, bounds.corners);
        let area = RECT {
            left: 0,
            top: 0,
            right: bounds.width,
            bottom: bounds.height,
        };
        // SAFETY: see `back`.
        let _ = unsafe { self.controller.SetBounds(area) };
    }

    pub fn set_visible(&self, visible: bool) {
        self.host.set_visible(visible);
        self.set_drawn(visible);
    }

    /// Without it, the view keeps its place but the engine draws nothing.
    pub fn set_drawn(&self, drawn: bool) {
        // SAFETY: see `back`.
        let _ = unsafe { self.controller.SetIsVisible(drawn) };
    }

    /// Moves the view above the other ones.
    pub fn raise(&self) {
        self.host.raise();
    }

    /// An unreachable view leaves the mouse to the views below it.
    pub fn set_reachable(&self, reachable: bool) {
        self.host.set_enabled(reachable);
    }

    pub fn focus(&self) {
        // Windows refuses the keyboard to an unreachable view: it would stay in the page.
        self.set_reachable(true);
        // Asked again, even between its two steps, the engine would lose what is typed meanwhile.
        let is_recent = |asked: Instant| asked.elapsed() < SECOND_STEP;
        let is_coming = self.asked.get().is_some_and(is_recent) && self.host.is_between();
        if self.has_keyboard() || is_coming {
            return;
        }
        self.asked.set(Some(Instant::now()));
        crate::timeline::mark("a view is given the keyboard");
        // SAFETY: see `back`.
        let _ = unsafe {
            self.controller
                .MoveFocus(COREWEBVIEW2_MOVE_FOCUS_REASON_PROGRAMMATIC)
        };
    }

    /// The keyboard is between its two steps to this page, and the user no longer wants it there. The page is then unreachable,
    /// for the mouse too: Windows refuses it the second step.
    pub fn refuse_late_keyboard(&self) -> bool {
        // The shortcut itself may have done it already.
        let is_late = self.host.is_between() || !self.host.is_enabled();
        if is_late {
            self.set_reachable(false);
        }
        is_late
    }

    /// The view receives what is typed.
    pub fn has_keyboard(&self) -> bool {
        self.host.has_keyboard()
    }

    /// Must be called when the main window moves, so that menus and lists open at the right place.
    pub fn window_moved(&self) {
        // SAFETY: see `back`.
        let _ = unsafe { self.controller.NotifyParentWindowPositionChanged() };
    }

    /// Applies to every view of the same profile.
    pub fn set_color_scheme(&self, scheme: ColorScheme) {
        let scheme = match scheme {
            ColorScheme::System => COREWEBVIEW2_PREFERRED_COLOR_SCHEME_AUTO,
            ColorScheme::Light => COREWEBVIEW2_PREFERRED_COLOR_SCHEME_LIGHT,
            ColorScheme::Dark => COREWEBVIEW2_PREFERRED_COLOR_SCHEME_DARK,
        };
        // SAFETY: see `back`.
        let _ = unsafe {
            self.view
                .cast::<ICoreWebView2_13>()
                .and_then(|view| view.Profile())
                .and_then(|profile| profile.SetPreferredColorScheme(scheme))
        };
    }

    /// Loads an unpacked extension in the profile of this view, then calls `done` with its id.
    pub fn add_extension(
        &self,
        folder: &std::path::Path,
        done: impl FnOnce(Result<String>) + 'static,
    ) -> Result<()> {
        let folder = wide(&folder.to_string_lossy());
        let handler = ProfileAddBrowserExtensionCompletedHandler::create(Box::new(
            move |status, extension| {
                done(
                    status
                        .and_then(|()| text!(extension.ok_or(windows::core::Error::empty())?, Id)),
                );
                Ok(())
            },
        ));
        // SAFETY: `folder` is zero-terminated and copied by the call.
        unsafe {
            self.view
                .cast::<ICoreWebView2_13>()?
                .Profile()?
                .cast::<ICoreWebView2Profile7>()?
                .AddBrowserExtension(PCWSTR(folder.as_ptr()), &handler)
        }
    }

    /// Process running the engine, shared by every view.
    pub fn engine_process(&self) -> Option<u32> {
        value!(self.view, BrowserProcessId).ok()
    }
}

impl Drop for View {
    fn drop(&mut self) {
        // SAFETY: the controller is closed once, before its parent window is destroyed.
        let _ = unsafe { self.controller.Close() };
    }
}
