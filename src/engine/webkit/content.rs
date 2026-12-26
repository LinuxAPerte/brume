//! Serves the files of the interface from memory, on an address no page can reach: only the context of
//! the interface knows this scheme.

use gtk::{gio, glib};

use crate::engine::content::{Content, POLICY, Source};

const SCHEME: &str = "brume";
pub const ORIGIN: &str = "brume://interface";

/// Gives the interface the functions that it calls to talk to the browser.
pub(super) const BRIDGE: &str = include_str!("bridge.js");
/// Name of the handler that `bridge.js` writes to.
pub(super) const HANDLER: &str = "brume";

/// Answers every request of `context` with `source`, which receives the path and what follows `?`.
pub(super) fn serve(context: &webkit::WebContext, source: Source) {
    context.register_uri_scheme(SCHEME, move |request| {
        let address = request.uri().unwrap_or_default();
        let content = address
            .strip_prefix(ORIGIN)
            .and_then(|path| source(path.split('#').next().unwrap_or_default()));
        match content {
            Some(content) => answer(request, content),
            None => request.finish_error(&mut glib::Error::new(
                gio::IOErrorEnum::NotFound,
                "this file does not exist",
            )),
        }
    });
    if let Some(security) = context.security_manager() {
        security.register_uri_scheme_as_secure(SCHEME);
    }
}

fn answer(request: &webkit::URISchemeRequest, Content { mime, body }: Content) {
    let length = body.len() as i64;
    let body = gio::MemoryInputStream::from_bytes(&glib::Bytes::from_owned(body));
    let response = webkit::URISchemeResponse::new(&body, length);
    response.set_content_type(mime.split(';').next().unwrap_or_default());
    let headers = soup::MessageHeaders::new(soup::MessageHeadersType::Response);
    for (name, value) in [
        // Without it, `nosniff` refuses the style sheets.
        ("Content-Type", mime),
        ("Cache-Control", "no-store"),
        ("X-Content-Type-Options", "nosniff"),
        ("Content-Security-Policy", POLICY),
    ] {
        headers.append(name, value);
    }
    response.set_http_headers(headers);
    request.finish_with_response(&response);
}
