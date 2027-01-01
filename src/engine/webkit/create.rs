//! Creates the views of the engine, for the interface and for the pages.

use std::rc::Rc;

use gtk::{gdk, prelude::*};
use webkit::prelude::*;

use super::{content, environment::Environment, input};
use crate::{
    engine::{Failure, Navigation, ViewClient, ViewEvent, content::Source},
    platform::process,
};

pub(super) fn interface(source: Source, client: &Rc<dyn ViewClient>) -> webkit::WebView {
    let context = webkit::WebContext::new();
    content::serve(&context, source);
    let contents = webkit::UserContentManager::new();
    contents.add_script(&webkit::UserScript::new(
        content::BRIDGE,
        webkit::UserContentInjectedFrames::TopFrame,
        webkit::UserScriptInjectionTime::Start,
        &[],
        &[],
    ));
    contents.register_script_message_handler(content::HANDLER, None);
    let c = client.clone();
    contents.connect_script_message_received(Some(content::HANDLER), move |_, message| {
        c.event(ViewEvent::Message(message.to_str().into()));
    });
    let web = webkit::WebView::builder()
        .web_context(&context)
        .network_session(&webkit::NetworkSession::new_ephemeral())
        .user_content_manager(&contents)
        .settings(&settings(true))
        .build();
    web.set_background_color(&gdk::RGBA::TRANSPARENT);
    let c = client.clone();
    web.connect_decide_policy(move |_, decision, _| {
        let is_allowed = decision
            .downcast_ref::<webkit::NavigationPolicyDecision>()
            .is_none_or(|decision| {
                let address = decision
                    .navigation_action()
                    .and_then(|mut action| action.request())
                    .and_then(|request| request.uri());
                address.is_some_and(|address| {
                    c.allow_navigation(&Navigation {
                        id: 0,
                        url: address.into(),
                        redirected: false,
                        by_user: false,
                        sends_form: false,
                    })
                })
            });
        if !is_allowed {
            decision.ignore();
        }
        !is_allowed
    });
    // The interface has its own menu.
    web.connect_context_menu(|_, _, _| true);
    let c = client.clone();
    web.connect_web_process_terminated(move |_, _| c.event(ViewEvent::Failed(Failure::Page)));
    input::listen(&web, client);
    web
}

/// The view of a page. `opener` is the one that asks for a new window.
pub(super) fn page(environment: &Environment, opener: Option<&webkit::WebView>) -> webkit::WebView {
    let builder = webkit::WebView::builder()
        .user_content_manager(&webkit::UserContentManager::new())
        .settings(&settings(environment.is_proxied()));
    match opener {
        // Shares the context and the session of its opener.
        Some(opener) => builder.related_view(opener),
        None => builder
            .web_context(environment.context())
            .network_session(environment.session()),
    }
    .build()
}

/// The hidden view of the background code of an extension, for the trial of `extensions`.
pub(super) fn background(
    environment: &Environment,
    context: &webkit::WebContext,
) -> webkit::WebView {
    webkit::WebView::builder()
        .user_content_manager(&webkit::UserContentManager::new())
        .settings(&settings(environment.is_proxied()))
        .web_context(context)
        .network_session(environment.session())
        .build()
}

/// `is_closed` removes what could reach the network beside the proxy.
fn settings(is_closed: bool) -> webkit::Settings {
    let settings = webkit::Settings::new();
    settings.set_enable_developer_extras(true);
    settings.set_enable_write_console_messages_to_stdout(cfg!(debug_assertions));
    settings.set_enable_webrtc(!is_closed);
    leave_names_alone(&settings);
    // A page taken back from memory comes without the rules that hide the ads.
    settings.set_enable_page_cache(false);
    // Under Ubuntu 22.04, which has GTK 4.6, the engine stops when a page fills the screen, and Brume with it. The page
    // learns that it cannot.
    settings.set_enable_fullscreen(gtk::minor_version() >= 8);
    // Brume opens none of them without a click, but says so.
    settings.set_javascript_can_open_windows_automatically(true);
    if process::is_software() {
        settings.set_hardware_acceleration_policy(webkit::HardwareAccelerationPolicy::Never);
    }
    settings
}

/// A page can have a name looked for without opening it. The question would leave beside the proxy, and
/// the name can hold anything.
fn leave_names_alone(settings: &webkit::Settings) {
    let Some(features) = webkit::Settings::all_features() else {
        return;
    };
    for index in 0..features.length() {
        let feature = features.get(index);
        if let Some(feature) = &feature
            && feature.identifier().as_deref() == Some("LinkDNSPrefetch")
        {
            settings.set_feature_enabled(feature, false);
        }
    }
}
