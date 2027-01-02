//! Keep immutable output files separate from the profile's replaceable input files.

use super::*;
use crate::documents;

impl Store {
    pub(super) fn attach(
        db: &Connection,
        id: i64,
        entry: &mut Entry,
        name: &str,
        bytes: &[u8],
    ) -> Result<()> {
        let v = entry
            .versions
            .last_mut()
            .context(tr!("Missing version.", "Die Fassung fehlt."))?;
        ensure!(
            v.file.is_none(),
            tr!(
                "A file already exists for this version.",
                "Zu dieser Fassung gibt es schon eine Datei."
            )
        );
        v.file = Some(Self::insert_file(db, id, name, bytes)?);
        Ok(())
    }

    /// Stage the archive before replacing the output. A write failure rolls it all back.
    pub fn export_version(
        &mut self,
        id: i64,
        key: &str,
        e: &mut Entry,
        output: &documents::Output,
        bytes: &[u8],
    ) -> Result<()> {
        let name = output
            .path()
            .file_name()
            .context(tr!("Missing filename.", "Der Dateiname fehlt."))?
            .to_string_lossy();
        const FAILED: &str = "Export abgebrochen, weil die Archivkopie nicht gespeichert werden konnte. Bitte freien Speicher und Schreibrechte prüfen und den Export wiederholen.";
        let tx = self.db.transaction().context(FAILED)?;
        Self::attach(&tx, id, e, &name, bytes).context(FAILED)?;
        Self::write(&tx, id, key, e).context(FAILED)?;
        output.write(bytes)?;
        tx.commit().context(
            tr!("File written, but could not save the in-app copy. Check free space and export again.", "Die Datei wurde geschrieben, die Kopie in der App konnte nicht gespeichert werden. Bitte freien Speicher prüfen und den Export wiederholen.")
        )?;
        Ok(())
    }

    pub fn version_file(&self, id: i64, file: &Attachment) -> Result<Vec<u8>> {
        self.db
            .query_row(
                "SELECT data FROM files WHERE id=? AND profile=? AND name=? AND length(data)=?",
                params![file.id, id, file.name, file.bytes],
                |row| row.get(0),
            )
            .context(tr!(
                "Saved file for this version missing. Check your backup.",
                "Die gespeicherte Datei zu dieser Fassung fehlt. Bitte eine Sicherung prüfen."
            ))
    }

    /// Nothing reached the form. Remove only this attempt, retaining all other versions.
    pub fn withdraw_form(
        &mut self,
        id: i64,
        key: &str,
        entry: &Entry,
        file: Option<&Attachment>,
        address: &str,
    ) -> Result<()> {
        let tx = self.db.transaction()?;
        forms::require_owner(&tx, id, key, address)?;
        Self::write(&tx, id, key, entry)?;
        if let Some(file) = file {
            tx.execute(
                "DELETE FROM files WHERE profile=? AND id=?",
                params![id, file.id],
            )?;
        }
        tx.execute("DELETE FROM attempts WHERE target=?", [target(address)])?;
        tx.commit()?;
        Ok(())
    }
}
