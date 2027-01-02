//! A target is locked across the entire workspace. Only the entry that
//! reserved it may record the outcome or withdraw that particular attempt.
use super::*;

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum FormOwner {
    Here,
    Other(i64, String),
    Ambiguous,
    Unassigned,
    Missing,
}

const CHANGED: &str =
    "Die Versandsperre hat sich geändert. Bitte die ursprüngliche Bewerbung prüfen.";
const UNREADABLE_LOCK: &str = "Die Versandsperre konnte keinem Profil sicher zugeordnet werden. Bitte die Profile und Sicherungen prüfen.";

fn owner(db: &Connection, id: i64, key: &str, address: &str) -> Result<FormOwner> {
    let wanted = target(address);
    if wanted.is_empty()
        || !db
            .prepare_cached("SELECT 1 FROM attempts WHERE target=?")?
            .exists([&wanted])?
    {
        return Ok(FormOwner::Missing);
    }
    // A status correction or removing archived files must not detach a lock.
    // Older entries only have the posting at handover. Never infer ownership
    // from a matching live URL or a shared posting key alone.
    let mut statement = db.prepare_cached(
        "SELECT profile,key,json_extract(data,'$.form_address'),data
         FROM entries WHERE coalesce(json_extract(data,'$.form_address'),'') <> ''
                      OR json_extract(data,'$.applied_job') IS NOT NULL",
    )?;
    let mut rows = statement.query([])?;
    let mut known = None;
    let mut legacy = None;
    while let Some(row) = rows.next()? {
        let saved: Option<String> = row.get(2)?;
        let slot = if let Some(exact) = saved.filter(|s| !s.is_empty()) {
            if target(&exact) != wanted {
                continue;
            }
            &mut known
        } else {
            let e: Entry = serde_json::from_str(row.get_ref(3)?.as_str()?)?;
            if !legacy_claim(&e)
                || crate::browser::reserved_address(&e).is_none_or(|s| target(&s) != wanted)
            {
                continue;
            }
            &mut legacy
        };
        let profile = row.get(0)?;
        let entry: String = row.get(1)?;
        *slot = Some(if slot.is_some() {
            FormOwner::Ambiguous
        } else if profile == id && entry == key {
            FormOwner::Here
        } else {
            FormOwner::Other(profile, entry)
        });
    }
    Ok(known.or(legacy).unwrap_or(FormOwner::Unassigned))
}

fn legacy_claim(e: &Entry) -> bool {
    if let Some(event) = e.activity.iter().rev().find(|a| {
        a.text.starts_with("Versandsperre aufgehoben")
            || a.text.starts_with("Für Browserassistenz bereitgestellt")
    }) {
        return event
            .text
            .starts_with("Für Browserassistenz bereitgestellt");
    }
    // A manually selected status in a new profile is not evidence that
    // this entry created an otherwise unassigned, workspace-wide lock.
    (e.status == "Versand prüfen"
        && !e
            .activity
            .iter()
            .any(|a| a.text.ends_with(" → Versand prüfen")))
        || e.channel == "Browserassistenz"
        || e.versions
            .iter()
            .any(|v| v.label.starts_with("Für Browserassistenz bereitgestellt"))
}

pub(super) fn require_owner(db: &Connection, id: i64, key: &str, address: &str) -> Result<()> {
    ensure!(
        owner(db, id, key, address).context(crate::language::label(UNREADABLE_LOCK))?
            == FormOwner::Here,
        CHANGED
    );
    Ok(())
}

impl Store {
    pub(crate) fn form_owner(&self, id: i64, key: &str, address: &str) -> Result<FormOwner> {
        owner(&self.db, id, key, address).context(crate::language::label(UNREADABLE_LOCK))
    }

    pub(crate) fn confirm_form(
        &mut self,
        id: i64,
        key: &str,
        entry: &Entry,
        address: &str,
    ) -> Result<()> {
        let tx = self.db.transaction()?;
        require_owner(&tx, id, key, address)?;
        Self::write(&tx, id, key, entry)?;
        tx.commit()?;
        Ok(())
    }

    /// Imports, profile deletion and older backups can leave only a target.
    /// A separate workspace-wide check may unlock it, never change a posting.
    pub(crate) fn clear_unassigned_form(&mut self, address: &str) -> Result<()> {
        let tx = self.db.transaction()?;
        ensure!(
            owner(&tx, 0, "", address).context(crate::language::label(UNREADABLE_LOCK))?
                == FormOwner::Unassigned,
            CHANGED
        );
        tx.execute("DELETE FROM attempts WHERE target=?", [target(address)])?;
        tx.commit()?;
        Ok(())
    }
}

#[test]
fn resolving_a_form_rechecks_the_stored_owner_before_either_write() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let mut db = Store::open(dir.path())?;
    let mut profile = Profile {
        name: "Nord".into(),
        ..Default::default()
    };
    let first = db.create(&profile)?;
    profile.name = "Süd".into();
    let second = db.create(&profile)?;
    let address = "https://jobs.lever.co/example/00000000-0000-4000-8000-000000000001";
    let key = "gemeinsam";
    let mut e = Entry {
        status: "Neu".into(),
        ..Default::default()
    };
    let fresh = e.clone();
    db.reserve(first, key, &mut e, &format!("{address}/apply"))?;
    assert_eq!(db.form_owner(first, key, address)?, FormOwner::Here);
    db.save_entry(first, key, &fresh)?;
    db.save_entry(second, key, &e)?;
    assert_eq!(
        db.form_owner(first, key, address)?,
        FormOwner::Other(second, key.into())
    );
    e.status = "Beworben".into();
    assert!(db.confirm_form(first, key, &e, address).is_err());
    assert!(db.withdraw_form(first, key, &e, None, address).is_err());
    assert!(db.clear_unassigned_form(address).is_err());
    assert!(db.locked(address)?);
    assert_eq!(db.load(first)?.entries[key].status, "Neu");
    assert_eq!(db.load(second)?.entries[key].status, "Versand prüfen");
    Ok(())
}
