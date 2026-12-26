//! Forms that a page would send a second time, such as a payment.
//!
//! The engine sends the form again without a word to load its answer again, whoever asks: the browser, a menu or a script.
//! After the button Back, it only looks in its cache, and shows an error when the site had forbidden to keep the answer.

use std::{
    cell::{Cell, RefCell},
    rc::Rc,
};

use webview2_com::Microsoft::Web::WebView2::Win32::*;
use windows::core::{BOOL, Interface, w};

use super::dialogs::ScriptDialog;
use crate::{
    engine::{
        Navigation,
        answers::{Answers, Decision, Departure, Sends, Way},
    },
    timeline::mark_name,
};

/// What becomes of a navigation.
pub(super) enum Verdict {
    Go,
    Stop,
    Ask(ScriptDialog),
}

#[derive(Default)]
pub(super) struct Forms {
    answers: RefCell<Answers>,
    /// The browser itself is loading the page again, for the user.
    is_ours: Cell<bool>,
}

impl Forms {
    /// To be called before each navigation.
    pub fn check(
        self: &Rc<Self>,
        view: &ICoreWebView2,
        args: &ICoreWebView2NavigationStartingEventArgs,
        navigation: &Navigation,
    ) -> Verdict {
        let (id, address) = (navigation.id, navigation.url.as_str());
        let (has_origin, is_silent) = read(args);
        let is_ours = !navigation.redirected && self.is_ours.take();
        let kind = args
            .cast::<ICoreWebView2NavigationStartingEventArgs3>()
            .and_then(|args| value!(args, NavigationKind));
        let mut answers = self.answers.borrow_mut();
        let shown = answers.shown(address);
        let departure = Departure {
            id,
            address,
            way: match kind {
                Ok(COREWEBVIEW2_NAVIGATION_KIND_RELOAD) => Way::Reload,
                Ok(COREWEBVIEW2_NAVIGATION_KIND_BACK_OR_FORWARD) => Way::History,
                // The engine does not tell: the address alone decides.
                Err(_) if shown == Sends::Form => Way::Reload,
                _ => Way::New,
            },
            shows_form: navigation.sends_form || has_origin,
            is_silent,
            by_user: is_ours || navigation.by_user,
        };
        let seen = (&kind, navigation.sends_form, has_origin, is_silent);
        if navigation.redirected {
            if answers.redirected(id, address) != Sends::Nothing {
                mark_name(
                    "a form or a reload goes elsewhere: (kind, type, origin, nothing)",
                    &format!("{seen:?}"),
                );
            }
            return Verdict::Go;
        }
        let decision = answers.leaves(&departure);
        if departure.shows_form || departure.way == Way::Reload {
            let who = (is_ours, navigation.by_user);
            mark_name(
                "a form or a reload leaves: (kind, type, origin, nothing), (ours, user), what the page on screen sends, decision",
                &format!("{seen:?}, {who:?}, {shown:?}, {decision:?}"),
            );
        }
        match decision {
            Decision::Go => Verdict::Go,
            Decision::Stop => Verdict::Stop,
            Decision::Ask => Verdict::Ask(self.question(view, address)),
        }
    }

    /// The engine sends the content of a form there.
    pub fn sends(&self, address: &str) {
        self.answers.borrow_mut().sends(address);
    }

    pub fn arrives(&self, id: u64, is_error: bool) {
        self.answers.borrow_mut().arrives(id, is_error);
    }

    /// Once the navigation is over: only a second sending would show the answer to the form.
    pub fn asks_after(
        self: &Rc<Self>,
        view: &ICoreWebView2,
        id: u64,
        is_success: bool,
    ) -> Option<ScriptDialog> {
        let is_lost = self.answers.borrow_mut().ends(id, is_success);
        let address = text!(view, Source).ok().filter(|_| is_lost)?;
        self.answers.borrow_mut().asks();
        Some(self.question(view, &address))
    }

    fn question(self: &Rc<Self>, view: &ICoreWebView2, address: &str) -> ScriptDialog {
        ScriptDialog::resend(address.to_owned(), self.clone(), view.clone())
    }

    /// The question is over, whatever ended it.
    pub fn answered(&self, address: &str, is_yes: bool) {
        self.answers.borrow_mut().answered(address, is_yes);
    }

    /// The user said yes: the engine still knows what the form contains.
    pub fn send_again(&self, view: &ICoreWebView2, address: &str) {
        self.answers.borrow_mut().agrees(address);
        // SAFETY: plain call on a live object.
        if unsafe { view.Reload() }.is_err() {
            self.forget();
        }
    }

    /// The next reload is the one of the user.
    pub fn expect_reload(&self) {
        self.is_ours.set(true);
    }

    /// The user stays on the page, and the form does not leave later.
    pub fn forget(&self) {
        self.answers.borrow_mut().forget();
    }
}

/// Whether a request gives the name of its site, which only a form does, and whether the engine tells nothing about it.
fn read(args: &ICoreWebView2NavigationStartingEventArgs) -> (bool, bool) {
    let mut has_origin = BOOL::default();
    // SAFETY: plain calls on live objects, with a constant text and a local variable.
    let headers = unsafe {
        args.RequestHeaders().and_then(|headers| {
            headers.Contains(w!("Origin"), &mut has_origin)?;
            headers.GetIterator()
        })
    };
    let has_headers = headers.and_then(|headers| flag!(headers, HasCurrentHeader));
    (has_origin.as_bool(), has_headers != Ok(true))
}
