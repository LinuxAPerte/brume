//! Writes a saved login in a page. The script runs in an isolated world of the main frame, and this world
//! disappears with the page: a page that opens meanwhile receives nothing.

use serde_json::{Value, json};
use webview2_com::CallDevToolsProtocolMethodCompletedHandler;
use windows::core::PCWSTR;

use super::view::View;
use crate::{
    engine::fill::{Filling, Outcome, SCRIPT},
    platform::text::wide,
};

impl View {
    /// Fills the form of the page, if it has exactly the origin of the login.
    pub fn fill(&self, filling: Filling, done: impl FnOnce(Outcome) + 'static) {
        let page = self.raw().clone();
        call(
            &page.clone(),
            "Page.getFrameTree",
            &json!({}),
            move |tree| {
                let frame = &tree["frameTree"]["frame"];
                if frame["securityOrigin"] != filling.origin {
                    return done(Outcome::OtherSite);
                }
                let world = json!({ "frameId": frame["id"], "worldName": "brume-fill" });
                call(
                    &page.clone(),
                    "Page.createIsolatedWorld",
                    &world,
                    move |world| {
                        let arguments = [
                            filling.origin.as_str(),
                            &filling.username,
                            filling.password.text(),
                        ];
                        let run = json!({
                            "functionDeclaration": SCRIPT,
                            "executionContextId": world["executionContextId"],
                            "arguments": arguments.map(|value| json!({ "value": value })),
                            "returnByValue": true,
                        });
                        call(&page, "Runtime.callFunctionOn", &run, move |answer| {
                            done(Outcome::read(&answer["result"]["value"]));
                        });
                    },
                );
            },
        );
    }
}

/// Calls the engine, then `done` with its answer, or with `null` after an error.
pub(super) fn call(
    page: &webview2_com::Microsoft::Web::WebView2::Win32::ICoreWebView2,
    method: &str,
    parameters: &Value,
    done: impl FnOnce(Value) + 'static,
) {
    let (method, parameters) = (wide(method), wide(&parameters.to_string()));
    let handler =
        CallDevToolsProtocolMethodCompletedHandler::create(Box::new(move |status, json| {
            let answer = status.ok().and_then(|()| serde_json::from_str(&json).ok());
            done(answer.unwrap_or_default());
            Ok(())
        }));
    // SAFETY: the texts are zero-terminated and copied by the call. Without a page, nothing answers, and
    // there is nobody left to tell.
    let _ = unsafe {
        page.CallDevToolsProtocolMethod(
            PCWSTR(method.as_ptr()),
            PCWSTR(parameters.as_ptr()),
            &handler,
        )
    };
}
