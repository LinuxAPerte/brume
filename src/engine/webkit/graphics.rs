use super::environment::Environment;

/// Each page draws in its own process, which ends with it: there is no common one to replace.
impl Environment {
    pub fn graphics_memory(&self) -> Option<u64> {
        None
    }

    pub fn renew_graphics(&self) {}
}
