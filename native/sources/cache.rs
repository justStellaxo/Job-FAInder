//! Disk cache for the fixed public feeds, so request limits survive a restart.
//! Holds provider responses only: no search terms, profiles or employer boards.

use anyhow::{Result, ensure};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::time::Duration;

const MAX_FILE: u64 = 64_000_000;

#[derive(Default, Debug, Serialize, Deserialize)]
pub(super) struct Entry {
    /// Unix time of the request.
    pub fetched: i64,
    pub pages: Vec<String>,
    /// Provider error after the last page; blocks immediate retries.
    pub error: Option<String>,
}

impl Entry {
    /// Failed requests pause for a sixth of the regular interval.
    pub fn expires(&self, ttl: Duration) -> i64 {
        let ttl = ttl.as_secs() as i64;
        let ttl = if self.error.is_some() { ttl / 6 } else { ttl };
        self.fetched.saturating_add(ttl)
    }
}

fn file(dir: &Path, source: &str) -> PathBuf {
    dir.join(format!("{}.json", source.replace(' ', "-").to_lowercase()))
}

/// Missing, stale, oversized and damaged files all count as "not cached".
pub(super) fn load(dir: &Path, source: &str, ttl: Duration, now: i64) -> Option<Entry> {
    let path = file(dir, source);
    if path.metadata().ok()?.len() > MAX_FILE {
        return None;
    }
    let entry: Entry = serde_json::from_slice(&std::fs::read(path).ok()?).ok()?;
    // A request time in the future means the clock was set back.
    (entry.fetched <= now && now < entry.expires(ttl)).then_some(entry)
}

pub(super) fn save(dir: &Path, source: &str, entry: &Entry) -> Result<()> {
    let data = serde_json::to_vec(entry)?;
    ensure!(data.len() as u64 <= MAX_FILE, "Feed zu groß.");
    std::fs::create_dir_all(dir)?;
    let path = file(dir, source);
    // Rename replaces the old file in one step. The workspace lock guarantees
    // a single writer, so a fixed name also cleans up after a crash.
    let temp = path.with_extension("tmp");
    std::fs::write(&temp, data)?;
    std::fs::rename(&temp, &path)?;
    Ok(())
}
