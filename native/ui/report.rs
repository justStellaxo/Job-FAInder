//! Proof of applications per month and simple figures. Nothing is sent.

use super::*;

#[derive(Default)]
pub(super) struct State {}

impl App {
    pub(super) fn report(&mut self, _ui: &mut Ui) -> Result<()> {
        let _ = &self.report;
        Ok(())
    }
}
