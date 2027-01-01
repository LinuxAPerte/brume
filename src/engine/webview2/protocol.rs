//! The commands of the developer tools, which the engine takes as text.

use serde_json::Value;
use webview2_com::{
    CallDevToolsProtocolMethodCompletedHandler,
    Microsoft::Web::WebView2::Win32::{
        ICoreWebView2, ICoreWebView2_11, ICoreWebView2CallDevToolsProtocolMethodCompletedHandler,
    },
};
use windows::core::{HSTRING, Interface, Result};

/// Calls the engine, then `done` with its answer, or with `null` after an error.
pub(super) fn call(
    page: &ICoreWebView2,
    method: &str,
    parameters: &Value,
    done: impl FnOnce(Value) + 'static,
) {
    let (method, parameters) = (HSTRING::from(method), HSTRING::from(parameters.to_string()));
    // SAFETY: the texts are copied by the call. Without a page, nothing answers, and there is nobody left to tell.
    let _ = unsafe { page.CallDevToolsProtocolMethod(&method, &parameters, &answer(done)) };
}

/// The same for something else that the page was attached to, such as a worker.
pub(super) fn call_attached(
    page: &ICoreWebView2,
    session: &str,
    method: &str,
    parameters: &Value,
    done: impl FnOnce(Value) + 'static,
) -> Result<()> {
    let [session, method, parameters] =
        [session, method, &parameters.to_string()].map(HSTRING::from);
    let page = page.cast::<ICoreWebView2_11>()?;
    // SAFETY: as above.
    unsafe {
        page.CallDevToolsProtocolMethodForSession(&session, &method, &parameters, &answer(done))
    }
}

fn answer(
    done: impl FnOnce(Value) + 'static,
) -> ICoreWebView2CallDevToolsProtocolMethodCompletedHandler {
    CallDevToolsProtocolMethodCompletedHandler::create(Box::new(move |status, json| {
        let answer = status.ok().and_then(|()| serde_json::from_str(&json).ok());
        done(answer.unwrap_or_default());
        Ok(())
    }))
}
