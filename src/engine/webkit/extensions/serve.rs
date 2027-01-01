//! The files of an extension, at their address of Chrome, and the hidden view of its background code.

use std::rc::Rc;

use gtk::{gio, glib};
use serde_json::Value;
use webkit::prelude::*;

use super::{
    super::{create, environment::Environment, views::Page},
    Extension, SCHEME,
    hub::Speaker,
    of_address, own,
    sites::is_like,
    texts, with_id,
};
use crate::extensions::package::inside;

const PAGE: &str = "_generated_background_page.html";
/// What Chrome applies to the pages of an extension that chooses nothing: no script from elsewhere.
const POLICY: &str = "script-src 'self' 'wasm-unsafe-eval'; object-src 'self';";

impl Extension {
    /// Starts its background code, once.
    pub(super) fn start(self: &Rc<Self>, environment: &Environment) {
        self.background.get_or_init(|| {
            let page = self.page()?;
            let context = webkit::WebContext::new();
            let id = self.id.clone();
            context.register_uri_scheme(SCHEME, move |request| {
                let address = request.uri().unwrap_or_default();
                let content = with_id(&id).and_then(|it| match it.path_of(&address)? {
                    PAGE => Some(page.clone().into_bytes()),
                    name => it.file(name),
                });
                answer(request, content, None);
            });
            if let Some(security) = context.security_manager() {
                security.register_uri_scheme_as_secure(SCHEME);
                security.register_uri_scheme_as_cors_enabled(SCHEME);
            }
            let web = create::background(environment, &context);
            if let Some(contents) = web.user_content_manager() {
                contents.add_script(&webkit::UserScript::new(
                    &self.chrome("background", &self.id),
                    webkit::UserContentInjectedFrames::TopFrame,
                    webkit::UserScriptInjectionTime::Start,
                    &[],
                    &[],
                ));
                contents.register_script_message_handler_with_reply(&self.id, None);
                let id = self.id.clone();
                contents.connect_script_message_with_reply_received(
                    Some(&self.id),
                    move |_, message, reply| {
                        let Some(extension) = with_id(&id) else {
                            return true;
                        };
                        extension.hub.receive(&Speaker::Background, message, reply);
                        // It opens nothing by itself.
                        extension.hub.opened.take();
                        if let Some(wanted) = extension.hub.wanted.take() {
                            extension.change_scripts(&wanted);
                        }
                        true
                    },
                );
            }
            // Its code reads the sites that it asked for, like in Chrome.
            if let Some(access) = &self.hub.access {
                let allowed: Vec<_> = access.allowed.iter().map(String::as_str).collect();
                web.set_cors_allowlist(&allowed);
            }
            let origin = self.address("");
            web.connect_decide_policy(move |_, decision, _| {
                let navigation = decision.downcast_ref::<webkit::NavigationPolicyDecision>();
                let action = navigation.and_then(|it| it.navigation_action());
                let address = action.and_then(|mut it| it.request()?.uri());
                let leaves = address.is_some_and(|address| !address.starts_with(&origin));
                if leaves {
                    decision.ignore();
                }
                leaves
            });
            let own = self.manifest.get("background")?.get("page");
            let own = own.and_then(Value::as_str).map_or(PAGE, inside);
            web.load_uri(&self.address(own));
            Some(web)
        });
        if self.background.get().is_some_and(Option::is_some) {
            self.hub.expect();
        }
    }

    pub(super) fn address(&self, name: &str) -> String {
        format!("{SCHEME}://{}/{name}", self.id)
    }

    /// Runs its worker, or the scripts of an older one, in a page.
    fn page(&self) -> Option<String> {
        let background = self.manifest.get("background")?;
        let is_module = background.get("type") == Some(&"module".into());
        let kind = if is_module { " type=module" } else { "" };
        let mut scripts = texts(background.get("scripts"));
        scripts.extend(
            background
                .get("service_worker")
                .and_then(Value::as_str)
                .map(str::to_owned),
        );
        let scripts = scripts.iter().map(|name| {
            let name = inside(name).replace('&', "&amp;").replace('"', "&quot;");
            format!("<script{kind} src=\"/{name}\"></script>")
        });
        Some(format!(
            "<!doctype html><meta charset=utf-8>{}",
            scripts.collect::<String>()
        ))
    }

    fn path_of<'a>(&self, address: &'a str) -> Option<&'a str> {
        let path = address.strip_prefix(&*self.address(""))?;
        path.split(['?', '#']).next()
    }

    fn policy(&self) -> String {
        let policy = self.manifest.get("content_security_policy");
        let policy = policy.and_then(|it| it.get("extension_pages")?.as_str());
        policy.unwrap_or(POLICY).to_owned()
    }

    /// What the extension lets the pages see.
    fn shared(&self, name: &str) -> Option<Vec<u8>> {
        let list = self.manifest.get("web_accessible_resources");
        let list = list.and_then(Value::as_array).into_iter().flatten();
        let mut patterns = list.flat_map(|entry| match entry.as_str() {
            Some(pattern) => vec![pattern.to_owned()],
            None => texts(entry.get("resources")),
        });
        let is_shared = patterns.any(|pattern| is_like(inside(&pattern), name));
        is_shared.then(|| self.file(name))?
    }
}

/// Lets the pages read what the extensions share with them, and each extension read all its files from its own pages.
pub(in super::super) fn share(context: &webkit::WebContext) {
    context.register_uri_scheme(SCHEME, |request| {
        let address = request.uri().unwrap_or_default();
        let (Some(extension), Some(web)) = (of_address(&address), request.web_view()) else {
            return answer(request, None, None);
        };
        let name = extension.path_of(&address).unwrap_or_default();
        if own::reader(&web).as_ref() == Some(&extension.id) {
            return answer(request, extension.file(name), Some(extension.policy()));
        }
        let has_extensions = Page::of(&web).is_some_and(|page| page.has_extensions.get());
        let shared = has_extensions.then(|| extension.shared(name)).flatten();
        answer(request, shared, None);
    });
    if let Some(security) = context.security_manager() {
        security.register_uri_scheme_as_secure(SCHEME);
        security.register_uri_scheme_as_cors_enabled(SCHEME);
    }
}

/// `policy` is for a page of the extension.
fn answer(request: &webkit::URISchemeRequest, content: Option<Vec<u8>>, policy: Option<String>) {
    let Some(content) = content else {
        let missing = gio::IOErrorEnum::NotFound;
        return request.finish_error(&mut glib::Error::new(missing, "this file does not exist"));
    };
    let path = request.path().unwrap_or_default();
    let mime = match path.rsplit_once('.').map(|(_, end)| end) {
        Some("html") => "text/html",
        Some("js" | "mjs") => "text/javascript",
        Some("css") => "text/css",
        Some("json") => "application/json",
        Some("svg") => "image/svg+xml",
        Some("png") => "image/png",
        Some("wasm") => "application/wasm",
        Some("txt") => "text/plain",
        _ => "application/octet-stream",
    };
    let length = content.len() as i64;
    let content = gio::MemoryInputStream::from_bytes(&glib::Bytes::from_owned(content));
    let response = webkit::URISchemeResponse::new(&content, length);
    response.set_content_type(mime);
    if let Some(policy) = policy {
        let headers = soup::MessageHeaders::new(soup::MessageHeadersType::Response);
        headers.append("Content-Security-Policy", &policy);
        response.set_http_headers(headers);
    }
    request.finish_with_response(&response);
}
