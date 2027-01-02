//! Restrict access when creating personal files, without changing the process
//! umask or the permissions of any existing directory.

#[cfg(unix)]
use std::os::unix::fs::{DirBuilderExt, OpenOptionsExt, PermissionsExt};
use std::{
    fs::{DirBuilder, OpenOptions},
    io,
    path::Path,
};

pub fn create_dir_all(path: &Path) -> io::Result<()> {
    let mut builder = DirBuilder::new();
    builder.recursive(true);
    #[cfg(unix)]
    builder.mode(0o700);
    builder.create(path)
}

pub fn tempdir_in(root: &Path, prefix: &str) -> io::Result<tempfile::TempDir> {
    let mut builder = tempfile::Builder::new();
    builder.prefix(prefix);
    #[cfg(unix)]
    builder.permissions(std::fs::Permissions::from_mode(0o700));
    builder.tempdir_in(root)
}

pub fn writable() -> OpenOptions {
    let mut options = OpenOptions::new();
    options.write(true);
    #[cfg(unix)]
    options.mode(0o600);
    options
}

/// Exports and manual backups share the save dialog. Replacing the open
/// database, its journal or the process lock would detach the running app
/// from its own files. Check the directory entries, including via an alias
/// of the directory, and allow these names in ordinary backup folders.
pub fn check_output(path: &Path) -> anyhow::Result<()> {
    let Some(name) = path.file_name().and_then(|n| n.to_str()) else {
        return Ok(());
    };
    let name = name
        .split(':')
        .next()
        .unwrap_or_default()
        .trim_end_matches(['.', ' '])
        .to_ascii_lowercase();
    if matches!(
        name.as_str(),
        "workspace.sqlite3"
            | "workspace.lock"
            | "foreground.lock"
            | "automation.json"
            | "language.txt"
    ) || name.starts_with("workspace.sqlite3-")
    {
        let dir = path.parent().unwrap_or_else(|| Path::new("."));
        anyhow::ensure!(
            !dir.join("workspace.lock").try_exists()?,
            tr!(
                "JobFINDER uses this file. Choose a different name or folder.",
                "Diese Datei gehört zum Arbeitsbereich von JobFINDER. Bitte einen anderen Namen oder Ordner wählen."
            )
        );
    }
    Ok(())
}
