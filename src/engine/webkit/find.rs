//! Search in the page.

use std::{cell::Cell, rc::Rc};

use webkit::prelude::*;

use crate::{
    engine::{ViewClient, ViewEvent},
    platform::Result,
};

const MAX_MATCHES: u32 = 10_000;

pub struct Finder {
    controller: webkit::FindController,
    client: Rc<dyn ViewClient>,
    /// The engine counts the matches but does not say which one is shown.
    current: Rc<Cell<u32>>,
    total: Rc<Cell<u32>>,
}

impl Finder {
    pub(super) fn new(web: &webkit::WebView, client: &Rc<dyn ViewClient>) -> Option<Self> {
        let finder = Self {
            controller: web.find_controller()?,
            client: client.clone(),
            current: Rc::default(),
            total: Rc::default(),
        };
        let (current, total, listener) =
            (finder.current.clone(), finder.total.clone(), client.clone());
        finder.controller.connect_counted_matches(move |_, count| {
            total.set(count);
            current.set(count.min(1));
            listener.event(ViewEvent::FindChanged {
                current: current.get(),
                total: count,
            });
        });
        Some(finder)
    }

    pub fn start(&self, term: &str, match_case: bool) -> Result<()> {
        if term.is_empty() {
            return self.stop();
        }
        let mut options = webkit::FindOptions::WRAP_AROUND;
        if !match_case {
            options |= webkit::FindOptions::CASE_INSENSITIVE;
        }
        self.controller.search(term, options.bits(), MAX_MATCHES);
        self.controller
            .count_matches(term, options.bits(), MAX_MATCHES);
        Ok(())
    }

    pub fn next(&self, backwards: bool) -> Result<()> {
        let total = self.total.get();
        if total == 0 {
            return Ok(());
        }
        let current = self.current.get();
        self.current.set(if backwards {
            self.controller.search_previous();
            if current <= 1 { total } else { current - 1 }
        } else {
            self.controller.search_next();
            if current >= total { 1 } else { current + 1 }
        });
        self.client.event(ViewEvent::FindChanged {
            current: self.current.get(),
            total,
        });
        Ok(())
    }

    pub fn stop(&self) -> Result<()> {
        self.controller.search_finish();
        self.total.set(0);
        Ok(())
    }
}
