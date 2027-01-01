//! What the engine can do to use less memory for a page that is not shown.

use base64::{Engine, prelude::BASE64_STANDARD};
use serde_json::{Value, json};
use webview2_com::{
    AddScriptToExecuteOnDocumentCreatedCompletedHandler, ContentLoadingEventHandler,
    Microsoft::Web::WebView2::Win32::*, TrySuspendCompletedHandler,
};
use windows::core::{Interface, PCWSTR, Result};

use super::{protocol::call, view::View};
use crate::{
    engine::view::{SCROLL_SCRIPT, STORAGE_SCRIPT, Visit, Visits},
    platform::text::wide,
};

/// Command that stops the scripts of a page, or lets them run again.
const SCRIPTS_SWITCH: &str = "Emulation.setScriptExecutionDisabled";

impl View {
    /// Asks the engine to keep as little memory as it can for this page, or as much as it wants.
    pub fn set_light(&self, is_light: bool) {
        let level = if is_light {
            COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_LOW
        } else {
            COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_NORMAL
        };
        // SAFETY: plain call on a live object.
        let _ = unsafe {
            self.raw()
                .cast::<ICoreWebView2_19>()
                .and_then(|view| view.SetMemoryUsageTargetLevel(level))
        };
    }

    /// Stops the scripts of a hidden page. `done` receives false if the engine refused, because the page
    /// is in use. Showing the page is enough to start it again.
    pub fn suspend(&self, done: impl FnOnce(bool) + 'static) -> Result<()> {
        let handler = TrySuspendCompletedHandler::create(Box::new(move |status, is_suspended| {
            done(status.is_ok() && is_suspended);
            Ok(())
        }));
        // SAFETY: plain call on a live object.
        unsafe { self.raw().cast::<ICoreWebView2_3>()?.TrySuspend(&handler) }
    }

    pub fn resume(&self) {
        // SAFETY: plain call on a live object.
        let _ = unsafe {
            self.raw()
                .cast::<ICoreWebView2_3>()
                .and_then(|view| view.Resume())
        };
    }

    /// Pages that this view can go back and forward to, with the current one.
    pub fn visits(&self, done: impl FnOnce(Option<Visits>) + 'static) {
        call(
            self.raw(),
            "Page.getNavigationHistory",
            &json!({}),
            |history| {
                let current = history["currentIndex"].as_u64();
                let entries = history["entries"].as_array();
                let text = |value: &Value| value.as_str().unwrap_or_default().to_owned();
                done(entries.zip(current).map(|(entries, current)| {
                    Visits {
                        pages: entries
                            .iter()
                            .map(|entry| Visit {
                                address: text(&entry["url"]),
                                title: text(&entry["title"]),
                            })
                            .collect(),
                        current: current as usize,
                    }
                }));
            },
        );
    }

    /// Goes to a page that the view knows, `step` pages away from the current one.
    pub fn go(&self, step: isize) {
        let page = self.raw().clone();
        call(
            self.raw(),
            "Page.getNavigationHistory",
            &json!({}),
            move |history| {
                let current = history["currentIndex"].as_u64().unwrap_or_default() as usize;
                let wanted = current.checked_add_signed(step);
                if let Some(entry) = wanted.and_then(|wanted| history["entries"].get(wanted)) {
                    let entry = json!({ "entryId": entry["id"] });
                    call(&page, "Page.navigateToHistoryEntry", &entry, |_| {});
                }
            },
        );
    }

    /// Opens a page whose view was closed, and first gives back to its site what it kept for this tab only.
    /// `storage` is a list of names and values, in JSON.
    pub fn open_again(&self, url: &str, storage: &str) -> Result<()> {
        let script = wide(&format!("({STORAGE_SCRIPT})({}, {storage})", json!(url)));
        let (view, url) = (self.raw().clone(), wide(url));
        let ready = AddScriptToExecuteOnDocumentCreatedCompletedHandler::create(Box::new(
            move |_, script| {
                let (page, script) = (view.clone(), wide(&script));
                // The next pages must not receive it.
                let done = ContentLoadingEventHandler::create(Box::new(move |_, args| {
                    let Some(args) = args else { return Ok(()) };
                    if !flag!(args, IsErrorPage)? {
                        // SAFETY: `script` is zero-terminated and copied by the call.
                        unsafe {
                            page.RemoveScriptToExecuteOnDocumentCreated(PCWSTR(script.as_ptr()))?;
                        }
                    }
                    Ok(())
                }));
                // SAFETY: plain calls on a live object, with zero-terminated texts that they copy.
                unsafe {
                    view.add_ContentLoading(&done, &mut 0)?;
                    view.Navigate(PCWSTR(url.as_ptr()))
                }
            },
        ));
        // SAFETY: `script` is zero-terminated and copied by the call.
        unsafe {
            self.raw()
                .AddScriptToExecuteOnDocumentCreated(PCWSTR(script.as_ptr()), &ready)
        }
    }

    /// Takes a picture of a page that is not shown. The engine only draws it if it believes the contrary. The
    /// scripts are stopped meanwhile: they would start a film, or mark a message as read. At the end, the page
    /// is not drawn any more. With `is_shown`, the page is on the screen and stays as it is.
    pub fn picture(&self, is_shown: bool, done: impl FnOnce(Option<Vec<u8>>) + 'static) {
        let (controller, page) = (self.controller.clone(), self.raw().clone());
        // SAFETY: plain call on a live object.
        let draw = move |is_drawn: bool| unsafe {
            let _ = controller.SetIsVisible(is_drawn);
        };
        let parameters = json!({ "format": "jpeg", "quality": 80, "optimizeForSpeed": true });
        let decoded = |answer: &Value| {
            let data = answer["data"].as_str()?;
            BASE64_STANDARD.decode(data).ok()
        };
        if is_shown {
            return call(
                &page,
                "Page.captureScreenshot",
                &parameters,
                move |answer| {
                    done(decoded(&answer));
                },
            );
        }
        call(
            self.raw(),
            SCRIPTS_SWITCH,
            &json!({ "value": true }),
            move |_| {
                draw(true);
                call(
                    &page.clone(),
                    "Page.captureScreenshot",
                    &parameters,
                    move |answer| {
                        draw(false);
                        call(
                            &page,
                            SCRIPTS_SWITCH,
                            &json!({ "value": false }),
                            move |_| {
                                done(decoded(&answer));
                            },
                        );
                    },
                );
            },
        );
    }

    /// The user comes back while the picture is being taken.
    pub fn run_scripts(&self) {
        call(
            self.raw(),
            SCRIPTS_SWITCH,
            &json!({ "value": false }),
            |_| {},
        );
    }

    /// Puts a page back where the user left it, as soon as it is long enough. `done` is called once it is drawn.
    pub fn scroll_to(&self, x: f64, y: f64, done: impl FnOnce() + 'static) {
        let expression = format!("({SCROLL_SCRIPT})({x}, {y})");
        let parameters = json!({ "expression": expression, "awaitPromise": true });
        call(self.raw(), "Runtime.evaluate", &parameters, |_| done());
    }
}
