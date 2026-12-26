//! Checks that the proxy of Mullvad answers.

use std::thread;

use super::App;
use crate::network::proxy::{self, ProxyState};

impl App {
    /// Tells the interface whether the proxy answers, without using it.
    pub(super) fn probe_proxy(&self) {
        let (host, port) = (self.settings.proxy_host.clone(), self.settings.proxy_port);
        let remote = self.queue.remote();
        thread::spawn(move || {
            let reachable = proxy::check(&host, port).is_ok();
            remote.run(move |app| {
                let answer = serde_json::json!({ "type": "probe", "reachable": reachable });
                app.send(&answer);
                // The page of the interface may have come after the question of the bars. Only who asked listens.
                if let Some(native) = app.native.as_ref().filter(|_| app.outbox.ready) {
                    native.bars.answered(&answer);
                }
            });
        });
    }

    /// Asks the proxy if it is there, without blocking the interface.
    pub(super) fn check_proxy(&mut self) {
        let is_cut_off = self.options.is_demo;
        if is_cut_off || !self.settings.mullvad || self.proxy == ProxyState::Checking {
            return;
        }
        // The last answer stays on screen while a new one is awaited.
        if self.proxy == ProxyState::Off {
            self.proxy = ProxyState::Checking;
        }
        let (host, port) = (self.settings.proxy_host.clone(), self.settings.proxy_port);
        let remote = self.queue.remote();
        thread::spawn(move || {
            let answers = proxy::check(&host, port).is_ok();
            remote.run(move |app| {
                if app.settings.mullvad {
                    app.proxy = if answers {
                        ProxyState::Connected
                    } else {
                        ProxyState::Unreachable
                    };
                }
            });
        });
    }
}
