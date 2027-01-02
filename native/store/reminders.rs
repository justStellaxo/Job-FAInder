//! Small startup queries. Only the active profile loads a full workspace.
use super::*;

pub struct Reminder {
    pub profile: i64,
    pub name: String,
    pub key: String,
    pub title: String,
    pub company: String,
    pub status: String,
    pub follow_up: String,
    pub deadline: Option<chrono::NaiveDate>,
    pub next_task: String,
    pub appointments: Vec<Appointment>,
}

const LAST_PROFILE: &str = "last-profile";

pub(super) fn write_choice(dir: &Path, id: i64) -> Result<()> {
    crate::documents::write(&dir.join(LAST_PROFILE), id.to_string().as_bytes())
}

impl Store {
    /// This local preference contains only the numeric ID, never a profile name.
    pub fn remember_profile(&self, id: i64) -> Result<()> {
        write_choice(&self.dir, id)
    }

    pub fn last_profile(&self, available: &[(i64, String)]) -> i64 {
        let stored = || {
            let path = self.dir.join(LAST_PROFILE);
            let meta = path.symlink_metadata().ok()?;
            if !meta.is_file() || meta.len() > 20 {
                return None;
            }
            let id = std::fs::read_to_string(path)
                .ok()?
                .trim()
                .parse::<i64>()
                .ok()?;
            // Zero explicitly pauses selection after recovery, even when a
            // restored profile happens to reuse the previously active ID.
            (id == 0 || available.iter().any(|p| p.0 == id)).then_some(id)
        };
        stored().unwrap_or_else(|| available.first().map_or(0, |p| p.0))
    }

    /// Do not select another profile implicitly if any remaining profile might
    /// start a search. A malformed record also requires a deliberate choice.
    pub(crate) fn remaining_schedule(&self, removed: i64) -> Result<bool> {
        self.db
            .query_row(
                "SELECT EXISTS(SELECT 1 FROM profiles WHERE id<>? AND CASE
                 WHEN json_valid(data) THEN coalesce(json_extract(data,'$.schedule.hours'),0)<>0
                 ELSE 1 END)",
                [removed],
                |r| r.get(0),
            )
            .context(tr!(
                "Could not check scheduled searches. Profile kept.",
                "Geplante Suchen konnten nicht geprüft werden. Das Profil bleibt bestehen."
            ))
    }

    /// Rebuild the same groups without reading profile data, drafts, contact
    /// details, calendar locations, or the actual text of a note. A posting
    /// without its own reminder can still control the group's status or date.
    fn reminder_workspace(&self, id: i64) -> Result<Workspace> {
        let mut st = self.db.prepare_cached(
            "SELECT e.key, json_extract(e.data,'$.job.id'), json_extract(e.data,'$.job.source'),
                json_extract(e.data,'$.job.title'), json_extract(e.data,'$.job.company'),
                json_extract(e.data,'$.job.location'), json_extract(e.data,'$.job.url'),
                json_extract(e.data,'$.status'), json_extract(e.data,'$.follow_up'),
                json_extract(e.data,'$.next_task'),
                CASE WHEN json_extract(e.data,'$.notes')<>'' THEN 'x' ELSE '' END,
                coalesce(json_extract(e.data,'$.board'),'null'),
                coalesce(json_extract(e.data,'$.separate'),'[]'),
                coalesce(json_extract(e.data,'$.decision_revision'),0),
                coalesce(json_extract(e.data,'$.follow_up_revision'),0),
                coalesce(json_extract(e.data,'$.shared_follow_up'),'{}'),
                CASE WHEN json_array_length(e.data,'$.appointments')>0 THEN (
                    SELECT json_group_array(json_object(
                        -- -> preserves all 64 bits even above SQLite's signed integer range.
                        'uid', a.value -> '$.uid',
                        'time', coalesce(json_extract(a.value,'$.time'),''),
                        'title', coalesce(json_extract(a.value,'$.title'),'')
                    )) FROM json_each(e.data, '$.appointments') a
                ) ELSE '[]' END,
                coalesce(json_extract(e.data,'$.job.details.completed_excerpt'),0),
                json_extract(e.data,'$.job.details.expires'),
                coalesce(json_extract(e.data,'$.closed'),0),
                coalesce(json_extract(e.data,'$.initiative'),0),
                json_extract(e.data,'$.missing_since'),
                json_extract(e.data,'$.applied_job.title'),
                json_extract(e.data,'$.applied_job.company'),
                json_extract(e.data,'$.applied_job.source'),
                json_extract(e.data,'$.applied_job.id'),
                json_extract(e.data,'$.applied_job.url')
            FROM entries e WHERE e.profile=?",
        )?;
        let mut rows = st.query([id])?;
        let mut w = Workspace::default();
        while let Some(row) = rows.next()? {
            let text = |index: usize| {
                row.get::<_, Option<String>>(index)
                    .map(Option::unwrap_or_default)
            };
            let entry = Entry {
                job: Job {
                    id: text(1)?,
                    source: text(2)?,
                    title: text(3)?,
                    company: text(4)?,
                    location: text(5)?,
                    url: text(6)?,
                    details: Metadata {
                        completed_excerpt: row.get(17)?,
                        expires: text(18)?,
                        ..Default::default()
                    },
                    ..Default::default()
                },
                status: text(7)?,
                closed: row.get(19)?,
                initiative: row.get(20)?,
                missing_since: text(21)?,
                follow_up: text(8)?,
                next_task: text(9)?,
                notes: text(10)?,
                board: serde_json::from_str(row.get_ref(11)?.as_str()?)?,
                separate: serde_json::from_str(row.get_ref(12)?.as_str()?)?,
                decision_revision: row.get(13)?,
                follow_up_revision: row.get(14)?,
                shared_follow_up: serde_json::from_str(row.get_ref(15)?.as_str()?)?,
                appointments: serde_json::from_str(row.get_ref(16)?.as_str()?)?,
                // The old id and URL can resolve an employer even without a board.
                // Keep the live job separate for grouping and deadline checks.
                applied_job: if let Some(title) = row.get(22)? {
                    Some(Job {
                        title,
                        company: text(23)?,
                        source: text(24)?,
                        id: text(25)?,
                        url: text(26)?,
                        ..Default::default()
                    })
                } else {
                    None
                },
                ..Default::default()
            };
            w.entries.insert(row.get(0)?, entry);
        }
        // A single query also works for more keys than SQLite's parameter limit.
        let candidates = w.duplicate_candidates();
        if !candidates.is_empty() {
            let mut descriptions = self.db.prepare_cached(
                "SELECT e.key, json_extract(e.data,'$.job.description')
                 FROM json_each(?) keys JOIN entries e ON e.profile=? AND e.key=keys.value",
            )?;
            let mut selected =
                descriptions.query(params![serde_json::to_string(&candidates)?, id])?;
            while let Some(row) = selected.next()? {
                let key = row.get_ref(0)?.as_str()?;
                if let Some(e) = w.entries.get_mut(key) {
                    e.job.description = row.get::<_, Option<String>>(1)?.unwrap_or_default();
                }
            }
        }
        Ok(w)
    }

    pub fn other_reminders(&self, id: i64) -> Result<Vec<Reminder>> {
        let mut st = self.db.prepare(
            "SELECT p.id, p.name FROM profiles p WHERE p.id<>? AND EXISTS (
                SELECT 1 FROM entries e WHERE e.profile=p.id AND (
                    json_extract(e.data,'$.follow_up')<>''
                    OR json_array_length(e.data,'$.appointments')>0
                    OR json_extract(e.data,'$.job.details.expires')<>''))",
        )?;
        let mut rows = st.query([id])?;
        let mut out = Vec::new();
        while let Some(row) = rows.next()? {
            let profile = row.get(0)?;
            let name: String = row.get(1)?;
            let w = self.reminder_workspace(profile)?;
            for item in w.reminder_entries() {
                let e = item.entry;
                let (job, board) = w.task_posting(item.key);
                out.push(Reminder {
                    profile,
                    name: name.clone(),
                    key: item.key.to_owned(),
                    title: job.title.clone(),
                    company: job.reminder_employer(board).to_owned(),
                    status: item.status.to_owned(),
                    follow_up: item.follow_up.to_owned(),
                    deadline: item.deadline,
                    next_task: e.next_task.clone(),
                    appointments: e.appointments.clone(),
                });
            }
        }
        Ok(out)
    }

    /// Same order as read_profile. The run is identified within this profile only.
    pub fn dismiss_notice(&self, id: i64, position: usize) -> Result<()> {
        let count = self.db.execute(
            "UPDATE runs SET data=json_remove(data,'$.unread')
             WHERE id=(SELECT id FROM runs WHERE profile=? ORDER BY id DESC LIMIT 1 OFFSET ?)",
            params![id, position],
        )?;
        ensure!(
            count == 1,
            tr!("Search run not found.", "Suchlauf nicht gefunden.")
        );
        Ok(())
    }
}
