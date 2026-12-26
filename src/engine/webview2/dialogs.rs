//! Dialog boxes opened by the scripts of a page. The page is stopped until the answer, and dropping
//! a dialog cancels it. The browser adds its own question before a form leaves a second time.

use std::rc::Rc;

use webview2_com::Microsoft::Web::WebView2::Win32::*;
use windows::core::{HSTRING, PCWSTR, Result};

use super::forms::Forms;
use crate::{
    engine::dialogs::{DialogKind, QUIET_FRAMES},
    platform::text::wide,
};

/// To be called before the first page: the next ones receive the script too.
pub(super) fn quiet_frames(view: &ICoreWebView2) -> Result<()> {
    let script = wide(QUIET_FRAMES);
    // SAFETY: `script` is zero-terminated and copied by the call.
    unsafe { view.AddScriptToExecuteOnDocumentCreated(PCWSTR(script.as_ptr()), None) }
}

enum Asker {
    Script(
        ICoreWebView2ScriptDialogOpeningEventArgs,
        ICoreWebView2Deferral,
    ),
    /// The navigation is already cancelled: only a yes has an effect.
    Form(ICoreWebView2),
}

pub struct ScriptDialog {
    pub kind: DialogKind,
    pub address: String,
    pub message: String,
    /// First content of the field of a `Prompt`.
    pub default_text: String,
    asker: Asker,
    forms: Rc<Forms>,
    is_accepted: bool,
}

impl ScriptDialog {
    pub(super) fn read(
        args: &ICoreWebView2ScriptDialogOpeningEventArgs,
        forms: Rc<Forms>,
    ) -> Result<Self> {
        Ok(Self {
            kind: match value!(args, Kind)? {
                COREWEBVIEW2_SCRIPT_DIALOG_KIND_CONFIRM => DialogKind::Confirm,
                COREWEBVIEW2_SCRIPT_DIALOG_KIND_PROMPT => DialogKind::Prompt,
                COREWEBVIEW2_SCRIPT_DIALOG_KIND_BEFOREUNLOAD => DialogKind::Leave,
                _ => DialogKind::Alert,
            },
            address: text!(args, Uri)?,
            message: text!(args, Message)?,
            default_text: text!(args, DefaultText)?,
            // SAFETY: completed when the dialog is dropped.
            asker: Asker::Script(args.clone(), unsafe { args.GetDeferral()? }),
            forms,
            is_accepted: false,
        })
    }

    pub(super) fn resend(address: String, forms: Rc<Forms>, view: ICoreWebView2) -> Self {
        Self {
            kind: DialogKind::Resend,
            address,
            message: String::new(),
            default_text: String::new(),
            asker: Asker::Form(view),
            forms,
            is_accepted: false,
        }
    }

    pub fn accept(mut self, text: &str) {
        self.is_accepted = true;
        match &self.asker {
            // SAFETY: plain calls on an object kept alive by its deferral.
            Asker::Script(args, _) => unsafe {
                if self.kind == DialogKind::Prompt {
                    let _ = args.SetResultText(&HSTRING::from(text));
                }
                let _ = args.Accept();
            },
            Asker::Form(view) => self.forms.send_again(view, &self.address),
        }
    }
}

impl Drop for ScriptDialog {
    fn drop(&mut self) {
        match &self.asker {
            Asker::Script(_, deferral) => {
                if self.kind == DialogKind::Leave && !self.is_accepted {
                    self.forms.forget();
                }
                // SAFETY: the deferral is completed once.
                let _ = unsafe { deferral.Complete() };
            }
            Asker::Form(_) => self.forms.answered(&self.address, self.is_accepted),
        }
    }
}
