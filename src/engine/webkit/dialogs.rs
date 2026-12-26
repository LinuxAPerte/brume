//! Messages shown by the scripts of a page, and what the engine must not do without the user. The page waits for the
//! answer. Dropping one refuses it.

use std::rc::Weak;

use webkit::{ScriptDialogType, prelude::*};

use super::{navigation::Journey, views::Page};
use crate::engine::dialogs::{DialogKind, QUIET_FRAMES};

pub(super) fn quiet_frames(page: &Page) {
    if let Some(contents) = page.contents() {
        contents.add_script(&webkit::UserScript::new(
            QUIET_FRAMES,
            webkit::UserContentInjectedFrames::AllFrames,
            webkit::UserScriptInjectionTime::Start,
            &[],
            &[],
        ));
    }
}

pub struct ScriptDialog {
    pub kind: DialogKind,
    pub address: String,
    pub message: String,
    /// Text proposed by `prompt`.
    pub default_text: String,
    asker: Asker,
}

enum Asker {
    Script(webkit::ScriptDialog),
    /// The page to come back to is the answer to a form, which leaves again.
    Form(Weak<Journey>, webkit::NavigationPolicyDecision),
    Answered,
}

impl ScriptDialog {
    pub(super) fn new(address: String, dialog: &webkit::ScriptDialog) -> Self {
        let kind = match dialog.dialog_type() {
            ScriptDialogType::Confirm => DialogKind::Confirm,
            ScriptDialogType::Prompt => DialogKind::Prompt,
            ScriptDialogType::BeforeUnloadConfirm => DialogKind::Leave,
            _ => DialogKind::Alert,
        };
        let default_text = match kind {
            DialogKind::Prompt => dialog.prompt_get_default_text().map(Into::into),
            _ => None,
        };
        Self {
            kind,
            address,
            message: dialog.message().map(Into::into).unwrap_or_default(),
            default_text: default_text.unwrap_or_default(),
            asker: Asker::Script(dialog.clone()),
        }
    }

    pub(super) fn resend(
        address: String,
        journey: Weak<Journey>,
        decision: &webkit::NavigationPolicyDecision,
    ) -> Self {
        Self {
            kind: DialogKind::Resend,
            address,
            message: String::new(),
            default_text: String::new(),
            asker: Asker::Form(journey, decision.clone()),
        }
    }

    pub fn accept(mut self, text: &str) {
        match (&self.asker, self.kind) {
            (Asker::Script(dialog), DialogKind::Confirm | DialogKind::Leave) => {
                dialog.confirm_set_confirmed(true);
            }
            (Asker::Script(dialog), DialogKind::Prompt) => dialog.prompt_set_text(text),
            (Asker::Form(journey, decision), _) => {
                if let Some(journey) = journey.upgrade() {
                    journey.follow(decision);
                    self.asker = Asker::Answered;
                }
            }
            _ => {}
        }
    }
}

impl Drop for ScriptDialog {
    fn drop(&mut self) {
        match &self.asker {
            Asker::Script(dialog) => dialog.close(),
            Asker::Form(_, decision) => decision.ignore(),
            Asker::Answered => {}
        }
    }
}
