//! Groups probable repeats of one vacancy. Shared decisions and notes each have one
//! editable source. Other postings retain their own data when the group is split.

use super::matching::fold;
use super::professions::plain;
use super::{Entry, Job, STAGES, Workspace, geo, target};
use std::{
    cell::Ref,
    collections::{BTreeMap, BTreeSet, HashMap, HashSet},
    sync::Arc,
};

const LEGAL_FORMS: &[&str] = &[
    "ab",
    "ag",
    "bv",
    "co",
    "corp",
    "corporation",
    "eg",
    "ek",
    "ev",
    "gbr",
    "ggmbh",
    "gmbh",
    "inc",
    "kg",
    "kgaa",
    "limited",
    "llc",
    "llp",
    "ltd",
    "mbh",
    "ohg",
    "oy",
    "plc",
    "sa",
    "sarl",
    "se",
    "srl",
    "ug",
];
const NO_PLACE: &[&str] = &["de", "deutschland", "germany", "hybrid", "remote"];
const SMALL_WORDS: &[&str] = &[
    "am", "at", "bei", "das", "der", "die", "for", "fur", "im", "in", "the", "und",
];

fn tokens(s: &str) -> Vec<String> {
    s.split(|c: char| !c.is_alphanumeric() && !matches!(c, '+' | '#'))
        .map(str::to_owned)
        .filter(|s| !s.is_empty())
        .collect()
}

/// Remove legal forms only from the end. "GmbH & Co. KG" may contain
/// several, while "Co" within a name belongs to the employer.
fn employer(raw: &str) -> Option<String> {
    let mut words = tokens(&fold(raw));
    while let Some(last) = words.last() {
        if LEGAL_FORMS.contains(&last.as_str())
            || last == "haftungsbeschrankt" && words.len() >= 2 && words[words.len() - 2] == "ug"
        {
            words.pop();
            continue;
        }
        // Periods and spaces both split "e. V.", "S.A." and similar forms.
        if last.len() != 1 {
            break;
        }
        let mut cut = words.len();
        let mut suffix = String::new();
        for (i, part) in words.iter().enumerate().rev().take(5) {
            if part.len() != 1 {
                break;
            }
            suffix.insert_str(0, part);
            if LEGAL_FORMS.contains(&suffix.as_str()) {
                cut = i;
            }
        }
        if cut == words.len() {
            break;
        }
        words.truncate(cut);
    }
    (!words.is_empty()).then(|| words.join(" "))
}

/// Title and place without differences in spelling and order.
fn title_place(job: &Job) -> (String, String) {
    let location = job.effective_location();
    let mut place = tokens(&fold(&location));
    place.retain(|w| !NO_PLACE.contains(&w.as_str()));
    // "Koch in Köln" and "Koch", both in Köln
    let mut title = tokens(&fold(&plain(&job.title)));
    title.retain(|w| !SMALL_WORDS.contains(&w.as_str()));
    if title.iter().any(|w| !place.contains(w)) {
        title.retain(|w| !place.contains(w));
    }
    title.sort();
    title.dedup();
    place.sort();
    place.dedup();
    let place = geo::canonical(&location).unwrap_or_else(|| place.join(" "));
    (title.join(" "), place)
}

fn identity(e: &Entry) -> Option<String> {
    let company = employer(e.employer()?)?;
    let (title, place) = title_place(&e.job);
    (!title.is_empty()).then(|| format!("{title}|{company}|{place}"))
}

impl Job {
    /// Some providers supply only the page URL as their ID. Derive a
    /// comparable key without changing the saved ID or the public link.
    /// Use the same key when reading old workspaces, removing repetitions
    /// from a response and checking which jobs are still listed.
    pub(crate) fn listing_id(&self) -> std::borrow::Cow<'_, str> {
        use sha2::{Digest, Sha256};
        use std::borrow::Cow;

        let (scope, external) = self
            .id
            .strip_prefix(&self.source)
            .and_then(|value| value.strip_prefix(':'))
            .and_then(|rest| rest.split_once(':'))
            .unwrap_or(("", &self.id));
        if self.url.is_empty()
            || (!external.is_empty()
                && !external.starts_with("https://")
                && !external.starts_with("http://"))
        {
            return Cow::Borrowed(&self.id);
        }
        let link = self.key();
        if !external.is_empty()
            && external != self.url
            && external != link
            && !super::web_url(&self.url).is_some_and(|url| url.as_str() == external)
        {
            // A guid can be a URL unrelated to the public job link.
            return Cow::Borrowed(&self.id);
        }
        let (title, place) = title_place(self);
        let company = self
            .employer_name(None)
            .and_then(employer)
            .unwrap_or_default();
        let mut digest = Sha256::new();
        for field in [self.source.as_str(), scope, &link, &title, &place, &company] {
            digest.update((field.len() as u64).to_le_bytes());
            digest.update(field.as_bytes());
        }
        Cow::Owned(format!("link:{:x}", digest.finalize()))
    }

    /// A reused link must not make an unrelated manual record stand in for
    /// a board hit. An explicit matching posting ID still protects edits.
    pub(crate) fn conflicts_with_manual(&self, other: &Job) -> bool {
        if self.source != "Manuell"
            || !other.independent_listing()
            || (!self.id.is_empty() && self.id == other.id)
        {
            return false;
        }
        self.details_disagree(other, false)
    }

    /// A page heading or the link itself is not a job title.
    pub(crate) fn generic_heading(&self) -> bool {
        matches!(self.source.as_str(), "SearXNG" | "Websuche" | "Jobalarm")
            && (self.title.trim() == self.url.trim()
                || matches!(
                    fold(self.title.trim()).as_str(),
                    "suche" | "stellenangebote" | "ausschnitt" | "suchhinweis"
                ))
    }

    /// Search previews vary with the search term. A less specific preview
    /// must never erase the evidence needed to recognise a reused address.
    pub(super) fn loses_hint_details(&self, previous: &Job) -> bool {
        matches!(self.source.as_str(), "SearXNG" | "Websuche" | "Jobalarm")
            && (self.generic_heading() && !previous.generic_heading()
                || self.effective_location().trim().is_empty()
                    && !previous.effective_location().trim().is_empty()
                || self.employer_name(None).is_none() && previous.employer_name(None).is_some())
    }

    /// Even a partial posting can contradict another one. A manually edited
    /// job with an explicit provider ID remains the same posting.
    pub(crate) fn link_conflicts(&self, other: &Job) -> bool {
        if self.source == "Manuell" && other.independent_listing() {
            return self.conflicts_with_manual(other);
        }
        if other.source == "Manuell" && self.independent_listing() {
            return other.conflicts_with_manual(self);
        }
        self.details_disagree(other, self.generic_heading() || other.generic_heading())
    }

    /// Search services sometimes return just the page name as the title.
    /// An actual difference must be reviewed before attaching an existing draft.
    pub(crate) fn hint_disagrees(&self, full: &Job) -> bool {
        self.details_disagree(full, self.generic_heading())
    }

    fn details_disagree(&self, other: &Job, ignore_title: bool) -> bool {
        let (title, place) = title_place(self);
        let (other_title, other_place) = title_place(other);
        let different = |a: &str, b: &str| !a.is_empty() && !b.is_empty() && a != b;
        (!ignore_title && different(&title, &other_title))
            || different(&place, &other_place)
            || matches!(
                (self.employer_name(None).and_then(employer), other.employer_name(None).and_then(employer)),
                (Some(a), Some(b)) if a != b
            )
    }
}

impl Entry {
    /// A generic page heading cannot establish which concrete posting an
    /// existing application, decision or work in progress belongs to.
    pub(super) fn unresolved_heading(&self, other: &Job) -> bool {
        self.job.generic_heading()
            && !other.generic_heading()
            && (self.status != "Neu"
                || has_tracking(self)
                || !self.draft.is_empty()
                || !self.letter.is_empty()
                || self.mail_draft.is_some()
                || !self.documents.is_empty()
                || !self.versions.is_empty()
                || !self.people.is_empty()
                || !self.appointments.is_empty()
                || !self.analysis.is_empty()
                || !self.interview.is_empty()
                || !self.ready.is_empty()
                || !self.research.is_empty()
                || !self.form_address.is_empty()
                || self.applied_job.is_some())
    }
}

/// The same page under another host or with "/apply". Addresses that need their query
/// may hold different jobs.
fn page(job: &Job) -> Option<String> {
    if job.page_item() {
        return None;
    }
    let page = target(&job.url);
    (!page.is_empty() && !job.key().contains(['?', '#'])).then_some(page)
}

fn vocabulary(text: &str) -> HashSet<String> {
    tokens(&text.to_lowercase())
        .into_iter()
        .filter(|w| w.chars().count() > 3)
        .collect()
}

/// Snippets are too short to contradict; longer texts must share most of their words.
fn similar(a: &HashSet<String>, b: &HashSet<String>) -> bool {
    let shorter = a.len().min(b.len());
    shorter < 20 || a.intersection(b).count() * 10 >= shorter * 6
}

/// The employer's own posting comes before portals and feeds, excerpts come last.
fn distance(e: &Entry) -> u8 {
    if e.job.excerpt() {
        3
    } else if e.job.source == "Manuell" {
        2
    } else if e.job.employer_board(e.board.as_ref()) {
        0
    } else {
        1
    }
}

/// Different IDs from the same employer platform must not share notes or
/// decisions, even for imported postings without a saved board.
fn distinct_board_jobs(a: &Entry, b: &Entry) -> bool {
    if a.job.page_item() || b.job.page_item() {
        return a.job.id != b.job.id && a.job.key() == b.job.key();
    }
    a.job.source == b.job.source
        && distance(a) == 0
        && distance(b) == 0
        && (a.job.id != b.job.id || a.board != b.board)
}

/// The most advanced decision counts for the whole group. "Ignoriert" only outranks "Neu".
fn progress(status: &str) -> usize {
    match status {
        "Neu" => 0,
        "Ignoriert" => 1,
        _ => 2 + STAGES.iter().position(|s| *s == status).unwrap_or(0),
    }
}

fn has_task(e: &Entry) -> bool {
    !e.follow_up.is_empty() || !e.next_task.trim().is_empty()
}

fn has_tracking(e: &Entry) -> bool {
    !e.notes.is_empty() || has_task(e)
}

/// A saved application always stays with its real source. Otherwise an explicit
/// correction, including "Neu" or "Ignoriert", wins over an older, higher stage.
fn decision(e: &Entry) -> (bool, u64, usize, bool) {
    (
        super::application_status(&e.status),
        e.decision_revision,
        progress(&e.status),
        has_tracking(e),
    )
}

/// Entries by group, renewed when entries change.
#[derive(Default)]
pub struct Groups {
    entries: Option<usize>,
    of: HashMap<String, Arc<Vec<String>>>,
}

fn candidates(entries: &BTreeMap<String, Entry>) -> HashMap<(bool, String), Vec<&String>> {
    let mut candidates: HashMap<_, Vec<&String>> = HashMap::new();
    for (key, e) in entries {
        if let Some(details) = identity(e) {
            candidates.entry((false, details)).or_default().push(key);
        }
        if let Some(url) = page(&e.job) {
            candidates.entry((true, url)).or_default().push(key);
        }
    }
    candidates.retain(|_, keys| {
        // Mass postings of one employer: comparing a few is enough.
        keys.truncate(40);
        keys.len() > 1
    });
    candidates
}

fn build(entries: &BTreeMap<String, Entry>) -> HashMap<String, Arc<Vec<String>>> {
    let mut links: HashMap<&String, HashSet<&String>> = HashMap::new();
    for ((by_url, _), keys) in candidates(entries) {
        // A shared link cannot resolve contradictory titles, employers or
        // places. Web hints may contain only a headline and the website name.
        let details = keys
            .iter()
            .map(|k| {
                let job = &entries[*k].job;
                if by_url && (job.independent_listing() || job.source == "Manuell") {
                    identity(&entries[*k])
                } else {
                    None
                }
            })
            .collect::<Vec<_>>();
        let texts: Vec<_> = keys
            .iter()
            .map(|k| vocabulary(&entries[*k].job.description))
            .collect();
        for (i, a) in keys.iter().enumerate() {
            for (j, b) in keys.iter().enumerate().skip(i + 1) {
                let (x, y) = (&entries[*a], &entries[*b]);
                if !distinct_board_jobs(x, y)
                    && !(by_url && x.job.link_conflicts(&y.job))
                    && !x.unresolved_heading(&y.job)
                    && !y.unresolved_heading(&x.job)
                    && !matches!((&details[i], &details[j]), (Some(a), Some(b)) if a != b)
                    && similar(&texts[i], &texts[j])
                    && !x.separate.contains(b)
                    && !y.separate.contains(a)
                {
                    links.entry(a).or_default().insert(b);
                    links.entry(b).or_default().insert(a);
                }
            }
        }
    }
    // The best source opens a group; others join when they match every member.
    let mut order: Vec<_> = links.keys().copied().collect();
    order.sort_by_key(|k| (distance(&entries[*k]), *k));
    let mut groups: Vec<Vec<String>> = Vec::new();
    let mut opened: HashMap<&String, usize> = HashMap::new();
    for key in order {
        let own = &links[key];
        let open: BTreeSet<usize> = own.iter().filter_map(|k| opened.get(*k)).copied().collect();
        let joined = open
            .into_iter()
            .find(|&n| groups[n].iter().all(|k| own.contains(k)));
        let n = joined.unwrap_or_else(|| {
            groups.push(Vec::new());
            groups.len() - 1
        });
        groups[n].push(key.clone());
        opened.insert(key, n);
    }
    let mut of = HashMap::new();
    for group in groups.into_iter().filter(|g| g.len() > 1) {
        let group = Arc::new(group);
        for key in group.iter() {
            of.insert(key.clone(), group.clone());
        }
    }
    of
}

pub(crate) struct ReminderEntry<'a> {
    pub key: &'a str,
    pub entry: &'a Entry,
    pub status: &'a str,
    pub follow_up: &'a str,
    pub deadline: Option<chrono::NaiveDate>,
}

impl Workspace {
    /// Only these job descriptions can affect duplicate detection in another profile.
    pub(crate) fn duplicate_candidates(&self) -> BTreeSet<String> {
        candidates(&self.entries)
            .into_values()
            .flatten()
            .cloned()
            .collect()
    }

    /// Similar postings can refer to distinct applications made before
    /// they were grouped. Never edit one application's task through another.
    pub(crate) fn separate_applications(&self, key: &str) -> bool {
        self.groups().get(key).is_some_and(|group| {
            group
                .iter()
                .filter(|k| super::application_status(&self.entries[*k].status))
                .nth(1)
                .is_some()
        })
    }

    /// Independent tasks remain visible until someone edits the group's follow-up.
    /// No peer entry is overwritten. A split or a later independent edit restores
    /// that source's own reminder without touching any other source.
    pub(crate) fn edited_follow_up(&mut self, tracker: &str) {
        let owner = self.entries.get_mut(tracker).unwrap();
        owner.follow_up_revision = owner.follow_up_revision.saturating_add(1);
        if self.separate_applications(tracker) {
            return;
        }
        let peers = self
            .group(tracker)
            .into_iter()
            .filter(|key| key != tracker && has_task(&self.entries[key]))
            .map(|key| {
                let revision = self.entries[&key].follow_up_revision;
                (key, revision)
            })
            .collect::<Vec<_>>();
        self.entries
            .get_mut(tracker)
            .unwrap()
            .shared_follow_up
            .extend(peers);
    }

    pub(crate) fn follow_up_visible(&self, key: &str) -> bool {
        !self.entries[key].follow_up.is_empty() && self.task_visible(key)
    }

    /// A due date is optional. Only an explicit edit to the shared task
    /// supersedes a previously independent task at the same revision.
    pub(crate) fn task_visible(&self, key: &str) -> bool {
        let e = &self.entries[key];
        if !has_task(e) {
            return false;
        }
        self.separate_applications(key)
            || self.groups().get(key).is_none_or(|group| {
                !group.iter().any(|other| {
                    other != key
                        && self.entries[other].shared_follow_up.get(key)
                            == Some(&e.follow_up_revision)
                })
            })
    }

    /// One deadline per saved vacancy, in the same source order as the list.
    /// The employer's own date takes precedence even if a feed says otherwise.
    /// The date window is applied at display time, also for inactive profiles.
    fn deadline(&self, key: &str, status: &str) -> Option<chrono::NaiveDate> {
        if !matches!(status, "Merkliste" | "In Arbeit") {
            return None;
        }
        let known = |e: &Entry| {
            if e.closed || e.initiative || !e.missing_since.is_empty() {
                return None;
            }
            super::parse_date(&e.job.details.expires)
        };
        let groups = self.groups();
        let Some(members) = groups.get(key) else {
            return known(&self.entries[key]);
        };
        let (source, day) = members
            .iter()
            .find_map(|k| known(&self.entries[k]).map(|d| (k, d)))?;
        (source == key).then_some(day)
    }

    /// Identical view for the active workspace and the reduced startup projection.
    /// A real application keeps its own status, including for its appointments.
    pub(crate) fn reminder_entries(&self) -> impl Iterator<Item = ReminderEntry<'_>> {
        self.entries.iter().filter_map(move |(key, e)| {
            let dated = !e.job.details.expires.is_empty();
            if e.follow_up.is_empty() && e.appointments.is_empty() && !dated {
                return None;
            }
            let follow_up = if self.follow_up_visible(key) {
                e.follow_up.as_str()
            } else {
                ""
            };
            let status = self.task_status(key);
            let deadline = if dated {
                self.deadline(key, status)
            } else {
                None
            };
            if follow_up.is_empty() && e.appointments.is_empty() && deadline.is_none() {
                return None;
            }
            Some(ReminderEntry {
                key,
                entry: e,
                status,
                follow_up,
                deadline,
            })
        })
    }

    /// Insertions change the count. Replacing a posting or splitting a group must
    /// invalidate it explicitly, even when the new text has the same length.
    pub(super) fn invalidate_groups(&mut self) {
        self.groups.get_mut().entries = None;
    }

    pub fn separate(&mut self, key: &str, other: &str) {
        self.invalidate_groups();
        for (a, b) in [(key, other), (other, key)] {
            if let Some(e) = self.entries.get_mut(a)
                && !e.separate.iter().any(|k| k == b)
            {
                e.separate.push(b.into());
            }
        }
    }

    /// All groups with more than one entry, by the key of each member.
    pub fn groups(&self) -> Ref<'_, HashMap<String, Arc<Vec<String>>>> {
        let entries = Some(self.entries.len());
        if self.groups.borrow().entries != entries {
            let of = build(&self.entries);
            *self.groups.borrow_mut() = Groups { entries, of };
        }
        Ref::map(self.groups.borrow(), |g| &g.of)
    }

    /// Entries for the same job including `key`, the employer's own posting first.
    pub fn group(&self, key: &str) -> Vec<String> {
        let groups = self.groups();
        groups
            .get(key)
            .map_or_else(|| vec![key.to_owned()], |g| g.to_vec())
    }

    /// One representative among the keys actually present in a sorted run.
    /// The employer's posting may have been added only in a *later* search.
    pub fn represented<'a>(&'a self, keys: &'a [String]) -> impl Iterator<Item = &'a String> {
        let groups = self.groups();
        keys.iter().filter(move |key| {
            self.entries.contains_key(*key)
                && groups.get(*key).is_none_or(|members| {
                    members.iter().find(|m| keys.binary_search(m).is_ok()) == Some(*key)
                })
        })
    }

    /// One first sighting per job, after the last source of this run was processed.
    /// The employer's posting represents a group only if *all* its members are new.
    /// Keep the sorted order for lookups and only inspect each group once.
    pub fn fresh_groups(&self, fresh: &[String]) -> Vec<String> {
        if fresh.is_empty() {
            return Vec::new();
        }
        let groups = self.groups();
        let new: HashSet<_> = fresh.iter().collect();
        fresh
            .iter()
            .filter(|key| {
                groups.get(*key).is_none_or(|members| {
                    members.first() == Some(*key)
                        && members.iter().all(|member| new.contains(member))
                })
            })
            .cloned()
            .collect()
    }

    /// The decision shown for the whole group. Keep the employer first on a tie.
    pub fn leading<'a>(&self, group: &'a [String]) -> Option<&'a String> {
        group
            .iter()
            .rev()
            .filter_map(|k| Some((k, decision(self.entries.get(k)?))))
            .max_by_key(|(_, priority)| *priority)
            .map(|(key, _)| key)
    }

    /// The tracker can predate an application through another posting. Never move
    /// or duplicate a note, application date, snapshot, version or sending lock.
    pub fn tracking<'a>(&self, group: &'a [String]) -> Option<&'a String> {
        group
            .iter()
            .rev()
            .filter_map(|key| self.entries.get(key).map(|e| (key, e)))
            .max_by_key(|(key, e)| {
                // A note edited while apart cannot reintroduce a superseded task.
                let current = !has_task(e) || self.task_visible(key);
                let used = has_tracking(e);
                // Between two existing notes a later change of status must
                // never switch which text is being edited.
                (
                    current,
                    e.tracking_revision,
                    used,
                    (!used).then(|| decision(e)),
                )
            })
            .map(|(key, _)| key)
    }

    /// When two applications exist, a third posting cannot be assigned to
    /// either of them. Its own appointments must survive a rejection elsewhere.
    fn task_owner(&self, key: &str) -> &Entry {
        if self.separate_applications(key) {
            &self.entries[key]
        } else {
            &self.entries[&self.status_key(key)]
        }
    }

    pub(crate) fn task_status(&self, key: &str) -> &str {
        &self.task_owner(key).status
    }

    /// A shared task can live at a different source from the application.
    /// After a correction the snapshot is history, not the current vacancy.
    pub(crate) fn task_posting(&self, key: &str) -> (&Job, Option<&super::Source>) {
        let owner = self.task_owner(key);
        if super::application_status(&owner.status)
            && let Some(job) = &owner.applied_job
        {
            return (job, owner.board.as_ref());
        }
        let local = &self.entries[key];
        (&local.job, local.board.as_ref())
    }

    pub fn tracker(&self, key: &str) -> String {
        if self.separate_applications(key) {
            return key.to_owned();
        }
        self.groups()
            .get(key)
            .and_then(|g| self.tracking(g))
            .cloned()
            .unwrap_or_else(|| key.to_owned())
    }

    /// If multiple applications already exist, each remains editable at its own source.
    pub fn status_key(&self, key: &str) -> String {
        if self
            .entries
            .get(key)
            .is_some_and(|e| super::application_status(&e.status))
        {
            return key.to_owned();
        }
        self.groups()
            .get(key)
            .and_then(|g| self.leading(g))
            .cloned()
            .unwrap_or_else(|| key.to_owned())
    }
}

#[cfg(test)]
mod tests {
    use super::super::Source;
    use super::*;

    fn job(source: &str, title: &str, company: &str, location: &str, text: &str) -> Job {
        Job {
            id: format!("{source}:{title}:{location}:{}", text.len()),
            source: source.into(),
            title: title.into(),
            company: company.into(),
            location: location.into(),
            description: text.into(),
            ..Default::default()
        }
    }

    #[test]
    fn two_alerts_from_one_sender_do_not_share_decisions() {
        for saved in [true, false] {
            let mut w = Workspace::default();
            for n in [1, 2] {
                let mut job = crate::mail::Lead {
                    title: "Koch".into(),
                    url: format!("https://example.org/jobs/{n}"),
                    sender: "example.org".into(),
                    date: String::new(),
                }
                .job();
                if saved {
                    job.company = "Siehe Anzeige (Mail von example.org)".into();
                }
                let key = w.add(job, None).unwrap();
                let e = w.entries.get_mut(&key).unwrap();
                assert!(e.employer().is_none());
                if n == 1 {
                    e.status = "Beworben".into();
                    e.notes = "erste Stelle".into();
                } else {
                    assert_eq!(w.status_key(&key), key);
                    assert_eq!(w.tracker(&key), key);
                }
            }
            assert_eq!(w.entries.len(), 2);
            assert!(w.groups().is_empty());
        }
    }

    #[test]
    fn repeats_are_linked_and_different_jobs_stay_separate() {
        let text = "Wundversorgung Medikamente Dokumentation Angehörige Schichtdienst Zuschläge Einarbeitung Fortbildung Betriebsrente Kantine Parkplatz Urlaub Teamleitung Station Klinik Geriatrie Examen Ausbildung Freude Verantwortung Hygiene Visite";
        let other = "Operationssaal Instrumente Narkose Anästhesie Chirurgie Bereitschaft Rufdienst Sterilgut Lagerung Patienten Vorbereitung Nachbereitung Assistenz Fachweiterbildung Tarifvertrag Kinderbetreuung Jobticket Wohnraum Umzug Notfall Schockraum Ambulanz";
        let mut w = Workspace::default();
        let mut add = |j: Job| w.add(j, None).unwrap();
        let a = add(job(
            "Personio",
            "Pflegefachkraft (m/w/d)",
            "Klinik Nord GmbH & Co. KG",
            "Köln",
            text,
        ));
        let b = add(job(
            "Arbeitnow",
            "PFLEGEFACHKRAFT",
            "klinik nord",
            "Koeln, Deutschland",
            text,
        ));
        for j in [
            job("Arbeitnow", "Pflegefachkraft", "Klinik Nord", "Bonn", text),
            job("Arbeitnow", "Pflegefachkraft", "Klinik Süd", "Köln", text),
            job(
                "Arbeitnow",
                "Pflegefachkraft Nachtdienst",
                "Klinik Nord",
                "Köln",
                text,
            ),
            job("Jobicy", "Pflegefachkraft", "Klinik Nord", "Köln", other),
            job("Jobicy", "Pflegefachkraft", "", "Köln", text),
        ] {
            add(j);
        }
        assert_eq!(w.groups().len(), 2, "{:?}", w.groups());
        assert_eq!(w.group(&b), w.group(&a));
        assert_eq!(w.entries.len(), 7);
    }

    #[test]
    fn equally_long_rewrites_can_split_and_rejoin_a_group() {
        let words = |prefix| (0..24).map(|i| format!("{prefix}{i} ")).collect::<String>();
        let original = words("Küche");
        let mut w = Workspace::default();
        let make = |source| job(source, "Koch", "Nord", "Köln", &original);
        let a = w.add(make("Personio"), None).unwrap();
        let mut feed = make("Arbeitnow");
        let b = w.add(feed.clone(), None).unwrap();
        assert_eq!(w.group(&a).len(), 2);
        feed.description = words("Garten");
        assert_eq!(feed.description.len(), original.len());
        assert_eq!(w.add(feed.clone(), None).unwrap(), b);
        assert_eq!(w.group(&a), std::slice::from_ref(&a));
        feed.description = original;
        w.add(feed, None);
        assert_eq!(w.group(&a).len(), 2);
    }

    #[test]
    fn a_shared_link_cannot_override_a_manually_recorded_city() {
        let url = "https://example.org/stelle";
        for source in ["Manuell", "Personio"] {
            for city in ["Berlin", "50667 Köln"] {
                let mut w = Workspace::default();
                let mut manual = job("Manuell", "Koch", "Nord GmbH", "Köln", "Küche");
                manual.url = url.into();
                manual.id = manual.key();
                let key = manual.key();
                w.capture(
                    key.clone(),
                    Entry {
                        job: manual,
                        status: "Beworben".into(),
                        notes: "Gespräch in Köln".into(),
                        ..Default::default()
                    },
                );
                let mut next = job(source, "Koch", "Nord", city, "Küche");
                next.url = format!("{url}/");
                let other = next.key();
                if source == "Manuell" {
                    next.id = other.clone();
                    w.capture(
                        other.clone(),
                        Entry {
                            job: next,
                            status: "Merkliste".into(),
                            ..Default::default()
                        },
                    );
                } else {
                    assert_eq!(w.add(next, None).as_ref(), Some(&other));
                }
                assert_ne!(other, key);
                assert_eq!(w.group(&key).contains(&other), city != "Berlin");
                let owner = if city == "Berlin" { &other } else { &key };
                assert_eq!(&w.status_key(&other), owner);
                assert_eq!(&w.tracker(&other), owner);
            }
        }
        // A web hit may name only the domain and a heading from the result.
        let mut w = Workspace::default();
        let mut manual = job("Manuell", "Koch", "Nord", "Köln", "Küche");
        manual.url = url.into();
        let key = w.add(manual, None).unwrap();
        let mut hit = job("SearXNG", "Stellenangebote", "example.org", "", "Kurz");
        hit.url = format!("{url}/");
        let hint = w.add(hit, None).unwrap();
        assert_ne!(hint, key);
        assert_eq!(w.group(&hint), [key, hint.clone()]);
    }

    #[test]
    fn an_old_web_hit_keeps_its_draft_when_the_city_is_recognised_on_refresh() {
        for (title, text) in [("Koch in Berlin", ""), ("Koch", "Arbeitsort: Berlin")] {
            let url = "https://example.org/stelle";
            let mut w = Workspace::default();
            let mut old = job("SearXNG", title, "example.org", "", text);
            old.id = format!("SearXNG::{url}");
            old.url = url.into();
            let board = Some(Source::new("SearXNG", ""));
            let key = w.add(old.clone(), board.clone()).unwrap();
            let e = w.entries.get_mut(&key).unwrap();
            e.notes = "Unterlagen geprüft".into();
            e.draft = "Entwurf für Berlin".into();
            w.changes.fresh.clear();

            let mut refreshed = old.clone();
            refreshed.location = "Berlin".into();
            assert_eq!(
                w.add(refreshed, board.clone()).as_deref(),
                Some(key.as_str())
            );
            assert!(w.changes.fresh.is_empty());
            assert_eq!(w.entries[&key].draft, "Entwurf für Berlin");
            assert_eq!(w.entries[&key].notes, "Unterlagen geprüft");
            assert_eq!(w.entries[&key].job.location, "Berlin");
            // Also protect a pre-upgrade record if the URL is already reused.
            w.entries.get_mut(&key).unwrap().job = old.clone();
            w.ids = Default::default();
            let mut another = old;
            another.title = "Koch".into();
            another.location = "Hamburg".into();
            another.description = "Arbeitsort: Hamburg".into();
            let new_key = w.add(another, board).unwrap();
            assert_ne!(key, new_key);
            assert!(w.entries[&new_key].draft.is_empty());
            assert!(w.entries[&new_key].notes.is_empty());
            assert_eq!(w.group(&key), [key]);
        }
    }

    #[test]
    fn web_hits_point_to_the_same_posting() {
        let mut w = Workspace::default();
        for (source, url) in [
            ("Greenhouse", "https://job-boards.greenhouse.io/x/jobs/1"),
            (
                "SearXNG",
                "https://boards.greenhouse.io/x/jobs/1?gh_src=abc",
            ),
            ("SearXNG", "https://boards.greenhouse.io/x/jobs/2"),
            ("Lever", "https://example.org/jobs?id=1"),
            ("Lever", "https://example.org/jobs?id=2"),
        ] {
            let mut j = job(source, url, "", "", "Kurz");
            j.url = url.into();
            w.add(j, None);
        }
        assert_eq!((w.entries.len(), w.groups().len()), (5, 2));
    }

    #[test]
    fn a_group_shares_its_status_and_can_be_split() {
        let mut w = Workspace::default();
        let mut keys = Vec::new();
        for (source, board, location) in [
            ("Adzuna", "de", "Cologne, Germany"),
            ("Arbeitnow", "", "50667 Köln"),
            ("Greenhouse", "nord", "Köln"),
        ] {
            let j = job(source, "Koch (m/w/d)", "Nord GmbH", location, "Kurz");
            keys.push(w.add(j, Some(Source::new(source, board))).unwrap());
        }
        let [web, feed, own] = &keys[..] else {
            panic!()
        };
        // The employer first, the excerpt last.
        let group = w.group(web);
        assert_eq!(group, [own.clone(), feed.clone(), web.clone()]);
        assert_eq!(w.leading(&group), Some(own));
        w.entries.get_mut(web).unwrap().status = "Ignoriert".into();
        assert_eq!(w.leading(&group), Some(web));
        w.entries.get_mut(feed).unwrap().status = "Beworben".into();
        assert_eq!(w.leading(&group), Some(feed));
        w.separate(own, feed);
        assert_eq!(w.group(feed), std::slice::from_ref(feed));
        assert_eq!(w.group(own), [own.clone(), web.clone()]);
        // Two openings on one board are two jobs.
        let mut second = job("Greenhouse", "Koch", "Nord GmbH", "Köln", "Kurz");
        second.id = "2".into();
        let second = w
            .add(second, Some(Source::new("Greenhouse", "nord")))
            .unwrap();
        assert!(!w.group(own).contains(&second));
    }

    #[test]
    fn fragments_that_name_a_job_are_kept() {
        let key = |url: &str| {
            Job {
                url: url.into(),
                ..Default::default()
            }
            .key()
        };
        let page = "https://example.org/jobs";
        for same in ["#apply", "#:~:text=Koch", "#section-2", "#utm_source=2026"] {
            assert_eq!(key(&format!("{page}{same}")), key(page), "{same}");
        }
        for other in ["#/job/123", "#!/stellen/koch", "#job-4711"] {
            assert_ne!(key(&format!("{page}{other}")), key(page), "{other}");
        }
        let mut w = Workspace::default();
        for n in [101, 102] {
            let mut j = job("Personio", "", "", "", "Kurz");
            j.id = n.to_string();
            j.url = format!("{page}#job-{n}");
            w.add(j, None);
        }
        assert_eq!((w.entries.len(), w.groups().len()), (2, 0));
    }

    fn identity(job: &Job) -> Option<String> {
        super::identity(&Entry {
            job: job.clone(),
            ..Default::default()
        })
    }

    #[test]
    fn titles_and_employers_are_normalised() {
        let same = |a: (&str, &str), b: (&str, &str)| {
            let id = |(t, c)| identity(&job("", t, c, "", ""));
            assert_eq!(id(a), id(b), "{a:?} {b:?}");
        };
        same(
            ("Entwickler*in (w/m/d)", "Müller AG"),
            ("Entwickler", "Mueller"),
        );
        same(("Java Entwickler", "X"), ("Entwickler (gn) Java", "X"));
        same(("Koch / m/w/x", "Hilfe e.V."), ("Koch", "Hilfe"));
        same(("Koch (all genders)", "X Inc."), ("Koch:in", "X"));
        for (form, short) in [
            ("Hilfe e. V.", "Hilfe"),
            ("Müller UG (haftungsbeschränkt)", "Müller UG"),
            ("Volksbank eG", "Volksbank"),
            ("X S.A.", "X"),
            ("X B.V.", "X"),
            ("Test G.m.b.H.", "Test"),
        ] {
            same(("Koch", form), ("Koch", short));
        }
        for marker in [
            "(mwd)",
            "(m-w-d)",
            "(m/w/i/t/d)",
            "(m/f/diverse)",
            "(männlich/weiblich/divers)",
            "(alle Geschlechter)",
        ] {
            same((&format!("Koch {marker}"), "X"), ("Koch", "X"));
        }
        assert_ne!(employer("Nord Co West"), employer("Nord West"));
        assert_ne!(
            identity(&job("", "Koch (Vollzeit)", "X", "", "")),
            identity(&job("", "Koch (Teilzeit)", "X", "", ""))
        );
        assert_ne!(
            identity(&job("", "C++ Entwickler", "X", "", "")),
            identity(&job("", "C# Entwickler", "X", "", ""))
        );
        assert_eq!(
            identity(&job("", "Koch in Köln", "X", "Köln", "")),
            identity(&job("", "Koch", "X", "Cologne", ""))
        );
    }
}
