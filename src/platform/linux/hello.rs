//! Proof that the user is in front of the computer. No service of Linux gives it in the same way on every
//! distribution, so the vault stays closed.

use super::window::Window;
use crate::platform::hello::Answer;

/// Always answers that nothing can check the user.
pub fn ask(_owner: &Window, _reason: &str, done: impl FnOnce(Answer) + Send + 'static) {
    done(Answer::Unavailable);
}
