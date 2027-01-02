//! One cancellation token per modal operation. The UI can request cancellation
//! until the worker has won the race to commit or publish the verified backup.

use anyhow::{Result, ensure};
use rusqlite::Connection;
use std::sync::{
    Arc,
    atomic::{AtomicU8, Ordering},
};

const RUNNING: u8 = 0;
const CANCELLED: u8 = 1;
const COMMITTING: u8 = 2;

#[derive(Clone, Default)]
pub struct Transfer(Arc<AtomicU8>);

impl Transfer {
    fn claim(&self, state: u8) -> bool {
        self.0
            .compare_exchange(RUNNING, state, Ordering::AcqRel, Ordering::Acquire)
            .is_ok()
    }

    pub fn cancel(&self) -> bool {
        self.claim(CANCELLED)
    }

    pub fn can_cancel(&self) -> bool {
        self.0.load(Ordering::Acquire) == RUNNING
    }

    pub fn cancelled(&self) -> bool {
        self.0.load(Ordering::Acquire) == CANCELLED
    }

    pub fn check(&self) -> Result<()> {
        ensure!(
            !self.cancelled(),
            tr!("Operation canceled.", "Vorgang abgebrochen.")
        );
        Ok(())
    }

    /// The very next step must be the transaction commit or publication of a file.
    pub fn commit(&self) -> Result<()> {
        if !self.claim(COMMITTING) {
            self.check()?;
            anyhow::bail!(tr!(
                "This operation has already finished.",
                "Dieser Vorgang wurde bereits abgeschlossen."
            ));
        }
        Ok(())
    }

    /// Large SQL statements (VACUUM, integrity checks, bulk inserts) have no
    /// Rust-side loop. Only the worker and its private inputs use this hook.
    pub(super) fn watch(&self, db: &mut Connection) -> rusqlite::Result<()> {
        let transfer = self.clone();
        db.progress_handler(1_000, Some(move || transfer.cancelled()))
    }
}
