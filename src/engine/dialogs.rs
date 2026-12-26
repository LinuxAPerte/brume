//! Dialog boxes opened by the scripts of a page.

pub use super::backend::dialogs::ScriptDialog;

#[derive(Debug, Clone, Copy, PartialEq, serde::Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum DialogKind {
    Alert,
    Confirm,
    Prompt,
    /// The page has unsaved changes.
    Leave,
    /// A form would leave a second time, such as a payment.
    Resend,
}

/// For every frame. The engines give the messages of a frame without saying that it is one: Brume would show them above the
/// page, and an advertisement could ask for a password in its place. A frame of another site shows none, as in the other
/// browsers. The scripts of this frame can see it, but the engine keeps nothing else to call.
pub const QUIET_FRAMES: &str = r#"(() => {
  const isOfThePage = () => {
    try {
      return Boolean(top.document);
    } catch {
      return false;
    }
  };
  if (window === top || isOfThePage()) return;
  const answers = { alert: undefined, confirm: false, prompt: null };
  for (const [name, answer] of Object.entries(answers))
    Object.defineProperty(window, name, { value: (() => answer).bind(), enumerable: true });
})();"#;
