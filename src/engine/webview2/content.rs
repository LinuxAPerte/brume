//! Serves the files of the interface from memory, on an address no page can reach.

use webview2_com::{
    Microsoft::Web::WebView2::Win32::{
        COREWEBVIEW2_WEB_RESOURCE_CONTEXT_ALL, COREWEBVIEW2_WEB_RESOURCE_REQUEST_SOURCE_KINDS_ALL,
        ICoreWebView2, ICoreWebView2_22, ICoreWebView2Environment,
    },
    WebResourceRequestedEventHandler,
};
use windows::{
    Win32::{System::Com::IStream, UI::Shell::SHCreateMemStream},
    core::{Interface, PCWSTR, Result, w},
};

use crate::{
    engine::content::{Answers, Content, POLICY, Source},
    platform::text::wide,
};

/// `.invalid` is reserved and never resolves, so a request that is not served here goes nowhere.
pub const ORIGIN: &str = "https://brume.invalid";
/// Host of `ORIGIN`. The engine must never look for it on the network.
pub(super) const HOST: &str = "brume.invalid";

/// Answers every request of the interface with `source`, which receives the path and what follows `?`.
pub(super) fn interface(source: Source) -> Answers {
    Answers {
        policy: POLICY,
        source: Box::new(move |uri| {
            let path = uri.strip_prefix(ORIGIN)?;
            source(path.split('#').next().unwrap_or_default())
        }),
    }
}

/// Answers every request of `view`: none of them goes further.
pub(super) fn serve(
    environment: &ICoreWebView2Environment,
    view: &ICoreWebView2,
    Answers { policy, source }: Answers,
) -> Result<()> {
    let environment = environment.clone();
    let handler = WebResourceRequestedEventHandler::create(Box::new(move |_, args| {
        let Some(args) = args else { return Ok(()) };
        // SAFETY: plain getters and setters on live objects.
        unsafe {
            let uri = text!(args.Request()?, Uri)?;
            let response = match source(&uri) {
                Some(Content { mime, body }) => {
                    let stream: Option<IStream> = SHCreateMemStream(Some(&body));
                    let headers = wide(&format!(
                        "Content-Type: {mime}\r\nCache-Control: no-store\r\n\
                         X-Content-Type-Options: nosniff\r\nContent-Security-Policy: {policy}"
                    ));
                    environment.CreateWebResourceResponse(
                        stream.as_ref(),
                        200,
                        w!("OK"),
                        PCWSTR(headers.as_ptr()),
                    )?
                }
                None => {
                    environment.CreateWebResourceResponse(None, 404, w!("Not Found"), w!(""))?
                }
            };
            args.SetResponse(&response)
        }
    }));
    let mut token = 0;
    // SAFETY: the handler is kept alive by the view.
    unsafe {
        view.cast::<ICoreWebView2_22>()?
            .AddWebResourceRequestedFilterWithRequestSourceKinds(
                w!("*"),
                COREWEBVIEW2_WEB_RESOURCE_CONTEXT_ALL,
                COREWEBVIEW2_WEB_RESOURCE_REQUEST_SOURCE_KINDS_ALL,
            )?;
        view.add_WebResourceRequested(&handler, &mut token)
    }
}
