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
    pub next_task: String,
    pub appointments: Vec<Appointment>,
}

const LAST_PROFILE: &str = "last-profile";

impl Store {
    /// This local preference contains only the numeric ID, never a profile name.
    pub fn remember_profile(&self, id: i64) -> Result<()> {
        crate::documents::write(&self.dir.join(LAST_PROFILE), id.to_string().as_bytes())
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
            available.iter().any(|p| p.0 == id).then_some(id)
        };
        stored().unwrap_or_else(|| available.first().map_or(0, |p| p.0))
    }

    /// Read only fields used by the reminders, without CVs, drafts or job descriptions.
    pub fn other_reminders(&self, id: i64) -> Result<Vec<Reminder>> {
        let mut st = self.db.prepare(
            "SELECT e.profile, p.name, e.key,
                json_extract(e.data,'$.job.title'), json_extract(e.data,'$.job.company'),
                json_extract(e.data,'$.status'), json_extract(e.data,'$.follow_up'),
                json_extract(e.data,'$.next_task'), json_extract(e.data,'$.appointments')
            FROM entries e JOIN profiles p ON p.id=e.profile
            WHERE e.profile<>? AND (json_extract(e.data,'$.follow_up')<>''
                OR json_array_length(e.data,'$.appointments')>0)",
        )?;
        let mut rows = st.query([id])?;
        let mut out = Vec::new();
        while let Some(row) = rows.next()? {
            let text = |index: usize| {
                row.get::<_, Option<String>>(index)
                    .map(Option::unwrap_or_default)
            };
            let appointments = row.get::<_, Option<String>>(8)?;
            out.push(Reminder {
                profile: row.get(0)?,
                name: row.get(1)?,
                key: row.get(2)?,
                title: text(3)?,
                company: text(4)?,
                status: text(5)?,
                follow_up: text(6)?,
                next_task: text(7)?,
                appointments: serde_json::from_str(appointments.as_deref().unwrap_or("[]"))?,
            });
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
        ensure!(count == 1, "Suchlauf nicht gefunden.");
        Ok(())
    }
}
