//! Forms filled from the vault, which stays closed on Linux.

use super::view::View;
use crate::engine::fill::{Filling, Outcome};

impl View {
    pub fn fill(&self, _filling: Filling, done: impl FnOnce(Outcome) + 'static) {
        done(Outcome::NoForm);
    }
}
