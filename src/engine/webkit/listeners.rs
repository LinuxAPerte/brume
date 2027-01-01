//! Listens to the engine and translates its events into `ViewEvent`.

use std::{
    cell::Cell,
    rc::{Rc, Weak},
};

use gtk::prelude::*;
use webkit::prelude::*;

use super::{
    create,
    dialogs::ScriptDialog,
    environment::Environment,
    input,
    navigation::Journey,
    requests::{ContextMenuRequest, NewWindowRequest, PermissionRequest},
    views::Page,
};
use crate::engine::{Failure, LoadError, ViewEvent};

/// Listens to `page` as long as it exists.
pub(super) fn listen(page: &Rc<Page>, environment: &Environment) -> Rc<Journey> {
    let journey = Journey::new(page.clone(), environment.filters().clone());
    navigation(page, &journey);
    state(page);
    questions(page, &journey, environment);
    input::listen(&page.web, &page.client);
    input::listen_to_method(&page.web, &page.client);
    page.files.follow_gestures(&page.web);
    // A window opened by a page asks for its address before anything else is known of it.
    environment.filters().apply(page, "");
    journey
}

fn navigation(page: &Page, journey: &Rc<Journey>) {
    let web = &page.web;
    // The journey holds the view: held by its listeners in turn, it would never leave the memory.
    let j = Rc::downgrade(journey);
    web.connect_decide_policy(move |_, decision, kind| {
        j.upgrade().is_none_or(|j| decide(&j, decision, kind))
    });
    let j = Rc::downgrade(journey);
    web.connect_load_changed(move |_, step| {
        if let Some(j) = j.upgrade() {
            j.changed(step);
        }
    });
    let j = Rc::downgrade(journey);
    web.connect_resource_load_started(move |web, resource, _| {
        if let Some(j) = j.upgrade()
            && web.main_resource().as_ref() == Some(resource)
        {
            j.know(&resource.uri().unwrap_or_default());
        }
    });
    let j = Rc::downgrade(journey);
    web.connect_authenticate(move |_, request| {
        if let Some(j) = j.upgrade() {
            j.asked(request);
        }
        true
    });
    let j = Rc::downgrade(journey);
    web.connect_load_failed(move |_, _, address, error| {
        if let Some(j) = j.upgrade() {
            j.failed(address, error);
        }
        // The browser shows its own page.
        true
    });
    let (j, c) = (Rc::downgrade(journey), page.client.clone());
    // Certificate errors always stop the page: there is no way to ignore them.
    web.connect_load_failed_with_tls_errors(move |_, address, _, _| {
        c.event(ViewEvent::CertificateRefused(address.to_owned()));
        if let Some(j) = j.upgrade() {
            j.cover(address, LoadError::Certificate);
        }
        true
    });
    let j = Rc::downgrade(journey);
    web.connect_uri_notify(move |_| {
        if let Some(j) = j.upgrade() {
            j.moved();
        }
    });
    if let Some(visits) = web.back_forward_list() {
        let (c, list) = (page.client.clone(), visits.downgrade());
        visits.connect_local("changed", false, move |_| {
            let visits = list.upgrade()?;
            c.event(ViewEvent::HistoryChanged {
                back: visits.back_item().is_some(),
                forward: visits.forward_item().is_some(),
            });
            None
        });
    }
}

/// Returns true once the engine has, or will have, its answer.
pub(super) fn decide(
    journey: &Rc<Journey>,
    decision: &webkit::PolicyDecision,
    kind: webkit::PolicyDecisionType,
) -> bool {
    if let Some(decision) = decision.downcast_ref::<webkit::NavigationPolicyDecision>() {
        // A new window sends its own question after `create`.
        if kind == webkit::PolicyDecisionType::NewWindowAction {
            return journey.opens_tab(decision);
        }
        journey.decide(decision);
        return true;
    }
    let Some(response) = decision.downcast_ref::<webkit::ResponsePolicyDecision>() else {
        return false;
    };
    let answer = response.response();
    if let Some(address) = answer.as_ref().and_then(|answer| answer.uri()) {
        journey.receives(address.into());
    }
    let is_empty = answer
        .as_ref()
        .is_some_and(|answer| matches!(answer.status_code(), 204 | 205));
    let is_attached = answer
        .and_then(|response| response.http_headers())
        .and_then(|headers| headers.content_disposition())
        .is_some_and(|(disposition, _)| disposition.eq_ignore_ascii_case("attachment"));
    let is_saved = !response.is_mime_type_supported() || is_attached;
    if (is_saved || is_empty)
        && let Some(address) = response.request().and_then(|request| request.uri())
    {
        journey.is_no_page(&address);
    }
    if !is_saved {
        return false;
    }
    decision.download();
    true
}

fn state(page: &Page) {
    let web = &page.web;
    let c = page.client.clone();
    web.connect_title_notify(move |web| {
        c.event(ViewEvent::TitleChanged(
            web.title().map(Into::into).unwrap_or_default(),
        ));
    });
    let c = page.client.clone();
    web.connect_favicon_notify(move |web| {
        let icon = web.favicon().map(|icon| icon.save_to_png_bytes().to_vec());
        c.event(ViewEvent::IconChanged(icon.unwrap_or_default()));
    });
    let c = page.client.clone();
    let audio = move |web: &webkit::WebView| {
        c.event(ViewEvent::AudioChanged {
            playing: web.is_playing_audio(),
            muted: web.is_muted(),
        });
    };
    let changed = audio.clone();
    web.connect_is_playing_audio_notify(changed);
    web.connect_is_muted_notify(audio);
    let c = page.client.clone();
    web.connect_zoom_level_notify(move |web| c.event(ViewEvent::ZoomChanged(web.zoom_level())));
    let c = page.client.clone();
    // The browser changes the window itself, for these events and for its own full screen.
    web.connect_enter_fullscreen(move |_| {
        c.event(ViewEvent::FullscreenChanged(true));
        true
    });
    let c = page.client.clone();
    web.connect_leave_fullscreen(move |_| {
        c.event(ViewEvent::FullscreenChanged(false));
        true
    });
    let c = page.client.clone();
    web.connect_close(move |_| c.event(ViewEvent::CloseRequested));
    let c = page.client.clone();
    web.connect_web_process_terminated(move |_, _| c.event(ViewEvent::Failed(Failure::Page)));
}

fn questions(page: &Rc<Page>, journey: &Rc<Journey>, environment: &Environment) {
    let web = &page.web;
    // Not the address of the view: while another one is being opened, it is already that one, and the page still asks.
    let address = |page: &Weak<Page>| {
        page.upgrade()
            .map(|page| page.address())
            .unwrap_or_default()
    };
    let (j, c, p) = (
        Rc::downgrade(journey),
        page.client.clone(),
        Rc::downgrade(page),
    );
    web.connect_script_dialog(move |_, dialog| {
        if dialog.dialog_type() == webkit::ScriptDialogType::BeforeUnloadConfirm
            && let Some(j) = j.upgrade()
        {
            j.is_questioned();
        }
        c.event(ViewEvent::Dialog(ScriptDialog::new(address(&p), dialog)));
        true
    });
    let (c, p) = (page.client.clone(), Rc::downgrade(page));
    web.connect_permission_request(move |_, request| {
        match PermissionRequest::read(address(&p), request) {
            Some(request) => c.event(ViewEvent::Permission(request)),
            None => request.deny(),
        }
        true
    });
    let (c, environment) = (page.client.clone(), environment.clone());
    // `connect_create` cannot answer that there is no window.
    web.connect_local("create", false, move |values| {
        let created = match (values[0].get::<webkit::WebView>(), values[1].get()) {
            (Ok(web), Ok::<webkit::NavigationAction, _>(mut action)) => {
                let web = action
                    .is_user_gesture()
                    .then(|| create::page(&environment, Some(&web)));
                let request = NewWindowRequest::new(&mut action, web.clone());
                c.event(ViewEvent::NewWindow(request));
                web
            }
            _ => None,
        };
        Some(created.map(Cast::upcast::<gtk::Widget>).to_value())
    });
    // The menu does not say where it opens, nor what is selected.
    let pointer = Rc::new(Cell::new((0.0, 0.0)));
    let mouse = gtk::EventControllerMotion::new();
    let moved = pointer.clone();
    mouse.connect_motion(move |_, x, y| moved.set((x, y)));
    web.add_controller(mouse);
    let (c, p) = (page.client.clone(), Rc::downgrade(page));
    web.connect_context_menu(move |web, menu, hit| {
        let (x, y) = pointer.get();
        let place = (x as i32, y as i32);
        c.event(ViewEvent::ContextMenu(ContextMenuRequest::new(
            web,
            menu,
            hit,
            place,
            p.upgrade()
                .map(|page| page.take_press().origin)
                .unwrap_or_default(),
            c.clone(),
        )));
        true
    });
}
