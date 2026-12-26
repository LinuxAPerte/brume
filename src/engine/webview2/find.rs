//! Search inside the current page.

use std::rc::Rc;

use webview2_com::{
    FindActiveMatchIndexChangedEventHandler, FindMatchCountChangedEventHandler,
    FindStartCompletedHandler,
    Microsoft::Web::WebView2::Win32::{
        ICoreWebView2, ICoreWebView2_28, ICoreWebView2Environment, ICoreWebView2Environment15,
        ICoreWebView2Find,
    },
};
use windows::core::{Interface, PCWSTR, Result};

use crate::{
    engine::{ViewClient, ViewEvent},
    platform::text::wide,
};

pub struct Finder {
    environment: ICoreWebView2Environment,
    find: ICoreWebView2Find,
}

impl Finder {
    pub(super) fn new(
        environment: &ICoreWebView2Environment,
        view: &ICoreWebView2,
        client: &Rc<dyn ViewClient>,
    ) -> Result<Self> {
        // SAFETY: the handlers are kept alive by the search object, itself owned by the view.
        let find = unsafe { view.cast::<ICoreWebView2_28>()?.Find()? };
        let report = {
            let (find, client) = (find.clone(), client.clone());
            move || {
                let total = value!(find, MatchCount).unwrap_or(0).max(0);
                let current = value!(find, ActiveMatchIndex).unwrap_or(0).max(0);
                client.event(ViewEvent::FindChanged {
                    current: current as u32,
                    total: total as u32,
                });
            }
        };
        let count = {
            let report = report.clone();
            FindMatchCountChangedEventHandler::create(Box::new(move |_, _| {
                report();
                Ok(())
            }))
        };
        let index = FindActiveMatchIndexChangedEventHandler::create(Box::new(move |_, _| {
            report();
            Ok(())
        }));
        let mut token = 0;
        // SAFETY: see above.
        unsafe {
            find.add_MatchCountChanged(&count, &mut token)?;
            find.add_ActiveMatchIndexChanged(&index, &mut token)?;
        }
        Ok(Self {
            environment: environment.clone(),
            find,
        })
    }

    pub fn start(&self, term: &str, match_case: bool) -> Result<()> {
        let term = wide(term);
        let done = FindStartCompletedHandler::create(Box::new(|_| Ok(())));
        // SAFETY: `term` is zero-terminated and copied by the call.
        unsafe {
            let options = self
                .environment
                .cast::<ICoreWebView2Environment15>()?
                .CreateFindOptions()?;
            options.SetFindTerm(PCWSTR(term.as_ptr()))?;
            options.SetIsCaseSensitive(match_case)?;
            options.SetShouldHighlightAllMatches(true)?;
            options.SetSuppressDefaultFindDialog(true)?;
            self.find.Start(&options, &done)
        }
    }

    pub fn next(&self, backwards: bool) -> Result<()> {
        // SAFETY: plain calls on a live object.
        unsafe {
            if backwards {
                self.find.FindPrevious()
            } else {
                self.find.FindNext()
            }
        }
    }

    pub fn stop(&self) -> Result<()> {
        // SAFETY: plain call on a live object.
        unsafe { self.find.Stop() }
    }
}
