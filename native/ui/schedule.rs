//! Repeated searches while the app is open.

use super::*;

#[derive(Default)]
pub(super) struct State {}

impl App {
    /// Called once per frame; starts a due run.
    pub(super) fn scheduled(&mut self) -> Result<()> {
        let _ = &self.schedule;
        Ok(())
    }
}
