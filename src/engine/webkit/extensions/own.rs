//! The pages of an extension itself: its small window, and its options in a tab. They have the whole `chrome` of their
//! background code, and only they can read all its files.

use std::{cell::RefCell, rc::Rc};

use gtk::{gio, glib, prelude::*};
use serde_json::json;
use webkit::prelude::*;

use super::{
    super::{
        create, environment::Environment, input, requests::NewWindowRequest, view::View,
        views::Page,
    },
    Extension,
    hub::{Speaker, WINDOW, is_of, may_open, own_place},
    of_address, with_id,
};
use crate::{
    engine::{Navigation, ViewClient, ViewEvent},
    extensions::adapt::PRESS,
    platform::{Error, Result},
};

/// The size that the content of the small window asks for, as soon as it is not `former` any more.
const MEASURE: &str = r#"const { body, documentElement: root } = document;
const measure = () => {
  const { width, height } = root.style;
  Object.assign(root.style, { width: "fit-content", height: "fit-content" });
  const box = root.getBoundingClientRect();
  Object.assign(root.style, { width, height });
  return JSON.stringify([Math.ceil(box.width), Math.ceil(box.height)]);
};
if (!body) return null;
if (!former) return measure();
return new Promise((done) => {
  const watch = new ResizeObserver(() => {
    const size = measure();
    if (size === former) return;
    watch.disconnect();
    done(size);
  });
  watch.observe(body);
});"#;

thread_local! {
    /// The small window, and its extension. There is one at most.
    static SMALL: RefCell<Option<(glib::WeakRef<webkit::WebView>, String)>> =
        const { RefCell::new(None) };
}

/// What makes a page of the extension out of the page of a tab.
pub struct Own {
    pub id: String,
    script: webkit::UserScript,
    listener: glib::SignalHandlerId,
}

impl Extension {
    fn door(&self) -> String {
        format!("own{}", self.id)
    }

    /// Only in the page itself, and only at the address of the extension.
    fn own_script(&self, place: String) -> webkit::UserScript {
        let secret = self.hub.prove(place);
        let chrome = self.chrome("own", &self.door());
        webkit::UserScript::new(
            &format!("globalThis.brumeProof = '{secret}';{chrome}"),
            webkit::UserContentInjectedFrames::TopFrame,
            webkit::UserScriptInjectionTime::Start,
            &[&format!("{}*", self.address(""))],
            &[],
        )
    }

    fn hear(
        &self,
        contents: &webkit::UserContentManager,
        speaker: impl Fn() -> Option<Speaker> + 'static,
        client: Rc<dyn ViewClient>,
    ) -> glib::SignalHandlerId {
        contents.register_script_message_handler_with_reply(&self.door(), None);
        let hub = self.hub.clone();
        contents.connect_script_message_with_reply_received(
            Some(&self.door()),
            move |_, message, reply| {
                if let Some(speaker) = speaker() {
                    hub.receive(&speaker, message, reply);
                }
                if let Some(address) = hub.opened.take() {
                    client.event(ViewEvent::NewWindow(NewWindowRequest::asked(address)));
                }
                true
            },
        )
    }
}

/// The browser itself opens this address in the page. A site cannot send a page to one of an extension.
pub(in super::super) fn prepare(page: &Rc<Page>, address: &str) {
    let extension = of_address(address).filter(|_| page.has_extensions.get());
    let is_ready = (page.own.borrow().as_ref())
        .is_some_and(|own| extension.as_ref().is_some_and(|it| it.id == own.id));
    let (Some(extension), Some(contents), false) = (extension, page.contents(), is_ready) else {
        return;
    };
    leave(page, None);
    let script = extension.own_script(own_place(page.id));
    contents.add_script(&script);
    let speaker = Rc::downgrade(page);
    let speaker = move || speaker.upgrade().map(Speaker::Own);
    let listener = extension.hear(&contents, speaker, page.client.clone());
    *page.own.borrow_mut() = Some(Own {
        id: extension.id.clone(),
        script,
        listener,
    });
}

/// `id` is the only extension to forget, or `None` for any.
pub(super) fn leave(page: &Page, id: Option<&str>) {
    let is_wanted = |own: &mut Own| id.is_none_or(|id| own.id == id);
    let own = page.own.borrow_mut().take_if(is_wanted);
    if let (Some(own), Some(contents)) = (own, page.contents()) {
        contents.remove_script(&own.script);
        contents.disconnect(own.listener);
        contents.unregister_script_message_handler(&format!("own{}", own.id), None);
        if let Some(extension) = with_id(&own.id) {
            extension.hub.leave(&own_place(page.id));
        }
    }
}

pub(super) fn leave_elsewhere(page: &Page) {
    let address = page.address();
    let is_left = |own: &Own| !is_of(&own.id, &address);
    if page.own.borrow().as_ref().is_some_and(is_left) {
        leave(page, None);
    }
}

/// Whether a page of an extension goes to another one of the same.
pub(in super::super) fn stays(page: &Page, address: &str) -> bool {
    let own = page.own.borrow();
    own.as_ref()
        .is_some_and(|own| is_of(&own.id, address) && is_of(&own.id, &page.address()))
}

/// The extension whose files this view can all read.
pub(super) fn reader(web: &webkit::WebView) -> Option<String> {
    let of_window = SMALL.with_borrow(|small| {
        let small = small.as_ref()?;
        (small.0.upgrade().as_ref() == Some(web)).then(|| small.1.clone())
    });
    of_window.or_else(|| Some(Page::of(web)?.own.borrow().as_ref()?.id.clone()))
}

pub(in super::super) fn close_window() {
    if let Some((_, id)) = SMALL.take()
        && let Some(extension) = with_id(&id)
    {
        extension.hub.leave(WINDOW);
    }
}

/// The small window of the extension of this address. It opens nothing else.
pub fn open_window(
    environment: &Environment,
    client: &Rc<dyn ViewClient>,
    address: &str,
) -> Option<webkit::WebView> {
    let extension = of_address(address)?;
    let web = create::page(environment, None);
    close_window();
    SMALL.set(Some((web.downgrade(), extension.id.clone())));
    let contents = web.user_content_manager()?;
    contents.add_script(&extension.own_script(WINDOW.to_owned()));
    let speaker = web.downgrade();
    let speaker = move || Some(Speaker::Window(speaker.upgrade()?.uri()?.into()));
    extension.hear(&contents, speaker, client.clone());
    let (c, id) = (client.clone(), extension.id.clone());
    web.connect_decide_policy(move |_, decision, kind| {
        let Some(decision) = decision.downcast_ref::<webkit::NavigationPolicyDecision>() else {
            return false;
        };
        // `create` tells it.
        if kind == webkit::PolicyDecisionType::NewWindowAction {
            return false;
        }
        let address = decision
            .navigation_action()
            .and_then(|mut action| action.request()?.uri());
        // The application opens a site in a tab.
        let is_allowed = address.is_some_and(|address| {
            may_open(&id, &address)
                && c.allow_navigation(&Navigation {
                    id: 0,
                    url: address.into(),
                    redirected: false,
                    by_user: false,
                    sends_form: false,
                })
        });
        if !is_allowed {
            decision.ignore();
        }
        !is_allowed
    });
    let (c, id) = (client.clone(), extension.id.clone());
    web.connect_local("create", false, move |values| {
        if let Ok(mut action) = values[1].get::<webkit::NavigationAction>() {
            let NewWindowRequest { url, .. } = NewWindowRequest::new(&mut action, None);
            if may_open(&id, &url) {
                c.event(ViewEvent::NewWindow(NewWindowRequest::asked(url)));
            }
        }
        Some(None::<gtk::Widget>.to_value())
    });
    let c = client.clone();
    web.connect_load_changed(move |_, step| {
        if step == webkit::LoadEvent::Finished {
            c.event(ViewEvent::NavigationCompleted { id: 0, error: None });
        }
    });
    let c = client.clone();
    web.connect_close(move |_| c.event(ViewEvent::CloseRequested));
    web.connect_permission_request(|_, request| {
        request.deny();
        true
    });
    web.connect_context_menu(|_, _, _| true);
    input::listen(&web, client);
    web.load_uri(address);
    Some(web)
}

impl View {
    /// The page behind is the one on the screen: the extension finds it by itself.
    pub fn open_popup(&self, address: &str, _tab: Option<i64>) -> Result<()> {
        if address.ends_with(PRESS) {
            if let Some(extension) = of_address(address) {
                extension.hub.press();
            }
            self.client().event(ViewEvent::CloseRequested);
            return Ok(());
        }
        self.show_small(address).ok_or_else(Error::empty)
    }

    /// Without a number: nothing counts this view among the tabs.
    pub fn measure(
        &self,
        former: Option<(f64, f64)>,
        done: impl FnOnce((f64, f64), Option<i64>) + 'static,
    ) {
        let Some(web) = self.web() else {
            return;
        };
        let former = former.map(|(width, height)| json!([width as i64, height as i64]).to_string());
        let values = glib::VariantDict::new(None);
        values.insert("former", former.unwrap_or_default());
        web.call_async_javascript_function(
            MEASURE,
            Some(&values.end()),
            None,
            None,
            gio::Cancellable::NONE,
            move |size| {
                let size = size.ok().map(|size| size.to_str());
                if let Some([width, height]) =
                    size.and_then(|size| serde_json::from_str::<[f64; 2]>(&size).ok())
                {
                    done((width, height), None);
                }
            },
        );
    }
}
