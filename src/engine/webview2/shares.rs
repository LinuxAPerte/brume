//! Network folders in Mullvad mode. Windows opens them itself, beside the proxy.

use webview2_com::{Microsoft::Web::WebView2::Win32::*, WebResourceRequestedEventHandler};
use windows::core::{Interface, Result, w};

use crate::engine::shares::is_share;

/// Refuses every file that is not on this computer, in a page or as a page.
pub(super) fn refuse(environment: &ICoreWebView2Environment, view: &ICoreWebView2) -> Result<()> {
    let environment = environment.clone();
    let handler = WebResourceRequestedEventHandler::create(Box::new(move |_, args| {
        let Some(args) = args else { return Ok(()) };
        // SAFETY: plain getters and setters on live objects.
        unsafe {
            if !is_share(&text!(args.Request()?, Uri)?) {
                return Ok(());
            }
            let refusal =
                environment.CreateWebResourceResponse(None, 403, w!("Refused"), w!(""))?;
            args.SetResponse(&refusal)
        }
    }));
    let mut token = 0;
    // SAFETY: the handler is kept alive by the view.
    unsafe {
        view.cast::<ICoreWebView2_22>()?
            .AddWebResourceRequestedFilterWithRequestSourceKinds(
                w!("file://*"),
                COREWEBVIEW2_WEB_RESOURCE_CONTEXT_ALL,
                COREWEBVIEW2_WEB_RESOURCE_REQUEST_SOURCE_KINDS_ALL,
            )?;
        view.add_WebResourceRequested(&handler, &mut token)
    }
}
