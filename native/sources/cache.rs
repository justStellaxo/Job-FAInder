//! Disk cache for the fixed public feeds, so request limits survive a restart.
//! Holds provider responses only: no search terms, profiles or employer boards.

use anyhow::{Result, ensure};
use serde::{Deserialize, Serialize};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::time::Duration;

const MAX_FILE: u64 = 64_000_000;

#[derive(Default, Debug, Serialize, Deserialize)]
pub(super) struct Entry {
    /// Unix time of the request.
    pub fetched: i64,
    pub pages: Vec<String>,
    /// Error or interruption after the last usable page.
    pub error: Option<String>,
}

impl Entry {
    /// Every attempted request counts towards the provider's limit.
    pub fn expires(&self, ttl: Duration) -> i64 {
        self.fetched.saturating_add(ttl.as_secs() as i64)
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
    ensure!(
        data.len() as u64 <= MAX_FILE,
        tr!("Feed too large.", "Feed zu groß.")
    );
    let path = file(dir, source);
    let reserved = path.with_extension("tmp");
    // Reserve the same staging path as older versions. A directory there
    // means the cache cannot be updated and no request may be made.
    save_bytes(dir, &reserved, &data)?;
    std::fs::rename(reserved, path)?;
    Ok(())
}

/// Publish completed cache and counter files in one step, with owner-only
/// permissions on Unix even when replacing an older, less restrictive file.
pub(super) fn save_bytes(dir: &Path, path: &Path, data: &[u8]) -> Result<()> {
    crate::private_files::create_dir_all(dir)?;
    let mut temp = tempfile::NamedTempFile::new_in(dir)?;
    temp.write_all(data)?;
    temp.persist(path)?;
    Ok(())
}

#[cfg(unix)]
#[test]
fn cache_and_counter_files_are_private_on_creation_and_replacement() -> Result<()> {
    use std::os::unix::fs::PermissionsExt;
    let root = tempfile::tempdir()?;
    let dir = root.path().join("feeds");
    let path = dir.join("counter.json");
    save_bytes(&dir, &path, b"[]")?;
    assert_eq!(dir.metadata()?.permissions().mode() & 0o777, 0o700);
    assert_eq!(path.metadata()?.permissions().mode() & 0o777, 0o600);
    std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o644))?;
    save_bytes(&dir, &path, b"[1]")?;
    assert_eq!(path.metadata()?.permissions().mode() & 0o777, 0o600);
    assert_eq!(std::fs::read(path)?, b"[1]");
    Ok(())
}

#[test]
#[cfg(unix)]
fn feed_files_are_private_even_when_replacing_an_old_cache_entry() -> Result<()> {
    use std::os::unix::fs::PermissionsExt;
    let root = tempfile::tempdir()?;
    let dir = root.path().join("feeds");
    std::fs::create_dir(&dir)?;
    let path = file(&dir, "Arbeitnow");
    std::fs::write(&path, "old")?;
    std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o644))?;
    save(&dir, "Arbeitnow", &Entry::default())?;
    assert_eq!(path.metadata()?.permissions().mode() & 0o777, 0o600);
    Ok(())
}
