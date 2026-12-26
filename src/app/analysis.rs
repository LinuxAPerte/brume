//! Asks VirusTotal about a file, when the user wants it.

use std::{fs, thread};

use serde::Deserialize;
use serde_json::{Value, json};

use super::{App, quarantine::Inspection};
use crate::{
    clock,
    network::virustotal::{self, Analysis, Reason},
    platform::{clipboard, hash},
    storage::{account::Refusal, vault::Password},
};

/// Number of a request that leaves once the hidden page has started again.
const HELD: u32 = 0;

#[derive(Deserialize)]
#[serde(
    tag = "action",
    rename_all = "kebab-case",
    rename_all_fields = "camelCase"
)]
pub enum AnalysisCommand {
    /// Copies the fingerprint of a file.
    CopyHash {
        id: u32,
    },
    /// Searches the fingerprint of a file.
    Look {
        id: u32,
    },
    /// Sends the file itself. The user has just accepted to share it.
    Send {
        id: u32,
    },
    SetKey {
        key: Password,
    },
    ForgetKey,
    Turn {
        on: bool,
    },
}

impl App {
    pub(super) fn analysis_command(&mut self, command: AnalysisCommand) {
        let changed = match command {
            AnalysisCommand::CopyHash { id } => return self.copy_hash(id),
            AnalysisCommand::Look { id } => return self.look_for_report(id),
            AnalysisCommand::Send { id } => return self.read_file_to_send(id),
            AnalysisCommand::SetKey { key } => match self.account.set_key(key) {
                Ok(false) => return self.toast("key-refused"),
                result => result.map(|_| ()),
            },
            AnalysisCommand::ForgetKey => self.account.forget_key(),
            AnalysisCommand::Turn { on } => self.account.turn(on),
        };
        if changed.is_err() {
            self.toast("save-failed");
        }
    }

    pub(super) fn analysis_state(&self) -> Value {
        json!({ "hasKey": self.account.has_key, "isOn": self.account.is_on })
    }

    /// Fingerprint of a file that VirusTotal is not being asked about yet.
    fn fingerprint(&self, id: u32) -> Option<&str> {
        let item = self.downloads.items.iter().find(|item| item.id == id)?;
        let is_busy = matches!(
            item.analysis,
            Some(Analysis::Asking { .. } | Analysis::Sending { .. })
        );
        match &item.inspection {
            Some(Inspection::Done { sha256, .. }) if !is_busy => Some(sha256),
            _ => None,
        }
    }

    /// The one that the user reads, even while VirusTotal is asked about it.
    fn copy_hash(&self, id: u32) {
        let item = self.downloads.items.iter().find(|item| item.id == id);
        if let Some(Inspection::Done { sha256, .. }) =
            item.and_then(|item| item.inspection.as_ref())
        {
            let is_copied = clipboard::copy(sha256).is_ok();
            self.toast(if is_copied { "copied" } else { "copy-failed" });
        }
    }

    fn set_analysis(&mut self, id: u32, analysis: Analysis) {
        if let Some(item) = self.downloads.get_mut(id) {
            item.analysis = Some(analysis);
        }
    }

    fn look_for_report(&mut self, id: u32) {
        let Some(address) = self
            .fingerprint(id)
            .map(|sha256| format!("{}/{sha256}", virustotal::FILES))
        else {
            return;
        };
        let analysis = self
            .ask(&address, None)
            .map_or_else(Analysis::from, |request| Analysis::Asking { request });
        self.set_analysis(id, analysis);
    }

    fn read_file_to_send(&mut self, id: u32) {
        let Some(sha256) = self.fingerprint(id).map(str::to_owned) else {
            return;
        };
        let Some(item) = self.downloads.get_mut(id) else {
            return;
        };
        // Nothing is sent before VirusTotal said that it does not know the file.
        if item.analysis != Some(Analysis::Unknown { can_send: true }) {
            return;
        }
        item.analysis = Some(Analysis::Sending { request: HELD });
        let file = item.location().to_owned();
        let remote = self.queue.remote();
        thread::spawn(move || {
            // What leaves is what was read, even if the file changes meanwhile.
            let content = fs::read(&file).ok().filter(|content| {
                content.len() as u64 <= virustotal::MAX_SIZE
                    && hash::sha256(&content[..]).is_ok_and(|found| found == sha256)
            });
            remote.run(move |app| {
                let sent = content.ok_or(Reason::Changed).and_then(|content| {
                    let request = app.ask(virustotal::FILES, Some(&content))?;
                    Ok(Analysis::Sending { request })
                });
                app.set_analysis(id, sent.unwrap_or_else(Analysis::from));
            });
        });
    }

    /// Sends a request, with a file or without. Returns its number.
    fn ask(&mut self, address: &str, file: Option<&[u8]>) -> Result<u32, Reason> {
        match (self.blocker.can_ask(), file) {
            (Some(true), _) => {}
            (Some(false), None) => return Ok(HELD),
            _ => return Err(Reason::Offline),
        }
        let key = self
            .account
            .ask(clock::now())
            .map_err(|refusal| match refusal {
                Refusal::Off => Reason::Key,
                Refusal::Minute => Reason::Minute,
                Refusal::Day => Reason::Day,
                Refusal::Storage => Reason::Unexpected,
            })?;
        self.last_request += 1;
        let request = self.last_request;
        let message = json!({ "op": "ask", "id": request, "address": address, "key": key });
        if self.blocker.ask(&message, file) {
            Ok(request)
        } else {
            Err(Reason::Unexpected)
        }
    }

    pub(super) fn analysis_answered(&mut self, request: u32, status: u16, text: &str) {
        for item in &mut self.downloads.items {
            let can_send = item.download.received() <= virustotal::MAX_SIZE;
            let answer = match item.analysis {
                Some(Analysis::Asking { request: asked }) if asked == request => {
                    virustotal::read_report(status, text, can_send)
                }
                Some(Analysis::Sending { request: asked }) if asked == request => {
                    virustotal::read_receipt(status)
                }
                _ => continue,
            };
            item.is_sent |= answer == Analysis::Sent;
            item.analysis = Some(match answer {
                // The report takes a while to appear.
                Analysis::Unknown { .. } if item.is_sent => Analysis::Unfinished,
                answer => answer,
            });
        }
    }

    /// The hidden page starts again, which stops its requests.
    pub(super) fn hold_requests(&mut self) {
        self.updates.hold();
        for item in &mut self.downloads.items {
            match &mut item.analysis {
                Some(Analysis::Asking { request }) => *request = HELD,
                // A file only leaves when the user has just accepted it.
                Some(analysis @ Analysis::Sending { request: 1.. }) => {
                    *analysis = Reason::Offline.into();
                }
                _ => {}
            }
        }
    }

    pub(super) fn send_held_requests(&mut self) {
        let held = Some(Analysis::Asking { request: HELD });
        let items = self.downloads.items.iter_mut();
        let ids: Vec<_> = items
            .filter(|item| item.analysis == held)
            .map(|item| {
                item.analysis = None;
                item.id
            })
            .collect();
        for id in ids {
            self.look_for_report(id);
        }
    }

    /// The page that sent the requests is gone, and their answers with it.
    pub(super) fn forget_requests(&mut self) {
        self.updates.hold();
        for item in &mut self.downloads.items {
            if let Some(Analysis::Asking { .. } | Analysis::Sending { .. }) = item.analysis {
                item.analysis = Some(Reason::Offline.into());
            }
        }
    }
}
