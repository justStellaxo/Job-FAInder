//! Device-local grants. A restored workspace never authorizes a folder or a query.
mod dashboard;
#[cfg(test)]
mod tests;

use super::*;
use crate::{advisor, background, mail::inbox};
use anyhow::Context;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{collections::BTreeMap, path::Path};

#[derive(Default, Serialize, Deserialize, Clone)]
#[serde(default)]
struct Config {
    background: bool,
    #[cfg(windows)]
    startup: bool,
    notify: bool,
    delivery_failed: bool,
    profiles: BTreeMap<i64, Plan>,
}

#[derive(Default, Serialize, Deserialize, Clone)]
#[serde(default)]
struct Plan {
    watches: BTreeMap<String, Watch>,
    learning: bool,
    mailbox: Option<Mailbox>,
    reminded: String,
}

#[derive(Default, Serialize, Deserialize, Clone)]
#[serde(default)]
struct Mailbox {
    dir: PathBuf,
    checked: i64,
    failed: bool,
    seen: BTreeSet<String>,
    messages: Vec<Note>,
}

#[derive(Serialize, Deserialize, Clone)]
struct Note {
    category: String,
    subject: String,
    key: Option<String>,
    leads: Vec<Job>,
}

#[derive(Default, Serialize, Deserialize, Clone)]
#[serde(default)]
struct Watch {
    approval: String,
    schedule: Schedule,
    failed: Vec<Source>,
    retry_at: Option<i64>,
    attempts: u8,
    day: String,
    checked: usize,
    fresh: Vec<String>,
}

fn signature(search: &SavedSearch) -> String {
    format!(
        "{:x}",
        Sha256::digest(serde_json::to_vec(search).expect("serializable search"))
    )
}

impl Watch {
    fn new(search: &SavedSearch) -> Result<Self> {
        ensure!(
            !search.sources.is_empty() && !search.query.trim().is_empty(),
            tr!(
                "First save a search with a role and sources.",
                "Bitte zuerst eine Suche mit Rolle und Quellen speichern."
            )
        );
        Ok(Self {
            approval: signature(search),
            schedule: Schedule {
                hours: 24,
                min_score: 60,
                last: 0,
            },
            ..Self::default()
        })
    }

    fn due(&self, now: i64) -> bool {
        self.retry_at.is_some_and(|t| t <= now) || schedule::due(&self.schedule, now)
    }

    fn start(&mut self, now: i64, search: &SavedSearch) -> Vec<Source> {
        if schedule::due(&self.schedule, now) {
            self.schedule.last = now;
            self.attempts = 0;
            self.retry_at = None;
            search.sources.clone()
        } else {
            self.attempts += 1;
            self.retry_at = None;
            self.failed.clone()
        }
    }

    fn finish(&mut self, now: i64, run: &Run, checked: usize) {
        self.failed.clone_from(&run.failed);
        self.retry_at = match (self.failed.is_empty(), self.attempts) {
            (false, 0) => Some(now + 300),
            (false, 1) => Some(now + 1800),
            _ => None,
        };
        let day = chrono::Local::now().date_naive().to_string();
        if self.day != day {
            self.day = day;
            self.checked = 0;
            self.fresh.clear();
        }
        self.checked += checked;
        self.fresh.extend(run.fresh.iter().cloned());
    }
}

impl Config {
    fn read(path: &Path) -> Result<Self> {
        if !path.try_exists()? {
            return Ok(Self::default());
        }
        Ok(serde_json::from_slice(&std::fs::read(path)?)?)
    }

    fn save(&self, path: &Path) -> Result<()> {
        let mut file = tempfile::NamedTempFile::new_in(path.parent().unwrap())?;
        serde_json::to_writer(&mut file, self)?;
        file.as_file().sync_all()?;
        file.persist(path).context(tr!(
            "Could not save automation settings.",
            "Automatik konnte nicht gespeichert werden."
        ))?;
        Ok(())
    }
}

struct Pending {
    id: i64,
    task: TaskKind,
}
enum TaskKind {
    Search {
        name: String,
        watch: Watch,
        events: Receiver<Event>,
        cancel: Arc<Cancellation>,
        batches: Vec<Event>,
    },
    Mail {
        messages: Receiver<Result<Vec<inbox::Message>>>,
    },
}

impl Drop for Pending {
    fn drop(&mut self) {
        if let TaskKind::Search { cancel, .. } = &self.task {
            cancel.stop_all();
        }
    }
}

#[derive(Default)]
pub(super) struct State {
    config: Config,
    pending: Option<Pending>,
    delivery: Option<Receiver<bool>>,
    next: i64,
    problem: String,
    unavailable: BTreeSet<i64>,
    pub(super) expanded: bool,
}

impl State {
    pub(super) fn load(db: &Store) -> Self {
        match Config::read(&db.automation_file()) {
            Ok(config) => Self {
                config,
                ..Default::default()
            },
            Err(_) => Self {
                problem: tr!(
                    "Cannot read automation settings. All permissions paused.",
                    "Automatik-Datei nicht lesbar. Alle Freigaben sind pausiert."
                )
                .into(),
                ..Default::default()
            },
        }
    }
    fn running(&self) -> bool {
        let c = &self.config;
        c.notify
            || c.profiles
                .values()
                .any(|p| !p.watches.is_empty() || p.mailbox.is_some())
    }
    pub(super) fn wake(&self, ctx: &egui::Context) {
        if self.pending.is_some() || self.delivery.is_some() {
            ctx.request_repaint_after(Duration::from_millis(300));
        } else if self.running() {
            ctx.request_repaint_after(Duration::from_secs(30));
        }
    }
}

fn picks(w: &Workspace, p: &Profile, keys: &[String], learning: bool) -> Vec<advisor::Pick> {
    let filter = Filter {
        text: p.result_text.clone(),
        criteria: p.criteria.clone(),
        radius: p.radius,
        require_region: p.require_region,
        region: p.region.clone(),
        ..Default::default()
    };
    let matcher = filter.matcher();
    advisor::shortlist(w, p, keys, learning)
        .into_iter()
        .filter(|pick| matcher.includes(&w.entries[&pick.key]))
        .collect()
}

impl App {
    pub(crate) fn background_enabled(&self) -> bool {
        self.automation.config.background
    }

    fn configure(&mut self, change: impl FnOnce(&mut Config)) -> Result<()> {
        let mut next = self.automation.config.clone();
        change(&mut next);
        next.save(&self.db.automation_file())?;
        self.automation.config = next;
        self.automation.next = 0;
        self.automation.problem.clear();
        Ok(())
    }

    pub(super) fn revoke(&mut self, id: Option<i64>) -> Result<()> {
        self.automation
            .unavailable
            .retain(|bad| id.is_some_and(|id| id != *bad));
        if id.is_none_or(|id| self.automation.pending.as_ref().is_some_and(|p| p.id == id)) {
            self.automation.pending = None;
        }
        if !self.automation.config.profiles.is_empty()
            || (id.is_none() && self.automation.config.notify)
        {
            self.configure(|config| match id {
                Some(id) => {
                    config.profiles.remove(&id);
                }
                None => {
                    config.profiles.clear();
                    config.notify = false;
                }
            })?;
        }
        Ok(())
    }

    pub(super) fn forget_watch(&mut self, name: &str) -> Result<()> {
        let id = self.id;
        if self
            .automation
            .config
            .profiles
            .get(&id)
            .is_some_and(|p| p.watches.contains_key(name))
        {
            self.configure(|c| {
                c.profiles.get_mut(&id).unwrap().watches.remove(name);
            })?;
            if self.automation.pending.as_ref().is_some_and(|p| {
                p.id == id && matches!(&p.task,TaskKind::Search{name:n,..} if n==name)
            }) {
                self.automation.pending = None;
            }
        }
        Ok(())
    }

    fn ping(&mut self) {
        if !self.automation.config.notify || self.automation.delivery.is_some() {
            return;
        }
        let (tx, rx) = mpsc::channel();
        self.automation.delivery = Some(rx);
        std::thread::spawn(move || {
            let _ = tx.send(background::notify().is_ok());
        });
    }

    pub(crate) fn automatic_tick(&mut self) {
        let now = chrono::Utc::now().timestamp();
        if self.smoke
            || self.busy()
            || self.closing
            || self.data.transfer.is_some()
            || now < self.automation.next
        {
            return;
        }
        if let Err(e) = self.tick(now) {
            self.automation.problem =
                tr_format!("Automation paused · {e}", "Automatik pausiert · {e}");
            self.automation.next = now + 60;
        }
    }

    fn tick(&mut self, now: i64) -> Result<()> {
        if let Some(rx) = &self.automation.delivery {
            match rx.try_recv() {
                Err(mpsc::TryRecvError::Empty) => {}
                result => {
                    self.automation.delivery = None;
                    let failed = !matches!(result, Ok(true));
                    if failed != self.automation.config.delivery_failed {
                        self.configure(|c| c.delivery_failed = failed)?;
                    }
                }
            }
        }
        if let Some(mut pending) = self.automation.pending.take() {
            if !self.finish_pending(&mut pending, now)? {
                self.automation.pending = Some(pending);
            }
            return Ok(());
        }
        self.automation.next = now + 30;
        if !self.automation.running() {
            return Ok(());
        }
        self.check_deadlines()?;
        for (&id, plan) in &self.automation.config.profiles {
            if !self.profiles.iter().any(|p| p.0 == id) {
                continue;
            }
            let due_mail = plan.mailbox.as_ref().filter(|mail| {
                now.saturating_sub(mail.checked) >= 300 || mail.checked > now + 3600
            });
            if due_mail.is_none() && !plan.watches.values().any(|watch| watch.due(now)) {
                continue;
            }
            // One unreadable profile must not starve the remaining queue.
            let loaded;
            let profile = if id == self.id {
                &self.w.profile
            } else {
                let Ok(w) = self.db.load(id) else {
                    self.automation.unavailable.insert(id);
                    continue;
                };
                loaded = w;
                &loaded.profile
            };
            self.automation.unavailable.remove(&id);
            if let Some(mail) = due_mail {
                let (dir, seen) = (mail.dir.clone(), mail.seen.clone());
                let (tx, messages) = mpsc::channel();
                std::thread::spawn(move || {
                    let _ = tx.send(inbox::scan(&dir, &seen));
                });
                self.automation.pending = Some(Pending {
                    id,
                    task: TaskKind::Mail { messages },
                });
                self.automation.next = 0;
                break;
            }
            for (name, watch) in &plan.watches {
                if !watch.due(now) {
                    continue;
                }
                let Some(search) = profile
                    .saved_searches
                    .get(name)
                    .filter(|s| signature(s) == watch.approval)
                else {
                    continue;
                };
                let mut watch = watch.clone();
                let sources = watch.start(now, search);
                let cancel = Arc::new(Cancellation::new(&sources));
                let stop = cancel.clone();
                let (tx, events) = mpsc::channel();
                let adzuna = if sources.iter().any(|s| s.name == "Adzuna") {
                    self.finder.access().cloned()
                } else {
                    None
                };
                let request = Request {
                    sources,
                    query: search.query.clone(),
                    region: search.region.clone(),
                    local_url: self.local_url.clone(),
                    feeds: self.feeds.clone(),
                    employers: search.employers.clone(),
                    adzuna,
                };
                std::thread::spawn(move || request.execute(tx, stop));
                self.automation.pending = Some(Pending {
                    id,
                    task: TaskKind::Search {
                        name: name.clone(),
                        watch,
                        events,
                        cancel,
                        batches: vec![],
                    },
                });
                self.automation.next = 0;
                return Ok(());
            }
        }
        Ok(())
    }

    fn check_deadlines(&mut self) -> Result<()> {
        if !self.automation.config.notify {
            return Ok(());
        }
        let today = chrono::Local::now().date_naive();
        let date = today.to_string();
        let mut ids = Vec::new();
        for (id, _) in &self.profiles {
            if self
                .automation
                .config
                .profiles
                .get(id)
                .is_some_and(|p| p.reminded == date)
            {
                continue;
            }
            let due = if *id == self.id {
                reminders::has_due(&self.w, today)
            } else {
                self.reminders.other_due(*id, today)
            };
            if due {
                ids.push(*id);
            }
        }
        if !ids.is_empty() {
            self.configure(|c| {
                for id in ids {
                    c.profiles.entry(id).or_default().reminded.clone_from(&date)
                }
            })?;
            self.ping();
        }
        Ok(())
    }

    fn finish_pending(&mut self, pending: &mut Pending, now: i64) -> Result<bool> {
        let id = pending.id;
        match &mut pending.task {
            TaskKind::Mail { messages } => {
                let received = match messages.try_recv() {
                    Ok(result) => result,
                    Err(mpsc::TryRecvError::Empty) => return Ok(false),
                    Err(_) => Err(anyhow!(tr!(
                        "Folder check interrupted",
                        "Ordnerprüfung unterbrochen"
                    ))),
                };
                let Some(mut mail) = self
                    .automation
                    .config
                    .profiles
                    .get(&id)
                    .and_then(|p| p.mailbox.clone())
                else {
                    return Ok(true);
                };
                mail.checked = now;
                mail.failed = received.is_err();
                let mut important = false;
                if let Ok(messages) = received
                    && !messages.is_empty()
                {
                    let loaded;
                    let w = if self.id == id {
                        &self.w
                    } else {
                        loaded = self.db.load(id)?;
                        &loaded
                    };
                    for m in messages {
                        if !mail.seen.insert(m.id.clone()) {
                            continue;
                        }
                        let key = m.matched(w);
                        let category = match m.kind {
                            inbox::Kind::Invitation => {
                                important = true;
                                "Einladung"
                            }
                            inbox::Kind::Rejection => "Absage",
                            inbox::Kind::Alert => "Jobalarm",
                        };
                        mail.messages.insert(
                            0,
                            Note {
                                category: category.into(),
                                subject: m.subject.chars().take(180).collect(),
                                key,
                                leads: m.leads.iter().take(25).map(|l| l.job()).collect(),
                            },
                        );
                    }
                    mail.messages.truncate(100);
                }
                self.configure(|c| c.profiles.entry(id).or_default().mailbox = Some(mail))?;
                if important {
                    self.ping();
                }
            }
            TaskKind::Search {
                name,
                watch,
                events,
                batches,
                ..
            } => {
                loop {
                    match events.try_recv() {
                        Ok(batch @ Event::Batch(..)) => batches.push(batch),
                        Ok(Event::Finished(_)) | Err(mpsc::TryRecvError::Disconnected) => break,
                        Ok(_) => {}
                        Err(mpsc::TryRecvError::Empty) => return Ok(false),
                    }
                }
                let Some(plan) = self.automation.config.profiles.get(&id) else {
                    return Ok(true);
                };
                if plan
                    .watches
                    .get(name)
                    .is_none_or(|w| w.approval != watch.approval)
                {
                    return Ok(true);
                }
                // Changing the interval or threshold during a download must survive its completion.
                let current = &plan.watches[name].schedule;
                watch.schedule.hours = current.hours;
                watch.schedule.min_score = current.min_score;
                let learning = plan.learning;
                if id == self.id {
                    self.save_all()?;
                }
                // Reload after network I/O so that edits made during the request win.
                // Keep the live workspace unchanged until the transaction commits.
                let mut w = self.db.load(id)?;
                let Some(search) = w
                    .profile
                    .saved_searches
                    .get(name)
                    .filter(|s| signature(s) == watch.approval)
                    .cloned()
                else {
                    return Ok(true);
                };
                let mut p = w.profile.clone();
                p.schedule = watch.schedule.clone();
                let sources = if watch.attempts == 0 {
                    search.sources.clone()
                } else {
                    watch.failed.clone()
                };
                search.apply(&mut p);
                let mut run = Run {
                    time: chrono::Local::now().format("%d.%m.%Y %H:%M").to_string(),
                    query: format!("{name} · {} · {}", p.query, p.region),
                    scheduled: true,
                    ..Default::default()
                };
                let checked =
                    incoming::automated(&mut w, &mut p, &mut run, sources, std::mem::take(batches));
                let matching = picks(&w, &p, &run.fresh, learning);
                run.notice = Some(RunNotice {
                    matching: matching.len(),
                    min_score: p.schedule.min_score,
                    hints: matching
                        .iter()
                        .filter(|pick| w.entries[&pick.key].job.excerpt())
                        .count(),
                });
                run.unread = !matching.is_empty();
                let notify = run.unread || (!run.failed.is_empty() && watch.attempts == 2);
                watch.finish(now, &run, checked);
                w.rerank();
                self.db.write_run(id, Some(&w), &run, &w.changes.touched)?;
                if self.id == id {
                    w.changes = Changes::default();
                    w.runs.insert(0, run);
                    for old in w.runs.iter_mut().filter(|r| r.unread).skip(3) {
                        old.unread = false;
                    }
                    self.filter.run = self.filter.run.map(|i| i + 1);
                    self.view.prepend_run();
                    self.view.basis = None;
                    self.detail.invalidate();
                    self.comparison = None;
                    self.include_cv = false;
                    self.schedule = schedule::State::load(&w);
                    self.w = w;
                } else {
                    self.reminders = reminders::State::load(&self.db, self.id, self.profiles.len());
                }
                self.configure(|c| {
                    c.profiles
                        .entry(id)
                        .or_default()
                        .watches
                        .insert(name.clone(), watch.clone());
                })?;
                if notify {
                    self.ping();
                }
            }
        }
        Ok(true)
    }
}
