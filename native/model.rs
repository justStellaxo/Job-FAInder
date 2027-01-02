mod duplicates;
mod facts;
pub mod geo;
mod labels;
mod matching;
mod mode;
mod professions;
mod rank;
pub mod salary;

pub use facts::LEVELS;
pub use labels::LANGUAGES;
pub use matching::{fold, negated};
pub use mode::Mode;
pub use rank::rules;
use serde::{Deserialize, Serialize};
use std::{
    cell::RefCell,
    collections::{BTreeMap, BTreeSet, HashMap},
};

#[derive(Default, Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Job {
    pub id: String,
    pub source: String,
    pub title: String,
    pub company: String,
    pub location: String,
    pub description: String,
    pub url: String,
    pub remote: bool,
    #[serde(default)]
    pub work_mode: Option<Mode>,
    #[serde(default)]
    pub details: Metadata,
}

#[derive(Default, Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Metadata {
    /// Full text confirmed by the user, with the original provider and its credit.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub completed_excerpt: bool,
    /// The latest board response contained no text. Keep the last known one.
    pub retained_description: bool,
    /// Some providers default a missing remote flag to office. It is not a
    /// location requirement unless the text or a separate workplace field agrees.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub inferred_office: bool,
    pub published: String,
    pub expires: String,
    pub contract: String,
    pub language: String,
    pub salary: String,
    /// Last change according to the source.
    pub updated: String,
    /// Experience level as named by the source.
    pub level: String,
    /// Address for applications named in the posting.
    pub email: String,
}

impl Metadata {
    pub fn expired(&self) -> bool {
        parse_date(&self.expires).is_some_and(|d| d < chrono::Local::now().date_naive())
    }

    pub fn summary(&self) -> String {
        self.fields(&self.expires)
    }

    fn fields(&self, expires: &str) -> String {
        let deadline = if self.expired() {
            tr!("Expired on", "Abgelaufen seit")
        } else {
            tr!("Deadline", "Frist")
        };
        [
            (tr!("Posted", "Veröffentlicht"), self.published.as_str()),
            (
                tr!("Updated by source", "Aktualisiert laut Quelle"),
                &self.updated,
            ),
            (deadline, expires),
            (tr!("Contract", "Vertrag"), &self.contract_label()),
            (tr!("Language", "Sprache"), &self.language_label()),
            (
                tr!("Pay according to source", "Vergütung laut Quelle"),
                &self.salary_label(),
            ),
        ]
        .into_iter()
        .filter(|(_, s)| !s.is_empty())
        .map(|(k, v)| format!("{k}: {v}"))
        .collect::<Vec<_>>()
        .join("  ·  ")
    }
}

/// ISO dates as delivered by the sources and German dates as typed by people.
pub fn parse_date(s: &str) -> Option<chrono::NaiveDate> {
    ["%Y-%m-%d", "%d.%m.%Y"]
        .iter()
        .find_map(|f| chrono::NaiveDate::parse_from_str(s.trim(), f).ok())
        .filter(|d| (1900..=2200).contains(&chrono::Datelike::year(d)))
}

#[derive(Clone, Debug, Eq, PartialEq, Hash, Serialize, Deserialize)]
pub struct Source {
    pub name: String,
    pub board: String,
}

impl Source {
    pub fn new(name: &str, board: &str) -> Self {
        Self {
            name: name.into(),
            board: board.trim().into(),
        }
    }
    pub fn label(&self) -> String {
        format!("{} {}", self.name, self.board).trim().into()
    }
}

#[derive(Default, Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Profile {
    pub name: String,
    pub query: String,
    pub region: String,
    pub skills: String,
    pub exclude: String,
    /// New searches require at least one full alternative. Preserve older
    /// snapshots until the person edits the terms or starts a live search.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub targeted: bool,
    pub require_title: bool,
    pub require_region: bool,
    pub remote: bool,
    pub sources: Vec<Source>,
    pub cv: String,
    pub confirmed: Vec<String>,
    pub criteria: Criteria,
    /// Local result filters. Never part of a provider query or the application list.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub result_text: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub result_stage: String,
    /// Radius in km around the places in `region`; 0 compares names only.
    pub radius: u32,
    pub contact: Contact,
    /// Original CV file, handed over unchanged on request.
    pub cv_file: Option<Attachment>,
    /// Certificates and further documents, offered for every application.
    pub documents: Vec<Attachment>,
    pub schedule: Schedule,
    /// Employer names by source label, for boards that only deliver their id.
    pub employers: BTreeMap<String, String>,
    /// Fingerprint of the rules behind the saved scores; 0 asks for a new ranking.
    pub ranked: u64,
    /// Named settings in this profile, with no reference to a job or run.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub saved_searches: BTreeMap<String, SavedSearch>,
}

/// An allowlist, so a new profile field can never become part of a saved search
/// by accident. Confirmed CV skills stay with the current applicant.
#[derive(Default, Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct SavedSearch {
    pub query: String,
    pub region: String,
    pub radius: u32,
    pub skills: String,
    pub exclude: String,
    /// New searches require at least one full alternative. Preserve older
    /// snapshots until the person edits the terms or starts a live search.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub targeted: bool,
    pub require_title: bool,
    pub require_region: bool,
    pub remote: bool,
    pub sources: Vec<Source>,
    pub employers: BTreeMap<String, String>,
    pub criteria: Criteria,
    pub result_text: String,
    pub result_stage: String,
}

impl SavedSearch {
    pub fn capture(p: &Profile) -> Self {
        Self {
            query: p.query.clone(),
            region: p.region.clone(),
            radius: p.radius,
            skills: p.skills.clone(),
            exclude: p.exclude.clone(),
            targeted: p.targeted,
            require_title: p.require_title,
            require_region: p.require_region,
            remote: p.remote,
            sources: p.sources.clone(),
            employers: p.employers.clone(),
            criteria: p.criteria.clone(),
            result_text: p.result_text.clone(),
            result_stage: p.result_stage.clone(),
        }
    }

    pub fn apply(self, p: &mut Profile) {
        p.query = self.query;
        p.region = self.region;
        p.radius = self.radius;
        p.skills = self.skills;
        p.exclude = self.exclude;
        p.targeted = self.targeted;
        p.require_title = self.require_title;
        p.require_region = self.require_region;
        p.remote = self.remote;
        p.sources = self.sources;
        p.employers = self.employers;
        p.criteria = self.criteria;
        p.result_text = self.result_text;
        p.result_stage = self.result_stage;
    }
}

/// Applicant details for documents and forms. Never sent anywhere without a click.
#[derive(Default, Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Contact {
    pub first: String,
    pub last: String,
    pub email: String,
    pub phone: String,
    pub street: String,
    pub city: String,
    pub website: String,
}

/// A file in the table `files`.
#[derive(Default, Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Attachment {
    pub id: i64,
    pub name: String,
    pub bytes: u64,
}

/// Repeated searches while the app is open. Off by default.
#[derive(Default, Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Schedule {
    /// Interval in hours; 0 is off.
    pub hours: u32,
    /// Only jobs from this match on count for the notice.
    pub min_score: u32,
    /// Unix time of the last scheduled run.
    pub last: i64,
}

/// Optional alphabetical order for results. Older profiles only store `newest`.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub enum Alphabetical {
    Title,
    Company,
}

/// Result filters that are kept with the profile.
#[derive(Default, Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Criteria {
    pub remote: bool,
    /// Require the Remote class even when missing values are allowed.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub remote_only: bool,
    /// Exclude postings known to be closed, missing or past their deadline.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub active_only: bool,
    pub source: String,
    pub days: u32,
    pub since: String,
    pub hours: String,
    pub contract: String,
    pub language: String,
    pub min_salary: String,
    pub currency: String,
    pub with_salary: bool,
    pub hide_missing: bool,
    pub newest: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub alphabetical: Option<Alphabetical>,
    pub min_score: u32,
    pub show_ignored: bool,
    pub level: String,
}

/// Bind a saved answer to its inputs without copying a CV or a session key.
/// The two providers both trim the outer whitespace before sending a text.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AnswerSource {
    pub glimmer: bool,
    job: [u8; 32],
    cv: Option<[u8; 32]>,
}

impl AnswerSource {
    fn fingerprint(text: &str) -> [u8; 32] {
        use sha2::{Digest, Sha256};
        Sha256::digest(text.trim().as_bytes()).into()
    }

    pub fn new(glimmer: bool, job: &str, cv: Option<&str>) -> Self {
        Self {
            glimmer,
            job: Self::fingerprint(job),
            cv: cv.map(Self::fingerprint),
        }
    }

    pub fn used_cv(&self) -> bool {
        self.cv.is_some()
    }

    pub fn changes(&self, job: &str, cv: &str) -> (bool, bool) {
        (
            self.job != Self::fingerprint(job),
            self.cv
                .is_some_and(|previous| previous != Self::fingerprint(cv)),
        )
    }
}

#[derive(Default, Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Entry {
    pub job: Job,
    /// The original source fields, kept apart from the text supplied by the user.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub original_hint: Option<Box<Job>>,
    /// Preserve a manually corrected location until the source reports a new one.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub corrected_location: bool,
    /// Derived only from the public posting, never from the user's profile.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub extracted: Option<facts::Extracted>,
    /// Profile-dependent. Rebuild on every change of text or skills, including CV removal.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub matching: Option<rank::Basis>,
    pub status: String,
    pub notes: String,
    /// Relative order of explicit decisions and tracker edits within a duplicate group.
    /// The two may be on different postings when an application used another source.
    pub decision_revision: u64,
    pub tracking_revision: u64,
    /// Edits to the date or task only. Editing a note must never revive an old date.
    pub follow_up_revision: u64,
    /// Follow-ups superseded by this shared edit, by source key and revision.
    /// They remain available if the jobs are split or edited independently.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub shared_follow_up: BTreeMap<String, u64>,
    pub draft: String,
    pub follow_up: String,
    /// Assigned on first export. Another profile can track the same job independently.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub follow_up_uid: Option<u64>,
    /// What to do on the follow-up date. Can also be recorded before a date is known.
    pub next_task: String,
    pub score: u32,
    pub reasons: Vec<String>,
    pub board: Option<Source>,
    pub research: Vec<Reference>,
    pub first_seen: String,
    pub last_seen: String,
    pub applied_on: String,
    pub channel: String,
    pub activity: Vec<Activity>,
    /// Unchanged copies of the drafts that left the app.
    pub versions: Vec<Version>,
    /// Cover letter for this posting.
    pub letter: String,
    /// Editable local message. Export paths and the assembled attachment are not part of this draft.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub mail_draft: Option<MailDraft>,
    /// Ids of the profile documents chosen for this application.
    pub documents: Vec<i64>,
    pub people: Vec<Person>,
    pub appointments: Vec<Appointment>,
    /// The posting as it was when the application left the app.
    pub applied_job: Option<Job>,
    /// Supplements to the monthly proof only. Neither the live job nor its
    /// application snapshot is edited when a missing field is filled in.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub proof_company: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub proof_title: String,
    /// Exact form used for the last reservation. A listing may move afterwards.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub form_address: String,
    /// Application without an advertised job.
    pub initiative: bool,
    /// Last answer of the optional analysis.
    pub analysis: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub analysis_source: Option<Box<AnswerSource>>,
    /// Last answer of the optional interview preparation.
    pub interview: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub interview_source: Option<Box<AnswerSource>>,
    /// Requested documents and details the user ticked as available.
    pub ready: Vec<String>,
    /// Day on which title or text changed after the first run.
    pub changed_on: String,
    /// Last change to a previously known location, salary or deadline.
    pub details_changed_on: String,
    /// A board still returned this posting, marked closed or past its deadline.
    pub closed: bool,
    /// Day since which a complete run of the source no longer contained the job.
    pub missing_since: String,
    /// Keys the user declared to be different jobs.
    pub separate: Vec<String>,
    /// Where the user found a job entered by hand.
    pub origin: String,
    /// Day and answer of the last question whether the job is still listed.
    pub checked: String,
}

#[derive(Default, Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct MailDraft {
    pub to: String,
    pub subject: String,
    pub body: String,
}

#[derive(Default, Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Person {
    pub name: String,
    pub role: String,
    pub email: String,
    pub phone: String,
}

#[derive(Default, Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Appointment {
    /// Persistent calendar event ID. Old entries use their original ID on first edit.
    pub uid: Option<u64>,
    /// Local time, "2027-01-15 10:30".
    pub time: String,
    pub title: String,
    pub place: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Activity {
    pub time: String,
    pub text: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Version {
    /// A separate copy of the exact output. Older versions only have the text.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub file: Option<Attachment>,
    pub time: String,
    pub label: String,
    pub text: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Reference {
    pub title: String,
    pub url: String,
    pub snippet: String,
}

pub fn application_status(status: &str) -> bool {
    matches!(
        status,
        "Versand prüfen"
            | "Beworben"
            | "Gespräch"
            | "Angebot"
            | "Absage"
            | "Zurückgezogen"
            | "Keine Antwort"
    )
}

pub const STAGES: &[&str] = &[
    "Neu",
    "Merkliste",
    "In Arbeit",
    "Versand prüfen",
    "Beworben",
    "Gespräch",
    "Angebot",
    "Absage",
    "Zurückgezogen",
    "Keine Antwort",
    "Ignoriert",
];

#[derive(Default, Debug, Serialize, Deserialize)]
pub struct Run {
    pub time: String,
    pub query: String,
    pub logs: Vec<String>,
    pub failed: Vec<Source>,
    #[serde(default)]
    pub ok: Vec<Source>,
    /// Local time of each successful feed download, keyed by source label.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub fetched: BTreeMap<String, String>,
    pub keys: Vec<String>,
    /// Sorted keys, one per group first seen in this run.
    #[serde(default)]
    pub fresh: Vec<String>,
    #[serde(default)]
    pub excluded: Vec<Exclusion>,
    /// Started by the schedule instead of a click.
    #[serde(default)]
    pub scheduled: bool,
    /// Only a new scheduled run that met the threshold can set this flag.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub unread: bool,
    /// The original decision survives reranking without retaining the profile.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub notice: Option<RunNotice>,
}

#[derive(Default, Debug, Clone, Copy, Serialize, Deserialize)]
pub struct RunNotice {
    pub min_score: u32,
    pub matching: usize,
    pub hints: usize,
}

/// Jobs left out for the same reason. Only some titles are kept.
#[derive(Default, Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Exclusion {
    pub reason: String,
    pub count: usize,
    pub examples: Vec<String>,
}

impl Run {
    pub fn lists(&self, key: &str, only_fresh: bool) -> bool {
        self.keys.binary_search_by(|k| k.as_str().cmp(key)).is_ok()
            && (!only_fresh || self.fresh.binary_search_by(|k| k.as_str().cmp(key)).is_ok())
    }

    pub fn exclude(&mut self, reason: String, title: String) {
        let at = self.excluded.iter().position(|x| x.reason == reason);
        let at = at.unwrap_or_else(|| {
            self.excluded.push(Exclusion {
                reason,
                ..Default::default()
            });
            self.excluded.len() - 1
        });
        let group = &mut self.excluded[at];
        group.count += 1;
        if group.examples.len() < 5 {
            group.examples.push(title);
        }
    }
}

#[derive(Default)]
pub struct Workspace {
    pub profile: Profile,
    pub entries: BTreeMap<String, Entry>,
    pub runs: Vec<Run>,
    pub ids: Ids,
    pub changes: Changes,
    /// Cache of `groups()`.
    pub groups: RefCell<duplicates::Groups>,
}

/// What `add` and `compare` did since the last save.
#[derive(Default)]
pub struct Changes {
    pub touched: BTreeSet<String>,
    pub fresh: Vec<String>,
    /// Reason and title of jobs the profile excludes.
    pub excluded: Vec<(String, String)>,
}

/// External IDs may be local to a single employer. For URL-only IDs
/// the listing key also accounts for the title, employer and location.
#[derive(PartialEq, Eq, Hash)]
struct PostingId {
    provider: String,
    board: String,
    external: String,
}

impl PostingId {
    /// Revision 0008 used "board-id". Only translate IDs corroborated by
    /// both the provider's own URL and its exact path to the same posting.
    fn legacy(job: &Job) -> Option<String> {
        if !matches!(job.source.as_str(), "Greenhouse" | "Lever" | "Lever EU")
            || !job.id.contains('-')
        {
            return None;
        }
        let source = crate::sources::detect(&job.url).filter(|s| s.name == job.source)?;
        let external = job.id.strip_prefix(&source.board)?.strip_prefix('-')?;
        let url = web_url(&job.url)?;
        let parts: Vec<_> = url.path().trim_end_matches('/').split('/').collect();
        let agrees = match (source.name.as_str(), parts.as_slice()) {
            ("Greenhouse", ["", _, "jobs", id]) | ("Lever" | "Lever EU", ["", _, id]) => {
                *id == external
            }
            _ => false,
        };
        agrees.then(|| format!("{}:{}:{external}", source.name, source.board))
    }

    fn new(job: &Job, source: Option<&Source>) -> Self {
        // The current readers already prefix their IDs with "provider:board:".
        // Such IDs also identify imported entries without a stored Source.
        let scoped = job
            .id
            .split_once(':')
            .is_some_and(|(provider, rest)| provider == job.source && rest.contains(':'));
        Self {
            provider: job.source.clone(),
            board: source
                .filter(|_| !scoped && job.employer_board(source))
                .map(|s| s.board.clone())
                .unwrap_or_default(),
            external: if source.is_none()
                && !scoped
                && let Some(id) = Self::legacy(job)
            {
                id
            } else {
                job.listing_id().into_owned()
            },
        }
    }
}

/// Finds entries by source and external id. Rebuilt when entries were added elsewhere.
#[derive(Default)]
pub struct Ids {
    keys: HashMap<PostingId, String>,
    entries: usize,
}

impl Ids {
    fn resolve(&mut self, entries: &BTreeMap<String, Entry>, job: &Job, id: &PostingId) -> String {
        if self.entries != entries.len() {
            self.keys = entries
                .iter()
                .map(|(key, e)| (PostingId::new(&e.job, e.board.as_ref()), key.clone()))
                .collect();
            // Completing a web result preserves its original identity.
            // Its storage key may already be a secondary one at the URL.
            for (key, entry) in entries {
                if entry.job.source == "Manuell"
                    && let Some(hint) = entry.original_hint.as_deref()
                {
                    self.keys
                        .entry(PostingId::new(hint, None))
                        .or_insert_with(|| key.clone());
                }
            }
            self.entries = entries.len();
        }
        // A posting can move to a URL already held by a different vacancy.
        // Look up its own entry first, even if the URL is occupied.
        if let Some(key) = self.keys.get(id)
            && entries.contains_key(key)
        {
            return key.clone();
        }
        let key = job.key();
        let Some(old) = entries.get(&key) else {
            return key;
        };
        // Manual entries and web hints follow their existing protection and
        // completion rules. Independent listings keep both origins or IDs.
        let independent = job.independent_listing() && old.job.independent_listing();
        if !independent && !old.job.link_conflicts(job) && !old.unresolved_heading(job) {
            return key;
        }
        let base = format!("posting:{}:{}:{}", id.provider, id.board, id.external);
        let mut free = base.clone();
        let mut n = 1;
        while entries.contains_key(&free) {
            n += 1;
            free = format!("{base}:{n}");
        }
        free
    }
}

pub fn web_url(s: &str) -> Option<url::Url> {
    let url = url::Url::parse(s).ok()?;
    (matches!(url.scheme(), "https" | "http")
        && url.host_str().is_some()
        && url.username().is_empty()
        && url.password().is_none())
    .then_some(url)
}

pub fn target(s: &str) -> String {
    let Some(url) = web_url(s) else {
        return String::new();
    };
    let host = url.host_str().unwrap().trim_start_matches("job-");
    let path = url
        .path()
        .trim_end_matches('/')
        .trim_end_matches("/apply")
        .trim_end_matches("/application");
    format!("{host}{path}").to_lowercase()
}

/// "#/job/123" or "#job-4711", but not "#apply", "#section-2" or a text marker.
pub(crate) fn names_job(fragment: &str) -> bool {
    let path = fragment.trim_start_matches('!');
    let digits = path.chars().filter(char::is_ascii_digit).count();
    !path.starts_with(":~:")
        && !path.contains("utm_")
        && (digits > 2 || path.starts_with('/') && path.trim_matches('/').contains('/'))
}

impl Job {
    fn web_excerpt(&self) -> bool {
        self.excerpt() && matches!(self.source.as_str(), "SearXNG" | "Websuche")
    }

    /// Older web snippets may mention the place only in the headline or
    /// in a labelled field. Never rewrite a saved posting or application.
    pub fn effective_location(&self) -> std::borrow::Cow<'_, str> {
        if self.location.trim().is_empty()
            && self.web_excerpt()
            && let Some(place) = crate::sources::web_place(&self.title, &self.description)
        {
            return place.into();
        }
        self.location.as_str().into()
    }

    pub fn individual_posting(&self) -> bool {
        !self.web_excerpt()
            || crate::sources::web_listing(&self.url, &self.title, &self.description)
    }

    /// Separate postings on a single page have a local id, never a made-up URL.
    pub fn page_item(&self) -> bool {
        self.source == "Manuell" && self.id.starts_with("page:")
    }

    pub fn page_reference(&self) -> Option<&str> {
        self.page_item().then_some(())?;
        self.id.splitn(3, ':').nth(2)
    }

    /// Only a scoped board identifier can prove that a posting has moved.
    /// Two different such IDs stay distinct even on a shared landing page.
    pub(crate) fn same_board_posting(&self, other: &Job) -> Option<bool> {
        if self.source != other.source || !crate::sources::BOARDS.contains(&self.source.as_str()) {
            return None;
        }
        let scoped = |job: &Job| {
            let id = PostingId::new(job, None);
            id.external
                .strip_prefix(&job.source)
                .and_then(|s| s.strip_prefix(':'))
                .and_then(|s| s.split_once(':'))
                .is_some_and(|(board, external)| !board.is_empty() && !external.is_empty())
                .then_some(id)
        };
        Some(scoped(self)? == scoped(other)?)
    }

    fn independent_listing(&self) -> bool {
        self.source != "Manuell"
            && (!self.excerpt()
                || self.source == "Adzuna"
                || crate::sources::FEEDS.contains(&self.source.as_str()))
    }

    fn employer_board(&self, source: Option<&Source>) -> bool {
        crate::sources::BOARDS.contains(&self.source.as_str())
            || (self.independent_listing()
                && self.source != "Adzuna"
                && !crate::sources::FEEDS.contains(&self.source.as_str())
                && source.is_some_and(|s| !s.board.is_empty()))
    }

    /// The source only delivers a part of the text, sometimes none.
    pub fn excerpt(&self) -> bool {
        !self.details.completed_excerpt
            && matches!(
                self.source.as_str(),
                "SearXNG"
                    | "Websuche"
                    | "Adzuna"
                    | "Jobalarm"
                    | "Nomado24"
                    | "Euro Remote Talent"
                    | "Remote Backend Jobs"
                    | "Karriere.NRW"
            )
    }

    /// A pasted description or a partial refresh may omit structured fields.
    pub fn fill_missing(&mut self, previous: &Job) {
        let (d, old) = (&mut self.details, &previous.details);
        for (field, fallback) in [
            (&mut self.title, &previous.title),
            (&mut self.company, &previous.company),
            (&mut self.location, &previous.location),
            (&mut d.published, &old.published),
            (&mut d.updated, &old.updated),
            (&mut d.expires, &old.expires),
            (&mut d.salary, &old.salary),
            (&mut d.contract, &old.contract),
            (&mut d.language, &old.language),
            (&mut d.level, &old.level),
            (&mut d.email, &old.email),
        ] {
            if field.trim().is_empty() {
                field.clone_from(fallback);
            }
        }
    }

    pub fn has_description(&self) -> bool {
        let text = self.description.trim();
        !text.is_empty() && text != self.title.trim() && !self.mail_notice()
    }

    /// Settles work mode and `remote` from the values of the source and the text.
    pub fn settle_mode(&mut self) {
        // Sources without structured data may not have looked at the description.
        self.work_mode = self
            .work_mode
            .filter(|m| *m != Mode::Unknown && !self.details.inferred_office);
        self.details.inferred_office = false;
        let mode = self.mode();
        self.work_mode = Some(mode);
        self.remote = matches!(mode, Mode::Hybrid | Mode::Remote);
    }

    pub fn mode(&self) -> Mode {
        if let Some(mode) = self.work_mode
            && !self.details.inferred_office
        {
            return mode;
        }
        let head = format!("{} {}", self.title, self.location);
        let value = Mode::from_parts(&head, &format!("{head}\n{}", self.description));
        if self.remote && value != Mode::Hybrid {
            Mode::Remote
        } else {
            value
        }
    }
    pub fn key(&self) -> String {
        if let Some(mut url) = web_url(&self.url) {
            // Some boards name the job only behind the "#".
            if !url.fragment().is_some_and(names_job) {
                url.set_fragment(None);
            }
            let keep = url
                .query_pairs()
                .filter(|(k, _)| !k.starts_with("utm_") && k != "gh_src")
                .map(|(k, v)| (k.into_owned(), v.into_owned()))
                .collect::<Vec<_>>();
            url.set_query(None);
            if !keep.is_empty() {
                url.query_pairs_mut().extend_pairs(keep);
            }
            return url.to_string();
        }
        format!("{}:{}", self.source, self.id)
    }
    pub fn text(&self) -> String {
        format!(
            "{}\n{}\n{}\n{}",
            self.title,
            self.company,
            self.location,
            if self.mail_notice() {
                ""
            } else {
                &self.description
            }
        )
    }
}

/// Evidence about one posting, independent of the profile's search filters.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Listing {
    Open,
    Closed { expires: String },
    Missing,
    Unknown,
}

impl Entry {
    /// Update availability without replacing the saved posting by a closed stub.
    pub fn record_listing(&mut self, status: &Listing, day: &str) -> bool {
        if *status == Listing::Unknown {
            return false;
        }
        let closed = matches!(status, Listing::Closed { .. });
        let mut changed = self.closed != closed;
        self.closed = closed;
        if let Listing::Closed { expires } = status
            && !expires.is_empty()
            && self.job.details.expires != *expires
        {
            if !self.job.details.expires.is_empty() {
                day.clone_into(&mut self.details_changed_on);
            }
            self.job.details.expires.clone_from(expires);
            changed = true;
        }
        let missing = *status == Listing::Missing;
        if missing == self.missing_since.is_empty() {
            if missing {
                day.clone_into(&mut self.missing_since);
            } else {
                self.missing_since.clear();
            }
            changed = true;
        }
        changed
    }
}

impl Workspace {
    /// A preview has been completed by hand. Rebuild both indexes even when
    /// the URL and count are unchanged but the provider and full text changed.
    pub fn capture(&mut self, key: String, entry: Entry) {
        if self.entries.insert(key, entry).is_some() {
            self.ids = Ids::default();
            self.invalidate_groups();
        }
    }

    pub fn add(&mut self, job: Job, source: Option<Source>) -> Option<String> {
        self.add_as_of(job, source, None)
    }

    pub fn add_as_of(
        &mut self,
        mut job: Job,
        source: Option<Source>,
        fetched: Option<&str>,
    ) -> Option<String> {
        let id = PostingId::new(&job, source.as_ref());
        let key = self.ids.resolve(&self.entries, &job, &id);
        let known = self.entries.get(&key);
        let mut corrected_location = false;
        // A later search provides updated dates and terms, never replacement
        // text for a user-completed listing. A reused URL alone is insufficient.
        if let Some(old) = known
            && old.job.details.completed_excerpt
            && job.excerpt()
            && job.source == old.job.source
            && job.id == old.job.id
        {
            job.title.clone_from(&old.job.title);
            job.company.clone_from(&old.job.company);
            if old.corrected_location
                && let Some(hint) = old.original_hint.as_deref()
                && (job.location.trim().is_empty()
                    || fold(&job.location) == fold(&hint.location)
                    || geo::canonical(&hint.location).is_some_and(|original| {
                        geo::canonical(&job.location).as_ref() == Some(&original)
                    }))
            {
                job.location.clone_from(&old.job.location);
                corrected_location = true;
            }
            job.description.clone_from(&old.job.description);
            job.work_mode = old.job.work_mode;
            job.remote = old.job.remote;
            job.details.completed_excerpt = true;
            job.fill_missing(&old.job);
        }
        // A board can omit descriptions on a later fetch. Only carry text
        // across an unambiguous match, never across a reused URL.
        if let Some(old) = known
            && source.is_some()
            && old.board == source
            && old.job.source == job.source
            && !job.id.is_empty()
            && old.job.id == job.id
            && old.job.company == job.company
            && old.job.has_description()
            && !job.has_description()
        {
            job.description.clone_from(&old.job.description);
            job.details.retained_description = true;
        }
        job.settle_mode();
        let rating = rank::Rating::new(&self.profile);
        let basis = rating.basis(&job);
        let rank = rating.finish(&job, &basis);
        // Neither a posting read from a source nor an excerpt may replace what
        // the user typed, and an excerpt never replaces a posting.
        if let Some(saved) = known.filter(|e| {
            job.loses_hint_details(&e.job)
                || e.job.source != job.source
                    && (e.job.source == "Manuell"
                        || job.excerpt()
                        || (e.job.has_description() && !job.has_description()))
        }) {
            if self.profile.targeted {
                // A short excerpt cannot put an unrelated, manually corrected
                // posting in a new run or generate a false notification.
                if let Err(reason) = rank.and_then(|_| self.profile.judge(&saved.job)) {
                    self.changes.excluded.push((reason, job.title));
                    return None;
                }
                return Some(key);
            }
            return rank.is_ok().then_some(key);
        }
        if let Err(reason) = &rank {
            self.changes
                .excluded
                .push((reason.clone(), job.title.clone()));
            // Jobs saved earlier stay and are kept up to date.
            known?;
        }
        if let Some(old) = known {
            // Completing a web hint changes the provider and its index key.
            let previous = PostingId::new(&old.job, old.board.as_ref());
            if previous != id {
                self.ids.keys.remove(&previous);
            }
            self.invalidate_groups();
        } else {
            self.changes.fresh.push(key.clone());
        }
        self.changes.touched.insert(key.clone());
        let entry = self.entries.entry(key.clone()).or_insert_with(|| Entry {
            status: "Neu".into(),
            ..Default::default()
        });
        let today = chrono::Local::now().date_naive().to_string();
        let old = &entry.job;
        if old.source == job.source {
            // Search snippets vary with the search term, even for an unchanged posting.
            if !job.excerpt()
                && (differs(&old.title, &job.title)
                    || old.has_description()
                        && job.has_description()
                        && differs(&old.description, &job.description))
            {
                entry.changed_on.clone_from(&today);
            }
            if differs(&old.location, &job.location)
                || differs(&old.details.salary, &job.details.salary)
                || differs(&old.details.expires, &job.details.expires)
            {
                entry.details_changed_on.clone_from(&today);
            }
        }
        // Legacy imports may have an application status but no snapshot.
        // Preserve the last known posting before the first live refresh.
        if entry.applied_job.is_none()
            && entry.status != "Versand prüfen"
            && application_status(&entry.status)
            && entry.board.is_none()
            && source.is_some()
            && PostingId::legacy(old).is_some()
        {
            entry.applied_job = Some(old.clone());
        }
        entry.job = job;
        entry.corrected_location = corrected_location;
        entry.prepare_facts();
        entry.matching = Some(basis);
        if entry.first_seen.is_empty() {
            entry.first_seen.clone_from(&today);
        }
        // A replay can first present the job to this profile after midnight.
        // Keep first_seen as the discovery date and last_seen as the fetch date.
        entry.last_seen = fetched.map_or(today, str::to_owned);
        entry.closed = false;
        entry.missing_since.clear();
        entry.board = source;
        let accepted = rank.is_ok();
        (entry.score, entry.reasons) = rank.unwrap_or_else(excluded);
        self.ids.keys.insert(id, key.clone());
        self.ids.entries = self.entries.len();
        accepted.then_some(key)
    }

    #[cfg(test)]
    fn compare(&mut self, source: &Source, listing: impl Fn(&str) -> Listing) {
        self.compare_part(source, listing, None, usize::MAX);
    }

    /// Reconcile saved postings of one employer, including filtered ones.
    /// Resume by key, not by position: the user may edit the workspace between frames.
    pub fn compare_part(
        &mut self,
        source: &Source,
        listing: impl Fn(&str) -> Listing,
        after: Option<String>,
        limit: usize,
    ) -> (usize, Option<String>) {
        use std::ops::Bound::{Excluded, Unbounded};
        debug_assert!(limit > 0);
        let today = chrono::Local::now().date_naive().to_string();
        let start = after.map_or(Unbounded, Excluded);
        let mut entries = self
            .entries
            .range_mut((start, Unbounded))
            .filter(|(_, e)| e.board.as_ref() == Some(source) && e.job.source == source.name);
        let mut last = None;
        let mut count = 0;
        for (key, e) in entries.by_ref().take(limit) {
            last = Some(key);
            count += 1;
            if e.record_listing(&listing(&e.job.listing_id()), &today) {
                self.changes.touched.insert(key.clone());
            }
        }
        let next = if entries.next().is_some() {
            last.cloned()
        } else {
            None
        };
        (count, next)
    }
}

/// Score and explanation of a saved job that the profile excludes by now.
pub fn excluded(reason: String) -> (u32, Vec<String>) {
    (
        0,
        vec![tr_format!(
            "Excluded by profile: {reason}",
            "Vom Profil ausgeschlossen: {reason}"
        )],
    )
}

/// A missing value is not evidence of a change. Ignore differences in whitespace.
fn differs(a: &str, b: &str) -> bool {
    !a.trim().is_empty() && !b.trim().is_empty() && !a.split_whitespace().eq(b.split_whitespace())
}

pub fn demo() -> Vec<Job> {
    [
        (
            "Rust Developer",
            "Nordlicht Beispiel GmbH",
            "Berlin",
            true,
            tr!(
                "Rust, SQL, Git, PostgreSQL and Linux. Flexible hours.",
                "Rust, SQL, Git, PostgreSQL und Linux. Flexible Arbeitszeiten."
            ),
        ),
        (
            "Data Analyst",
            "Beispiel Labor",
            "Hamburg",
            false,
            tr!(
                "Python, SQL and Excel. Full-time, on-site.",
                "Python, SQL und Excel. Vollzeit vor Ort."
            ),
        ),
        (
            "Frontend Engineer",
            "Muster Studio",
            "München",
            true,
            tr!(
                "TypeScript and React. Experience with design systems.",
                "TypeScript und React. Erfahrung mit Designsystemen."
            ),
        ),
    ]
    .into_iter()
    .enumerate()
    .map(|(i, (title, company, location, remote, description))| Job {
        id: i.to_string(),
        source: "Demo".into(),
        title: title.into(),
        company: company.into(),
        location: location.into(),
        description: description.into(),
        remote,
        work_mode: None,
        details: Default::default(),
        url: String::new(),
    })
    .collect()
}

#[cfg(test)]
mod tests {
    mod generic;
    use super::*;
    #[test]
    fn optional_hard_filters_exclude_wrong_city_or_title() {
        let p = Profile {
            query: "Rust Developer".into(),
            region: "Berlin, Hamburg".into(),
            require_title: true,
            require_region: true,
            ..Default::default()
        };
        let mut job = demo().remove(0);
        assert!(p.rank(&job).is_some());
        job.location = "Sydney".into();
        assert!(p.rank(&job).is_none());
        job.location = "Hamburg".into();
        job.title = "Python Developer".into();
        assert!(p.rank(&job).is_none());
    }

    #[test]
    fn local_language_and_professions() {
        for (role, skill, variant) in [
            ("Pflege", "Wundversorgung", "Wundversorgung"),
            ("Elektriker", "Prüfung", "Pruefung"),
            ("Verwaltung", "Büro", "Buero"),
            ("Verkauf", "Kasse", "Kasse"),
            ("Entwickler", "Rust", "Rust"),
        ] {
            let mut p = Profile {
                query: role.into(),
                ..Default::default()
            };
            let j = Job {
                title: role.into(),
                description: variant.into(),
                ..Default::default()
            };
            assert_eq!(p.rank(&j).unwrap().0, 100);
            p.skills = skill.into();
            assert_eq!(p.rank(&j).unwrap().0, 100);
        }
    }
    #[test]
    fn rank_filter_and_repeat() {
        let mut w = Workspace::default();
        w.profile.query = "Rust".into();
        w.profile.remote = true;
        w.profile.region = "Berlin".into();
        w.profile.confirmed.push("SQL".into());
        let jobs = demo();
        assert!(w.add(jobs[1].clone(), None).is_none());
        let k = w.add(jobs[0].clone(), None).unwrap();
        assert_eq!(w.entries[&k].score, 100);
        w.entries.get_mut(&k).unwrap().notes = "Test".into();
        w.add(jobs[0].clone(), None);
        assert_eq!(w.entries[&k].notes, "Test");
        assert_eq!(w.entries.len(), 1);
    }
    #[test]
    fn repeated_postings_keep_the_application() {
        let source = |name| Some(Source::new(name, "x"));
        let mut w = Workspace::default();
        let mut job = demo().remove(0);
        job.source = "Lever".into();
        job.url = "https://jobs.lever.co/x/1".into();
        let k = w.add(job.clone(), source("Lever")).unwrap();
        let e = w.entries.get_mut(&k).unwrap();
        e.status = "Beworben".into();
        e.notes = "Notiz".into();
        e.draft = "Entwurf".into();
        // Same id under a new address, also when entries were added in between.
        w.entries.insert("manuell".into(), Entry::default());
        job.url = "https://jobs.lever.co/y/1".into();
        job.title = "Neuer Titel".into();
        assert_eq!(w.add(job.clone(), source("Lever")).as_ref(), Some(&k));
        // A web snippet with the same address changes nothing.
        job.id = "web".into();
        job.source = "SearXNG".into();
        job.url = "https://jobs.lever.co/x/1?utm_source=a".into();
        job.title = "Ausschnitt".into();
        assert_eq!(w.add(job.clone(), source("SearXNG")).as_ref(), Some(&k));
        let e = &w.entries[&k];
        assert_eq!((w.entries.len(), e.job.title.as_str()), (2, "Neuer Titel"));
        assert_eq!(
            (e.status.as_str(), e.notes.as_str(), e.draft.as_str()),
            ("Beworben", "Notiz", "Entwurf")
        );
        // Manual entries have no board and are protected as well.
        job.url = "https://example.org/1".into();
        w.entries.insert(
            job.key(),
            Entry {
                job: Job {
                    source: "Manuell".into(),
                    description: "Eigener Text".into(),
                    ..job.clone()
                },
                ..Default::default()
            },
        );
        let k = w.add(job, source("SearXNG")).unwrap();
        assert_eq!(w.entries[&k].job.description, "Eigener Text");
    }

    #[test]
    fn a_different_board_job_at_a_manual_link_keeps_its_own_result() -> anyhow::Result<()> {
        let mut w = Workspace::default();
        let board = Source::new("Lever", "test");
        let current = shared_link("Lever", "Lever:test:1");
        let key = current.key();
        let mut manual = current.clone();
        manual.source = "Manuell".into();
        manual.id.clone_from(&key);
        manual.title = "Gärtner".into();
        w.capture(
            key.clone(),
            Entry {
                job: manual,
                status: "Beworben".into(),
                notes: "Nur für Gartenbau".into(),
                ..Default::default()
            },
        );
        let found = w.add(current.clone(), Some(board.clone())).unwrap();
        assert_ne!(found, key);
        assert_eq!(w.changes.fresh, std::slice::from_ref(&found));
        assert_eq!(w.entries[&found].job.title, "Koch");
        assert_eq!(w.entries[&key].job.title, "Gärtner");
        assert_eq!(w.status_key(&found), found);
        assert_eq!(w.tracker(&found), found);
        assert_eq!(w.entries[&key].notes, "Nur für Gartenbau");
        let mut w = reopen(&w)?;
        assert_eq!(w.add(current, Some(board)), Some(found));
        assert!(w.changes.fresh.is_empty());
        Ok(())
    }

    #[test]
    fn manual_entries_survive_a_board_with_the_same_link() {
        let mut w = Workspace::default();
        let job = Job {
            id: "Lever:x:1".into(),
            source: "Lever".into(),
            title: "Vom Board".into(),
            url: "https://jobs.lever.co/x/1".into(),
            ..Default::default()
        };
        let own = Job {
            source: "Manuell".into(),
            title: "Eigener Titel".into(),
            ..job.clone()
        };
        let e = Entry {
            job: own,
            notes: "Notiz".into(),
            ..Default::default()
        };
        w.entries.insert(job.key(), e);
        let k = w.add(job, Some(Source::new("Lever", "x"))).unwrap();
        let e = &w.entries[&k];
        assert_eq!(
            (e.job.title.as_str(), e.notes.as_str()),
            ("Eigener Titel", "Notiz")
        );
        assert!(e.board.is_none() && w.changes.touched.is_empty() && w.changes.fresh.is_empty());
    }

    #[test]
    fn incomplete_board_refresh_preserves_only_the_same_postings_text() {
        let board = Some(Source::new("Personio", "x"));
        let mut w = Workspace::default();
        let mut job = Job {
            id: "Personio:x:3".into(),
            source: "Personio".into(),
            title: "Entwicklung".into(),
            company: "Acme".into(),
            url: "https://x.jobs.personio.de/job/3".into(),
            description: "Rust und SQL".into(),
            ..Default::default()
        };
        let key = w.add(job.clone(), board.clone()).unwrap();
        job.description.clone_from(&job.title);
        job.location = "Berlin".into();
        w.add(job.clone(), board.clone());
        let entry = &w.entries[&key];
        assert_eq!(entry.job.description, "Rust und SQL");
        assert!(entry.job.overview().contains("früheren Abruf"));
        assert_eq!(entry.job.location, "Berlin");
        assert!(entry.changed_on.is_empty());
        assert!(entry.details_changed_on.is_empty());
        job.description = "Neue Aufgaben".into();
        w.add(job.clone(), board.clone());
        assert!(!w.entries[&key].job.details.retained_description);
        assert!(!w.entries[&key].changed_on.is_empty());
        job.id = "Personio:x:4".into();
        job.description.clear();
        let other = w.add(job, board).unwrap();
        assert_ne!(other, key);
        assert!(!w.entries[&other].job.has_description());
        assert!(!w.entries[&other].job.details.retained_description);
        assert_eq!(w.entries[&key].job.id, "Personio:x:3");
        assert_eq!(w.entries[&key].job.description, "Neue Aufgaben");
    }

    fn shared_link(source: &str, id: &str) -> Job {
        Job {
            source: source.into(),
            id: id.into(),
            title: "Koch".into(),
            company: "Testküche".into(),
            location: "Bonn".into(),
            url: "https://example.invalid/stellen/kueche".into(),
            description: "Kochen und Bestellen".into(),
            ..Default::default()
        }
    }

    fn reopen(w: &Workspace) -> anyhow::Result<Workspace> {
        use crate::store::Store;
        let dir = tempfile::tempdir()?;
        let mut db = Store::open(dir.path())?;
        let id = db.create(&Profile {
            name: "Test".into(),
            ..w.profile.clone()
        })?;
        db.save_entries(id, w, w.entries.keys())?;
        drop(db);
        Store::open(dir.path())?.load(id)
    }

    #[test]
    fn reused_link_keeps_both_board_ids_and_only_the_original_application_after_restart()
    -> anyhow::Result<()> {
        let board = Source::new("Lever", "test");
        let mut w = Workspace::default();
        let original = shared_link("Lever", "Lever:test:1");
        let old = w.add(original.clone(), Some(board.clone())).unwrap();
        let saved = w.entries.get_mut(&old).unwrap();
        saved.notes = "Nachfragen".into();
        saved.status = "Beworben".into();
        saved.applied_on = "2026-01-15".into();
        saved.applied_job = Some(saved.job.clone());
        saved.versions.push(Version {
            file: None,
            time: "2026-01-15".into(),
            label: "Versandt".into(),
            text: "Meine Fassung".into(),
        });
        let mut replacement = shared_link("Lever", "Lever:test:2");
        replacement.url.push_str("?utm_source=test");
        w.changes = Changes::default();
        let new = w.add(replacement.clone(), Some(board.clone())).unwrap();
        assert_ne!(old, new);
        assert_eq!(w.changes.fresh, std::slice::from_ref(&new));
        assert_eq!(w.changes.touched, BTreeSet::from([new.clone()]));
        w.compare(&board, |id| {
            if id == replacement.id {
                Listing::Open
            } else {
                Listing::Missing
            }
        });
        w = reopen(&w)?;
        assert!(!w.entries[&old].missing_since.is_empty());
        assert!(w.entries[&new].missing_since.is_empty());
        assert_eq!(
            w.add(replacement.clone(), Some(board.clone())).as_ref(),
            Some(&new)
        );
        assert!(!w.entries[&old].missing_since.is_empty());
        assert_eq!(w.add(original, Some(board.clone())).as_ref(), Some(&old));
        replacement.description = "Neue Aufgaben".into();
        assert_eq!(w.add(replacement, Some(board)).as_ref(), Some(&new));
        assert!(w.changes.fresh.is_empty());
        assert_eq!(w.entries.len(), 2);
        let saved = &w.entries[&old];
        assert_eq!(saved.job.description, "Kochen und Bestellen");
        assert_eq!(saved.job.id, "Lever:test:1");
        assert_eq!(saved.notes, "Nachfragen");
        assert_eq!(saved.status, "Beworben");
        assert_eq!(saved.applied_on, "2026-01-15");
        assert_eq!(saved.applied_job.as_ref(), Some(&saved.job));
        assert_eq!(saved.versions[0].text, "Meine Fassung");
        let next = &w.entries[&new];
        assert_eq!(next.job.id, "Lever:test:2");
        assert_eq!(next.job.description, "Neue Aufgaben");
        assert_eq!(next.status, "Neu");
        assert!(next.notes.is_empty() && next.applied_on.is_empty());
        assert!(next.applied_job.is_none() && next.versions.is_empty());
        assert_eq!(w.group(&new), std::slice::from_ref(&new));
        assert_eq!(w.tracker(&new), new);
        assert_eq!(w.status_key(&new), new);
        Ok(())
    }

    #[test]
    fn board_ids_win_when_two_saved_postings_swap_links() -> anyhow::Result<()> {
        let source = Some(Source::new("Lever", "test"));
        let mut w = Workspace::default();
        let mut a = shared_link("Lever", "1");
        let mut b = shared_link("Lever", "2");
        b.url.push_str("/zweite");
        let first = w.add(a.clone(), source.clone()).unwrap();
        let second = w.add(b.clone(), source.clone()).unwrap();
        w.entries.get_mut(&first).unwrap().notes = "Nur hier".into();
        std::mem::swap(&mut a.url, &mut b.url);
        for _ in 0..2 {
            w = reopen(&w)?;
            assert_eq!(w.add(b.clone(), source.clone()).as_ref(), Some(&second));
            assert_eq!(w.add(a.clone(), source.clone()).as_ref(), Some(&first));
            assert_eq!(w.entries[&first].job.url, a.url);
            assert_eq!(w.entries[&second].job.url, b.url);
            assert_eq!(w.entries[&first].notes, "Nur hier");
            assert!(w.entries[&second].notes.is_empty());
            assert!(w.changes.fresh.is_empty());
        }
        Ok(())
    }

    #[test]
    fn feed_and_employer_keep_both_origins_at_the_same_url_in_either_order() -> anyhow::Result<()> {
        for feed_first in [true, false] {
            let mut w = Workspace::default();
            let board = Source::new("Lever", "test");
            let feed = Source::new("Arbeitnow", "latest");
            let original = shared_link("Lever", "Lever:test:1");
            let mut copy = shared_link("Arbeitnow", "Arbeitnow::23");
            copy.url.push_str("#apply");
            copy.description = "Text aus dem Feed".into();
            let mut postings = [
                (original.clone(), board.clone()),
                (copy.clone(), feed.clone()),
            ];
            if feed_first {
                postings.reverse();
            }
            let mut keys = postings.map(|(job, source)| w.add(job, Some(source)).unwrap());
            if feed_first {
                keys.reverse();
            }
            let [own, other] = keys;
            assert_ne!(own, other);
            assert_eq!(w.group(&other), [own.clone(), other.clone()]);
            w.entries.get_mut(&own).unwrap().notes = "Nur beim Arbeitgeber".into();
            w.entries.get_mut(&own).unwrap().status = "Beworben".into();
            w.compare(&board, |_| Listing::Missing);
            w = reopen(&w)?;
            assert_eq!(
                w.add(copy.clone(), Some(feed.clone())).as_ref(),
                Some(&other)
            );
            assert!(!w.entries[&own].missing_since.is_empty());
            assert_eq!(w.entries[&own].job.description, original.description);
            assert_eq!(w.entries[&own].board.as_ref(), Some(&board));
            assert_eq!(w.add(original, Some(board)).as_ref(), Some(&own));
            assert_eq!(w.group(&other), [own.clone(), other.clone()]);
            assert_eq!(w.tracker(&other), own);
            assert_eq!(w.status_key(&other), own);
            assert!(w.entries[&other].notes.is_empty());
            assert_eq!(w.entries[&other].status, "Neu");
            copy.location = "Köln".into();
            assert_eq!(w.add(copy, Some(feed)).as_ref(), Some(&other));
            assert_eq!(w.tracker(&other), other);
            assert_eq!(w.status_key(&other), other);
            assert!(w.changes.fresh.is_empty());
        }
        Ok(())
    }

    #[test]
    fn raw_board_ids_are_local_and_imported_board_jobs_stay_separate() {
        for (first, second, id) in [
            (
                Some(Source::new("Lever", "test")),
                Some(Source::new("Lever", "andere")),
                "1",
            ),
            (None, None, "2"),
        ] {
            let mut w = Workspace::default();
            let a = w.add(shared_link("Lever", "1"), first.clone()).unwrap();
            let b = w.add(shared_link("Lever", id), second.clone()).unwrap();
            assert_ne!(a, b);
            assert_eq!(w.add(shared_link("Lever", "1"), first), Some(a));
            assert_eq!(w.add(shared_link("Lever", id), second), Some(b));
            assert!(w.groups().is_empty());
        }
    }

    #[test]
    fn an_excluded_replacement_cannot_change_an_imported_posting() {
        let mut w = Workspace::default();
        let original = shared_link("Lever", "Lever:test:1");
        let key = w.add(original.clone(), None).unwrap();
        let board = Some(Source::new("Lever", "test"));
        assert_eq!(w.add(original, board.clone()).as_ref(), Some(&key));
        assert_eq!(w.entries[&key].board, board);
        w.profile.exclude = "Stadtwerk".into();
        let mut other = shared_link("Lever", "Lever:test:2");
        other.title = "Küchenhilfe".into();
        other.company = "Stadtwerk".into();
        w.changes = Changes::default();
        assert!(w.add(other, board).is_none());
        assert_eq!(w.entries.len(), 1);
        assert_eq!(w.entries[&key].job.title, "Koch");
        assert!(w.changes.touched.is_empty() && w.changes.fresh.is_empty());
        assert_eq!(w.changes.excluded.len(), 1);
    }

    #[test]
    fn search_snippets_are_not_changes_to_a_posting() {
        for source in ["SearXNG", "Adzuna", "Websuche", "Nomado24", "Karriere.NRW"] {
            let mut w = Workspace::default();
            let board = Some(Source::new(source, ""));
            let mut job = Job {
                id: "1".into(),
                source: source.into(),
                url: "https://example.org/stelle".into(),
                title: "Entwicklung".into(),
                description: "… Marktführer für Bürosoftware …".into(),
                ..Default::default()
            };
            let key = w.add(job.clone(), board.clone()).unwrap();
            job.description = "… Arbeiten im Team mit Rust und SQL …".into();
            job.title = "Entwicklung bei Acme …".into();
            assert_eq!(w.add(job, board), Some(key.clone()));
            let entry = &w.entries[&key];
            assert!(entry.changed_on.is_empty(), "{source}");
            assert!(entry.details_changed_on.is_empty(), "{source}");
            assert_eq!(w.changes.fresh, [key]);
        }
    }

    #[test]
    fn changes_to_location_salary_and_deadline_are_recorded_separately() {
        let today = chrono::Local::now().date_naive().to_string();
        let board = Some(Source::new("Lever", "acme"));
        let mut job = demo().remove(0);
        job.source = "Lever".into();
        job.location = "Bad Godesberg".into();
        job.details.salary = "60.000 EUR".into();
        job.details.expires = "2099-12-01".into();
        for change in ["Ort", "Gehalt", "Frist"] {
            let mut w = Workspace::default();
            let key = w.add(job.clone(), board.clone()).unwrap();
            let mut next = job.clone();
            next.location = " Bad  Godesberg ".into();
            next.details.salary = "60.000   EUR".into();
            w.add(next.clone(), board.clone());
            assert!(w.entries[&key].details_changed_on.is_empty());
            match change {
                "Ort" => next.location = "Hamburg".into(),
                "Gehalt" => next.details.salary = "65.000 EUR".into(),
                _ => next.details.expires = "2099-12-31".into(),
            }
            w.add(next, board.clone());
            let e = &w.entries[&key];
            assert_eq!(e.details_changed_on, today, "{change}");
            assert!(e.changed_on.is_empty(), "{change}");
            assert_eq!(w.changes.fresh, [key]);
        }
    }

    #[test]
    fn changed_missing_and_excluded_jobs_are_recorded() {
        let today = chrono::Local::now().date_naive().to_string();
        let source = Source::new("Lever", "x");
        let mut w = Workspace::default();
        let job = |n: &str| Job {
            id: n.into(),
            source: "Lever".into(),
            title: format!("Stelle {n}"),
            company: "Acme".into(),
            description: "Alter Text".into(),
            ..Default::default()
        };
        let a = w.add(job("a"), Some(source.clone())).unwrap();
        let b = w.add(job("b"), Some(source.clone())).unwrap();
        let foreign = Some(Source::new("Lever", "y"));
        let other = w.add(job("c"), foreign).unwrap();
        assert_eq!(std::mem::take(&mut w.changes).fresh.len(), 3);

        // White space is no change, a new text is one.
        let mut next = job("a");
        next.description = " Alter\n Text".into();
        w.add(next.clone(), Some(source.clone()));
        assert_eq!(w.entries[&a].changed_on, "");
        next.description = "Neuer Text".into();
        w.add(next, Some(source.clone()));
        assert_eq!(w.entries[&a].changed_on, today);
        assert!(w.changes.fresh.is_empty());

        w.compare(&source, |id| {
            if id == "a" {
                Listing::Open
            } else {
                Listing::Missing
            }
        });
        assert_eq!(w.entries[&a].missing_since, "");
        assert_eq!(w.entries[&b].missing_since, today);
        assert_eq!(w.entries[&other].missing_since, "");
        assert!(w.changes.touched.contains(&b));
        w.compare(&source, |id| {
            if matches!(id, "a" | "b") {
                Listing::Open
            } else {
                Listing::Missing
            }
        });
        assert_eq!(w.entries[&b].missing_since, "");

        // An excluded job is not added, but a saved one stays with its reason.
        w.changes = Changes::default();
        w.profile.exclude = "Acme".into();
        assert!(w.add(job("a"), Some(source.clone())).is_none());
        assert!(w.add(job("d"), Some(source)).is_none());
        assert_eq!((w.entries.len(), w.entries[&a].score), (3, 0));
        assert!(w.entries[&a].reasons[0].starts_with("Vom Profil ausgeschlossen"));
        let mut run = Run::default();
        for (reason, title) in w.changes.excluded {
            run.exclude(reason, title);
        }
        assert_eq!((run.excluded.len(), run.excluded[0].count), (1, 2));
        assert_eq!(run.excluded[0].examples, ["Stelle a", "Stelle d"]);
    }

    #[test]
    fn a_pasted_workplace_label_also_reaches_the_remote_filter() {
        let p = Profile {
            remote: true,
            ..Default::default()
        };
        for (s, mode) in [
            ("Vor Ort", Mode::Onsite),
            ("Präsenz", Mode::Onsite),
            ("Arbeitsmodell: Vor Ort.", Mode::Onsite),
            ("On-site", Mode::Onsite),
            ("Remote", Mode::Remote),
            ("Hybrid", Mode::Hybrid),
            ("Unsere Ansprechpartner vor Ort helfen dir.", Mode::Unknown),
            ("Remote Desktop", Mode::Unknown),
        ] {
            let mut job = Job {
                title: "Koch".into(),
                location: "Köln".into(),
                description: s.into(),
                source: "Manuell".into(),
                ..Default::default()
            };
            job.settle_mode();
            assert_eq!(job.mode(), mode, "{s}");
            assert_eq!(p.rank(&job).is_none(), mode == Mode::Onsite, "{s}");
        }
    }

    #[test]
    fn unknown_source_modes_are_read_from_the_text() {
        let mut w = Workspace::default();
        for (given, text, expected) in [
            (Mode::Unknown, "Homeoffice möglich", Mode::Remote),
            (Mode::Unknown, "Vollzeit", Mode::Unknown),
            (Mode::Onsite, "Homeoffice möglich", Mode::Onsite),
        ] {
            let job = Job {
                id: format!("{given:?}{text}"),
                description: text.into(),
                work_mode: Some(given),
                ..Default::default()
            };
            let k = w.add(job, None).unwrap();
            assert_eq!(w.entries[&k].job.work_mode, Some(expected), "{text}");
        }
    }

    #[test]
    fn deadlines_and_old_profiles() {
        let mut d = Metadata {
            expires: chrono::Local::now().date_naive().to_string(),
            ..Default::default()
        };
        assert!(!d.expired() && d.summary().starts_with("Frist"));
        d.expires = "2020-01-01".into();
        assert!(d.expired() && d.summary().starts_with("Abgelaufen seit"));
        d.expires = "bald".into();
        assert!(!d.expired());
        let p: Profile = serde_json::from_str(r#"{"name":"A","criteria":{"days":7}}"#).unwrap();
        assert_eq!((p.criteria.days, p.criteria.remote), (7, false));
        assert!(serde_json::from_str::<Profile>(r#"{"name":"A"}"#).is_ok());
    }

    #[test]
    fn links() {
        assert!(web_url("file:///secret").is_none());
        assert!(web_url("https://user@example.org").is_none());
        assert_eq!(
            target("https://jobs.lever.co/X/12/apply/?t=1"),
            target("https://jobs.lever.co/x/12")
        );
        assert_eq!(
            target("https://job-boards.greenhouse.io/X/jobs/1"),
            target("https://boards.greenhouse.io/x/jobs/1")
        );
    }
}
