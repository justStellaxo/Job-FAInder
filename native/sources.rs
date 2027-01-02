//! Read-only public job sources. Employer boards and feeds never receive search
//! terms, only SearXNG and Adzuna do; ranking happens locally. Several pages are read
//! where the provider documents paging, up to the cap in `policy`. Feeds are
//! cached on disk (one hour, Remotive six hours). Personio needs public XML on
//! the German host; Teamtailor and We Work Remotely need public RSS.
//! SearXNG results are web leads; their hosts may differ from the employers.
//! Only Adzuna uses a key, which belongs to the user. No detail-page requests and no
//! redirects, except for the single page a user pastes (see `page`).

use crate::Job;
use crate::model::{Listing, Source};
use anyhow::{Result, anyhow, bail, ensure};
use reqwest::{
    blocking::{Client, ClientBuilder, Response},
    redirect::Policy as Redirect,
};
use std::collections::{BTreeMap, HashSet};
use std::io::Read;
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};
use url::Url;

pub mod adzuna;
mod cache;
mod employers;
mod feeds;
mod link;
mod listings;
mod page;
mod policy;
mod portals;
mod posting;
mod web_jobs;
pub(crate) use web_jobs::{is_listing as web_listing, place as web_place};
mod xml;
pub use employers::{EMPLOYERS, employer_name};
pub use link::{detect, hint};
#[cfg(test)]
pub(crate) use page::postings as sample_postings;
pub use page::{POSTINGS as PREVIEW_LIMIT, read as read_page};
pub use policy::{Access, NRW_CREDIT, NRW_DATASET, NRW_LICENSE, POLICIES};
use policy::{Policy, policy};
pub use portals::portals;

#[cfg(test)]
mod tests;
#[cfg(test)]
pub(crate) use tests::pages as sample_pages;

pub const BOARDS: &[&str] = &[
    "Greenhouse",
    "Lever",
    "Lever EU",
    "Ashby",
    "SmartRecruiters",
    "Personio",
    "Recruitee",
    "Workable",
    "Teamtailor",
    "softgarden",
    "Pinpoint",
];

/// Boards that may deliver only their id instead of the employer's name.
pub const NAMELESS: &[&str] = &["Lever", "Lever EU", "Ashby", "Personio", "Pinpoint"];

pub const FEEDS: &[&str] = &[
    "Arbeitnow",
    "Jobicy",
    "Remote OK",
    "Remotive",
    "We Work Remotely",
    "Himalayas",
    "Nomado24",
    "Euro Remote Talent",
    "Remote Backend Jobs",
    "Karriere.NRW",
];

/// Use the same first spelling as the role editor even for an older saved
/// query. Remove duplicates before applying the providers' title limit.
pub fn terms(text: &str) -> impl Iterator<Item = &str> {
    let mut seen = HashSet::new();
    text.split([',', ';', '\n'])
        .map(str::trim)
        .filter(move |s| !s.is_empty() && seen.insert(s.to_lowercase()))
}

/// Countries and states following a city can belong to that same place.
/// Preserve the original spelling, including any postal code or brackets.
pub fn places(region: &str) -> Vec<&str> {
    let mut places = Vec::new();
    for line in region
        .split([';', '\n'])
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        if !line.contains(',') {
            places.push(line);
            continue;
        }
        let targets = crate::model::geo::targets(line);
        let mut starts = targets.iter().map(|t| t.range.start).peekable();
        let mut first = None;
        let mut offset = 0;
        for term in line.split(',') {
            let from = offset;
            offset += term.len() + 1;
            if term.trim().is_empty() {
                continue;
            }
            // The atlas omits state and country suffixes as separate targets.
            let new_place = starts.peek().is_some_and(|&n| n < offset);
            while starts.next_if(|&n| n < offset).is_some() {}
            if let Some(start) = first
                && new_place
            {
                places.push(line[start..from].trim_matches([',', ' ', '\t']));
            }
            if first.is_none() || new_place {
                first = Some(from);
            }
        }
        if let Some(start) = first {
            places.push(line[start..].trim_matches([',', ' ', '\t']));
        }
    }
    places
}

/// Keep the data licence with offline exports, including a proof of applications.
pub fn export_credit(source: &str) -> String {
    match source {
        "Karriere.NRW" => {
            format!("Karriere.NRW · {NRW_CREDIT} · dl-de/by-2-0 {NRW_LICENSE} · {NRW_DATASET}")
        }
        _ => String::new(),
    }
}

fn endpoint(source: &str, board: &str) -> Result<Url> {
    if BOARDS.contains(&source) {
        ensure!(
            (1..=50).contains(&board.len())
                && board.as_bytes()[0].is_ascii_alphanumeric()
                && board
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_')),
            tr!("Invalid employer ID.", "Ungültige Arbeitgeber-ID.")
        );
        if matches!(
            source,
            "Personio" | "Recruitee" | "Teamtailor" | "softgarden" | "Pinpoint"
        ) {
            ensure!(
                !board.contains('_') && !board.ends_with('-'),
                tr!("Invalid subdomain.", "Ungültige Subdomain.")
            );
        }
    }
    let address = match source {
        "Greenhouse" => {
            format!("https://boards-api.greenhouse.io/v1/boards/{board}/jobs?content=true")
        }
        "Lever" => format!("https://api.lever.co/v0/postings/{board}?mode=json"),
        "Lever EU" => format!("https://api.eu.lever.co/v0/postings/{board}?mode=json"),
        "Ashby" => format!(
            "https://api.ashbyhq.com/posting-api/job-board/{board}?includeCompensation=true"
        ),
        "SmartRecruiters" => {
            format!("https://api.smartrecruiters.com/v1/companies/{board}/postings?limit=100")
        }
        "Personio" => format!("https://{board}.jobs.personio.de/xml"),
        "Recruitee" => format!("https://{board}.recruitee.com/api/offers/"),
        "Workable" => {
            format!("https://apply.workable.com/api/v1/widget/accounts/{board}?details=true")
        }
        "Teamtailor" => format!("https://{board}.teamtailor.com/jobs.rss?per_page=100"),
        "softgarden" => format!("https://{board}.career.softgarden.de/jobs.feed.json"),
        // A locale prefix returns 404 on boards that lack that translation.
        "Pinpoint" => format!(
            "https://{board}.pinpointhq.com/postings.json?utm_medium=job_board&utm_source=Job-FAInder"
        ),
        "Arbeitnow" => "https://www.arbeitnow.com/api/job-board-api".into(),
        "Jobicy" => "https://jobicy.com/api/jobs?count=100".into(),
        "Remote OK" => "https://remoteok.com/api".into(),
        "Remotive" => "https://remotive.com/api/remote-jobs".into(),
        "We Work Remotely" => "https://weworkremotely.com/remote-jobs.rss".into(),
        "Himalayas" => "https://himalayas.app/jobs/api?limit=20".into(),
        "Nomado24" => "https://api.nomado24.de/api/public/v1/jobs?per_page=100".into(),
        "Euro Remote Talent" => {
            "https://euroremotetalent.com/remote-jobs-api.json?limit=100".into()
        }
        "Remote Backend Jobs" => {
            "https://www.remotebackendjobs.com/api/jobs?regions=europe,worldwide&limit=50".into()
        }
        "Karriere.NRW" => "https://api.karriere.nrw/v1.0/opennrw/suche".into(),
        _ => bail!(tr!("Unknown job source.", "Unbekannte Stellenquelle.")),
    };
    Ok(Url::parse(&address)?)
}

fn local(url: &Url) -> bool {
    matches!(url.host_str(), Some("127.0.0.1" | "localhost" | "[::1]"))
}

fn search_url(base: &str, query: &str, location: &str) -> Result<Url> {
    let mut url = Url::parse(base.trim()).map_err(|_| {
        anyhow!(tr!(
            "Invalid SearXNG address.",
            "Ungültige SearXNG-Adresse."
        ))
    })?;
    ensure!(
        matches!(url.scheme(), "https" | "http")
            && local(&url)
            && url.username().is_empty()
            && url.password().is_none()
            && url.query().is_none()
            && url.fragment().is_none(),
        tr!(
            "SearXNG requires a local HTTP(S) URL without credentials or parameters.",
            "SearXNG: Lokale HTTP(S)-Adresse ohne Zugangsdaten oder Parameter angeben."
        )
    );
    let mut path = url.path().trim_end_matches('/').to_owned();
    if !path.ends_with("/search") {
        path.push_str("/search");
    }
    url.set_path(&path);
    let terms = web_jobs::query(query, location);
    url.query_pairs_mut()
        .append_pair("q", &terms)
        .append_pair("format", "json")
        .append_pair("language", "de");
    Ok(url)
}

const MAX_BYTES: u64 = 20_000_000;
const PAUSE: Duration = Duration::from_millis(500);
/// Titles searched for in one run.
pub(crate) const TITLES: usize = 3;

pub(crate) fn check(cancel: &AtomicBool) -> Result<()> {
    if cancel.load(Ordering::Relaxed) {
        bail!(tr!("Canceled.", "Abgebrochen."));
    }
    Ok(())
}

fn send(client: ClientBuilder, url: &Url, cancel: &AtomicBool) -> Result<Response> {
    // Never propagate reqwest errors: they can include the full URL and query.
    let request = client
        .user_agent(concat!("Job-FAInder/", env!("CARGO_PKG_VERSION")))
        .connect_timeout(Duration::from_secs(5))
        .timeout(Duration::from_secs(20))
        .redirect(Redirect::none())
        .build()
        .map_err(|_| {
            anyhow!(tr!(
                "Could not prepare connection.",
                "Verbindung konnte nicht vorbereitet werden."
            ))
        })?
        .get(url.clone());
    check(cancel)?;
    request.send().map_err(|err| {
        anyhow!(if err.is_timeout() {
            tr!(
                "Request timed out. Try again later.",
                "Zeitüberschreitung beim Abruf. Später erneut versuchen."
            )
        } else {
            tr!(
                "Connection failed. Check internet access and address, then retry.",
                "Keine Verbindung. Internetzugang und Adresse prüfen, dann erneut versuchen."
            )
        })
    })
}

const ADZUNA_DENIED: &str =
    "Adzuna lehnt die Zugangsdaten ab. App-ID und Schlüssel auf der Suchseite prüfen";
const THROTTLED: &str = "Zu viele Anfragen. Später erneut versuchen";

/// Some services return a normal HTTP response with an explicit error code.
/// Match known reasons only. Never copy provider-supplied errors into this message.
fn json_refusal(reason: &str, denied: &'static str) -> Option<&'static str> {
    let reason = reason.trim().to_ascii_lowercase().replace(['_', '-'], " ");
    match reason.as_str() {
        "429"
        | "http 429"
        | "too many requests"
        | "rate limit exceeded"
        | "rate limited"
        | "quota exceeded" => Some(THROTTLED),
        "401"
        | "403"
        | "http 401"
        | "http 403"
        | "authentication error"
        | "unauthorized"
        | "forbidden"
        | "access denied"
        | "captcha" => Some(denied),
        _ => None,
    }
}

/// What a refused request means and what the user can do about it.
fn refusal(policy: &Policy, code: u16) -> String {
    let text = match (code, policy.name) {
        (403, "SearXNG") => {
            return tr!(
                "JSON disabled. Check search.formats in SearXNG.",
                "JSON gesperrt. search.formats in SearXNG prüfen."
            )
            .into();
        }
        (401 | 403, "Recruitee") => {
            tr!(
                "Recruitee now requires an employer token for this board. This applies to all boards from 10 Feb 2027. Remove it and use the careers page in a browser",
                "Recruitee gibt dieses Board nur noch mit einem Token des Arbeitgebers frei. Das gilt ab 10.02.2027 für alle Boards. Board entfernen und die Karriereseite im Browser verfolgen"
            )
        }
        (401 | 403, "Adzuna") => ADZUNA_DENIED,
        (401 | 403 | 451, _) => tr!(
            "Provider refused access. View jobs in your browser",
            "Der Anbieter lehnt den Abruf ab. Stellen dort im Browser ansehen"
        ),
        (407, _) => tr!(
            "Proxy requires sign-in. Check connection",
            "Der Proxy verlangt eine Anmeldung. Verbindung prüfen"
        ),
        (404, "Lever") => {
            tr!(
                "Board missing. Check board ID. For jobs.eu.lever.co select “Lever EU”",
                "Board nicht gefunden. Board-ID prüfen; steht das Board unter jobs.eu.lever.co, „Lever EU“ wählen"
            )
        }
        (404 | 410, _) if policy.access == Access::Api => {
            tr!(
                "Board missing. Check its ID on the careers page or remove it",
                "Board nicht gefunden. Board-ID auf der Karriereseite prüfen oder das Board entfernen"
            )
        }
        (404 | 410, _) => tr!(
            "Source missing. Provider changed its address",
            "Stellenquelle nicht gefunden. Der Anbieter hat die Adresse geändert"
        ),
        (429, _) => THROTTLED,
        (300..=399, _) => {
            tr!(
                "Redirect blocked. Check the employer’s careers page for another address or platform",
                "Weiterleitung blockiert. Der Arbeitgeber nutzt vermutlich eine andere Adresse oder Plattform; Karriereseite im Browser prüfen"
            )
        }
        (500..=599, _) => tr!(
            "Provider unavailable. Try again later",
            "Störung beim Anbieter. Später erneut versuchen"
        ),
        _ => tr!(
            "Unexpected response. Try again later",
            "Unerwartete Antwort. Später erneut versuchen"
        ),
    };
    format!("{text} (HTTP {code}).")
}

/// A refusal applies to the whole search, not just the current title.
/// Only include local messages here, never a request URL or response body.
#[derive(Debug)]
pub(crate) struct SourceStop(pub(crate) String);

impl std::fmt::Display for SourceStop {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for SourceStop {}

fn check_status(policy: &Policy, code: u16, retry_after: bool) -> Result<()> {
    match code {
        200..=299 => Ok(()),
        401 | 403 | 407 | 429 | 451 => Err(anyhow!(SourceStop(refusal(policy, code)))),
        503 if retry_after => Err(anyhow!(SourceStop(
            tr!(
                "Provider requested a pause. Try again later (HTTP 503).",
                "Der Anbieter bittet um eine Pause. Später erneut versuchen (HTTP 503)."
            )
            .into()
        ))),
        _ => Err(anyhow!(refusal(policy, code))),
    }
}

fn download(policy: &Policy, url: &Url, cancel: &AtomicBool) -> Result<String> {
    check(cancel)?;
    let mut client = Client::builder();
    if policy.access == Access::Search && local(url) {
        client = client.no_proxy();
    } else {
        ensure!(
            policy.permits(url),
            tr!(
                "Access to this source is not allowed.",
                "Abruf für diese Quelle nicht erlaubt."
            )
        );
    }
    let response = send(client, url, cancel)?;
    let code = response.status().as_u16();
    let retry_after = response
        .headers()
        .contains_key(reqwest::header::RETRY_AFTER);
    check_status(policy, code, retry_after)?;
    String::from_utf8(content(response, cancel)?)
        .map_err(|_| anyhow!(tr!("Response is not UTF-8.", "Antwort ist kein UTF-8.")))
}

fn content(mut response: Response, cancel: &AtomicBool) -> Result<Vec<u8>> {
    // The client timeout restarts with every read, so bound the whole body here.
    let deadline = Instant::now() + Duration::from_secs(60);
    let mut body = Vec::new();
    let mut chunk = vec![0; 65_536];
    loop {
        check(cancel)?;
        if Instant::now() > deadline {
            bail!(tr!("Request timed out.", "Zeitüberschreitung beim Abruf."));
        }
        let count = response.read(&mut chunk).map_err(|_| {
            anyhow!(tr!(
                "Cannot read response.",
                "Antwort konnte nicht gelesen werden."
            ))
        })?;
        if count == 0 {
            break;
        }
        body.extend_from_slice(&chunk[..count]);
        ensure!(
            body.len() as u64 <= MAX_BYTES,
            tr!("Response exceeds 20 MB.", "Antwort größer als 20 MB.")
        );
    }
    Ok(body)
}

/// Everything one source delivered. `loaded` counts all received entries;
/// `jobs`, `inactive`, `repeated`, `guides`, `directories` and `rejected` add up to it.
#[derive(Default, Debug)]
pub struct Batch {
    pub jobs: Vec<Job>,
    /// Set if pages are missing; the jobs read before are kept.
    pub error: Option<String>,
    /// The error suspended further requests, including other Adzuna countries.
    pub(crate) stopped: bool,
    /// Actual feed download, even when a later search replays the cached pages.
    pub(crate) fetched: Option<chrono::DateTime<chrono::Local>>,
    loaded: usize,
    inactive: usize,
    /// An expired or explicitly closed posting is still present on the board.
    closed: BTreeMap<String, String>,
    repeated: usize,
    /// Another engine or query may show the only relevant passage. Retain
    /// eligible alternatives only until the last SearXNG page arrives.
    web_alternatives: Vec<Job>,
    /// Valid web results that describe a profession instead of a vacancy.
    guides: usize,
    /// Portals and web results without an individual vacancy.
    directories: usize,
    rejected: usize,
    pages: usize,
    notes: Vec<String>,
    engines: BTreeMap<String, String>,
    seen: HashSet<String>,
    /// Matching jobs according to the provider.
    total: Option<i64>,
}

impl From<Vec<Job>> for Batch {
    fn from(jobs: Vec<Job>) -> Self {
        Self {
            loaded: jobs.len(),
            seen: jobs.iter().map(|j| j.listing_id().into_owned()).collect(),
            pages: 1,
            jobs,
            ..Default::default()
        }
    }
}

impl Batch {
    fn engine_refusal(&self) -> Option<&'static str> {
        self.engines.values().find_map(|reason| {
            json_refusal(
                reason,
                tr!(
                    "A search engine denied access. Web search paused",
                    "Eine Suchmaschine verweigert den Zugriff. Websuche pausiert"
                ),
            )
        })
    }

    /// Run log line. `accepted` and `filtered` come from the profile rules.
    pub fn report(&self, accepted: usize, filtered: usize, time: Duration) -> String {
        let mut parts = vec![
            tr_format!("{} loaded", "{} geladen", self.loaded),
            tr_format!("{accepted} imported", "{accepted} übernommen"),
            tr_format!("{filtered} filtered", "{filtered} gefiltert"),
            tr_format!("{} discarded", "{} verworfen", self.rejected),
        ];
        for (count, label) in [
            (
                self.inactive,
                tr!("expired or closed", "abgelaufen oder geschlossen"),
            ),
            (self.repeated, tr!("duplicates", "doppelt")),
            (
                self.directories,
                tr!(
                    "web results without a matching listing",
                    "Webtreffer ohne passende Einzelanzeige"
                ),
            ),
            (
                self.guides,
                if self.guides == 1 {
                    tr!("information page skipped", "Infoseite ausgelassen")
                } else {
                    tr!("information pages skipped", "Infoseiten ausgelassen")
                },
            ),
        ] {
            if count > 0 {
                parts.push(format!("{count} {label}"));
            }
        }
        if self.pages > 1 {
            parts.push(tr_format!("{} pages", "{} Seiten", self.pages));
        }
        parts.push(format!("{:.1} s", time.as_secs_f32()).replace('.', ","));
        parts.extend(self.notes.iter().cloned());
        if !self.engines.is_empty() {
            let engines = self.engines.iter();
            let engines: Vec<_> = engines
                .map(|(n, reason)| format!("{n} ({reason})"))
                .collect();
            parts.push(tr_format!(
                "search engines failed: {}",
                "ausgefallene Suchmaschinen: {}",
                engines.join(", ")
            ));
        }
        if let Some(err) = &self.error {
            parts.push(tr_format!("incomplete: {err}", "unvollständig: {err}"));
        }
        parts.join(" · ")
    }

    /// Whether every job of the source was read, so that a missing one is gone there.
    pub fn complete(&self) -> bool {
        self.error.is_none()
            && self.rejected == 0
            && !self
                .notes
                .iter()
                .any(|n| n.starts_with(tr!("shortened", "gekürzt")))
    }

    /// The ID index remains available after handing the active jobs to the workspace.
    pub fn listing(&self, source: &Source, id: &str) -> Listing {
        if id.is_empty() || !BOARDS.contains(&source.name.as_str()) {
            return Listing::Unknown;
        }
        if let Some(expires) = self.closed.get(id) {
            Listing::Closed {
                expires: expires.clone(),
            }
        } else if self.seen.contains(id) {
            Listing::Open
        } else if self.complete() && (source.name != "SmartRecruiters" || self.loaded > 0) {
            Listing::Missing
        } else {
            Listing::Unknown
        }
    }

    /// A duplicate may be the only original snippet containing a complete
    /// role. Never merge snippets, add network requests or change the totals.
    fn prefer_web_matches(&mut self, query: &str, cancel: &AtomicBool) {
        let alternatives = std::mem::take(&mut self.web_alternatives);
        if alternatives.is_empty() || cancel.load(Ordering::Relaxed) {
            return;
        }
        let profile = crate::model::Profile {
            targeted: true,
            query: query.to_owned(),
            ..Default::default()
        };
        let positions = self
            .jobs
            .iter()
            .enumerate()
            .map(|(index, job)| (job.listing_id().into_owned(), index))
            .collect::<BTreeMap<_, _>>();
        for candidate in alternatives {
            // Cancellation stops tie-breaking, but never loses completed pages.
            if cancel.load(Ordering::Relaxed) {
                break;
            }
            if let Some(&index) = positions.get(candidate.listing_id().as_ref())
                && self.jobs[index] != candidate
                && profile.judge(&self.jobs[index]).is_err()
                && profile.judge(&candidate).is_ok()
            {
                self.jobs[index] = candidate;
            }
        }
    }

    /// Adds the result of a further search.
    fn absorb(&mut self, other: Batch) {
        for job in other.jobs {
            if self.seen.insert(job.listing_id().into_owned()) {
                self.jobs.push(job);
            } else {
                self.repeated += 1;
                if job.source == "SearXNG" {
                    self.web_alternatives.push(job);
                }
            }
        }
        self.web_alternatives.extend(other.web_alternatives);
        self.loaded += other.loaded;
        self.inactive += other.inactive;
        self.repeated += other.repeated;
        self.guides += other.guides;
        self.directories += other.directories;
        self.rejected += other.rejected;
        self.pages += other.pages;
        self.engines.extend(other.engines);
        self.error = self.error.take().or(other.error);
        for note in other.notes {
            if !self.notes.contains(&note) {
                self.notes.push(note);
            }
        }
    }

    fn shorten(&mut self, total: Option<i64>) {
        self.notes.push(match total {
            Some(total) if total > self.loaded as i64 => {
                tr_format!(
                    "shortened ({} of {total})",
                    "gekürzt ({} von {total})",
                    self.loaded
                )
            }
            _ => tr_format!(
                "shortened after page {}",
                "gekürzt nach Seite {}",
                self.pages
            ),
        });
    }
}

fn wait(pause: Duration, cancel: &AtomicBool) {
    let resume = Instant::now() + pause;
    while Instant::now() < resume && !cancel.load(Ordering::Relaxed) {
        std::thread::sleep(Duration::from_millis(25));
    }
}

/// Reads pages until the provider reports the end, the cap is reached, a page
/// fails or the user cancels. Only a failing first page loses the whole source.
fn collect(
    policy: &Policy,
    board: &str,
    base: &Url,
    pause: Duration,
    cancel: &AtomicBool,
    mut get: impl FnMut(&Url) -> Result<String>,
) -> Result<Batch> {
    let mut batch = Batch::default();
    let mut url = base.clone();
    let mut bytes = 0;
    let mut unstable_total = false;
    loop {
        let page = check(cancel).and_then(|_| get(&url)).and_then(|body| {
            bytes += body.len() as u64;
            listings::read(policy.name, board, &body, &mut batch)
        });
        let page = match page {
            Ok(page) => page,
            Err(err) if batch.pages == 0 => return Err(err),
            Err(err) => {
                batch.stopped = err.is::<SourceStop>();
                batch.error = Some(tr_format!(
                    "Page {}: {err}",
                    "Seite {}: {err}",
                    batch.pages + 1
                ));
                break;
            }
        };
        batch.pages += 1;
        if policy.name == "SmartRecruiters" {
            // Finish all available pages but never infer removals from a
            // result whose total disappeared or changed between requests.
            unstable_total |= page.total.is_none_or(|n| n < batch.loaded as i64)
                || batch.total.is_some() && page.total != batch.total;
            batch.total = batch.total.max(page.total);
        } else {
            batch.total = page.total;
        }
        let stalled = page.repeated && policy.access != Access::Search;
        let Some(next) = page.next.filter(|_| !page.repeated) else {
            if stalled || page.total.is_some_and(|total| total > batch.loaded as i64) {
                batch.shorten(page.total);
            } else if matches!(
                policy.name,
                "Remote OK" | "We Work Remotely" | "Euro Remote Talent"
            ) {
                batch.notes.push(
                    tr!(
                        "Feed only includes recent jobs",
                        "Feed enthält nur neueste Stellen"
                    )
                    .into(),
                );
            }
            break;
        };
        if batch.pages >= policy.pages || bytes > MAX_BYTES {
            batch.shorten(page.total);
            break;
        }
        if policy.name == "SearXNG"
            && let Some(reason) = batch.engine_refusal()
        {
            batch.error = Some(format!("{reason}."));
            batch.stopped = true;
            break;
        }
        wait(pause, cancel);
        url = base.clone();
        url.query_pairs_mut().append_pair(policy.param, &next);
    }
    if policy.name == "SmartRecruiters" && batch.error.is_none() {
        if batch.loaded == 0 {
            batch.error = Some(EMPTY_SMART_BOARD.into());
        } else if unstable_total
            && !batch
                .notes
                .iter()
                .any(|n| n.starts_with(tr!("shortened", "gekürzt")))
        {
            batch.error = Some(tr!("SmartRecruiters returned no reliable total. Results may be incomplete. Refresh this source.", "SmartRecruiters meldet keine verlässliche Gesamtzahl. Die Liste kann Lücken haben. Bitte die Quelle erneut abrufen.").into());
        }
    }
    // Repeated IDs can hide an omitted posting even on a single page whose
    // row count matches the board's total. Overlap is normal for search results.
    if BOARDS.contains(&policy.name) && batch.repeated > 0 && batch.error.is_none() {
        batch.error = Some(format!(
            "{} hat Stellen mehrfach geliefert. Die Liste kann Lücken haben. Bitte die Quelle erneut abrufen.",
            policy.name
        ));
    }
    if !batch.engines.is_empty() && batch.loaded == 0 && batch.error.is_none() {
        batch.error = Some(
            tr!(
                "No response from search engines. Try again later.",
                "Keine Antwort der Suchmaschinen. Später erneut versuchen."
            )
            .into(),
        );
    }
    if policy.access == Access::Api {
        let missing = batch.jobs.iter().filter(|j| !j.has_description()).count();
        if missing > 0 {
            batch.notes.push(tr_format!(
                "{missing} without description",
                "{missing} ohne Stellentext"
            ));
        }
    }
    Ok(batch)
}

/// One search per title. Several titles get one page each, a single one all pages.
/// A failing search does not lose the others.
fn searches(
    policy: &Policy,
    board: &str,
    bases: &[Url],
    pause: Duration,
    cancel: &AtomicBool,
    mut get: impl FnMut(&Url) -> Result<String>,
) -> Result<Batch> {
    let rule = Policy {
        pages: if bases.len() > 1 { 1 } else { policy.pages },
        ..*policy
    };
    let mut sum: Option<Batch> = None;
    let mut failed = None;
    for (i, base) in bases.iter().enumerate() {
        if i > 0 {
            wait(4 * pause, cancel);
        }
        match (
            collect(&rule, board, base, pause, cancel, &mut get),
            &mut sum,
        ) {
            (Ok(batch), Some(sum)) => sum.absorb(batch),
            (Ok(batch), None) => sum = Some(batch),
            (Err(err), _) if err.is::<SourceStop>() => {
                // A previous transient failure must not mask this refusal.
                failed = Some((i + 1, err));
                break;
            }
            (Err(err), _) => failed = failed.or(Some((i + 1, err))),
        }
        if policy.name == "SearXNG"
            && i + 1 < bases.len()
            && let Some(reason) = sum.as_ref().and_then(Batch::engine_refusal)
        {
            failed = Some((i + 1, anyhow!(SourceStop(format!("{reason}.")))));
            break;
        }
    }
    match (sum, failed) {
        (Some(mut sum), Some((n, err))) => {
            sum.stopped = err.is::<SourceStop>();
            sum.error = Some(tr_format!("Title {n}: {err}", "Titel {n}: {err}"));
            Ok(sum)
        }
        (Some(sum), None) => Ok(sum),
        (None, Some((_, err))) => Err(err),
        (None, None) => bail!(tr!("Enter a search term.", "Bitte Suchbegriff eintragen.")),
    }
}

fn clock(stamp: i64) -> String {
    chrono::DateTime::from_timestamp(stamp, 0)
        .map(|time| {
            time.with_timezone(&chrono::Local)
                .format("%d.%m. %H:%M")
                .to_string()
        })
        .unwrap_or_default()
}

/// Answers from the cache while the provider's interval runs. Cached bodies are
/// parsed again, which re-evaluates expiry dates.
fn cached_feed(
    policy: &Policy,
    base: &Url,
    dir: &Path,
    pause: Duration,
    cancel: &AtomicBool,
    mut get: impl FnMut(&Url) -> Result<String>,
) -> Result<Batch> {
    check(cancel)?;
    let now = chrono::Utc::now().timestamp();
    if let Some(entry) = cache::load(dir, policy.name, policy.ttl(), now) {
        let next = clock(entry.expires(policy.ttl()));
        let mut pages = entry.pages.into_iter();
        let replay = collect(policy, "latest", base, Duration::ZERO, cancel, |_| {
            check(cancel)?;
            pages
                .next()
                .ok_or_else(|| anyhow!(tr!("Missing page.", "Seite fehlt.")))
        });
        return match replay {
            Ok(mut batch) => {
                batch.fetched = chrono::DateTime::from_timestamp(entry.fetched, 0)
                    .map(|t| t.with_timezone(&chrono::Local));
                batch.error = entry.error.or(batch.error);
                batch.notes.push(tr_format!(
                    "Cached on {}, next fetch from {next}",
                    "Zwischenspeicher vom {}, nächster Abruf ab {next}",
                    clock(entry.fetched)
                ));
                Ok(batch)
            }
            Err(error) => {
                let message = entry.error.unwrap_or_else(|| error.to_string());
                bail!("{message} Nächster Abruf ab {next}.")
            }
        };
    }
    // Reserve the entire interval before the first GET. A crash or failed
    // write after that must not make an immediate retry possible.
    let mut entry = cache::Entry {
        fetched: now,
        pages: Vec::new(),
        error: Some(
            tr!(
                "Last request interrupted.",
                "Der letzte Abruf wurde unterbrochen."
            )
            .into(),
        ),
    };
    cache::save(dir, policy.name, &entry).map_err(|_| {
        anyhow!(tr!("Cannot write cache. Request skipped because the minimum interval could not be saved.", "Zwischenspeicher nicht beschreibbar. Kein Abruf möglich, da sich der Mindestabstand nicht speichern lässt."))
    })?;
    let mut result = collect(policy, "latest", base, pause, cancel, |url| {
        check(cancel)?;
        let body = get(url)?;
        entry.pages.push(body.clone());
        Ok(body)
    });
    entry.error = match &result {
        Ok(batch) => batch.error.clone(),
        Err(err) => Some(err.to_string()),
    };
    entry.fetched = chrono::Utc::now().timestamp();
    if let Ok(batch) = &mut result {
        batch.fetched = chrono::DateTime::from_timestamp(entry.fetched, 0)
            .map(|t| t.with_timezone(&chrono::Local));
    }
    if cache::save(dir, policy.name, &entry).is_err()
        && let Ok(batch) = &mut result
    {
        batch
            .notes
            .push(tr!("Cannot write cache", "Zwischenspeicher nicht beschreibbar").into());
    }
    result
}

pub struct Context<'a> {
    pub query: &'a str,
    pub location: &'a str,
    /// Loopback base URL or `/search` endpoint with JSON enabled.
    pub searx_url: &'a str,
    /// Required for public feeds. Boards and local searches do not use it.
    pub feeds: Option<&'a Path>,
    /// The user's own Adzuna access.
    pub adzuna: Option<&'a adzuna::Key>,
    pub cancel: &'a AtomicBool,
}

/// One request before a board is saved. Names an example, because a wrong id may
/// belong to another employer.
pub fn probe(source: &Source, cancel: &AtomicBool) -> Result<String> {
    ensure!(
        BOARDS.contains(&source.name.as_str()),
        tr!("Not an employer board.", "Kein Arbeitgeberboard.")
    );
    let base = endpoint(&source.name, &source.board)?;
    let policy = policy(&source.name)
        .ok_or_else(|| anyhow!(tr!("Unknown job source.", "Unbekannte Stellenquelle.")))?;
    let rule = Policy {
        pages: 1,
        ..*policy
    };
    let batch = collect(&rule, &source.board, &base, PAUSE, cancel, |url| {
        download(policy, url, cancel)
    })?;
    summary(source, &batch)
}

const EMPTY_SMART_BOARD: &str = "Keine Stellen gefunden. SmartRecruiters antwortet auch bei einer falschen ID so. Schreibweise auf der Karriereseite prüfen.";

fn summary(source: &Source, batch: &Batch) -> Result<String> {
    let label = source.label();
    let count = batch.total.unwrap_or_default().max(batch.loaded as i64);
    ensure!(
        count > 0 || source.name != "SmartRecruiters",
        EMPTY_SMART_BOARD
    );
    ensure!(
        !batch.jobs.is_empty() || batch.complete(),
        tr!(
            "No usable listings in the response. Results incomplete. Check the careers page in a browser.",
            "Keine verwendbare Anzeige in der Antwort. Die Stellenliste ist unvollständig. Karriereseite im Browser prüfen."
        )
    );
    let noun = if count == 1 { "Stelle" } else { "Stellen" };
    Ok(match batch.jobs.first() {
        Some(job)
            if job.company == source.board
                && employer_name(source).is_none()
                && (NAMELESS.contains(&source.name.as_str()) || source.name == "Greenhouse") =>
        {
            format!(
                "{label}: {count} {noun} gefunden, zum Beispiel „{}“ (Board-Kennung {})",
                job.title, source.board
            )
        }
        Some(job) => format!(
            "{label}: {count} {noun} gefunden, zum Beispiel „{}“ bei {}",
            job.title,
            if job.company == source.board {
                employer_name(source).unwrap_or(&job.company)
            } else {
                &job.company
            }
        ),
        None if count > 0 => format!("{label}: {count} {noun} gefunden, davon keine offen"),
        None => format!("{label}: Board gefunden, zurzeit ohne offene Stellen"),
    })
}

/// Read only the snippets returned by the configured loopback engine.
fn web_searches(
    policy: &Policy,
    cx: &Context,
    pause: Duration,
    get: impl FnMut(&Url) -> Result<String>,
) -> Result<Batch> {
    let bases = terms(cx.query)
        .take(TITLES)
        .map(|title| search_url(cx.searx_url, title, cx.location))
        .collect::<Result<Vec<_>>>()?;
    let mut batch = searches(policy, "", &bases, pause, cx.cancel, get)?;
    batch.prefer_web_matches(cx.query, cx.cancel);
    Ok(batch)
}

/// Blocking GETs. `board` is an employer slug; feeds always use "latest".
pub fn fetch(source: &str, board: &str, cx: &Context) -> Result<Batch> {
    let Some(policy) = policy(source) else {
        bail!(tr!("Unknown job source.", "Unbekannte Stellenquelle."))
    };
    ensure!(
        policy.access != Access::External,
        "{}",
        tr_format!(
            "Open {source} in your browser.",
            "{source} wird nur extern im Browser geöffnet."
        )
    );
    let get = |url: &Url| download(policy, url, cx.cancel);
    let board = board.trim();
    if matches!(source, "SearXNG" | "Adzuna") {
        let locations = places(cx.location);
        let mut batch = if source == "Adzuna" {
            let titles = terms(cx.query).take(TITLES);
            let key = cx.adzuna.ok_or_else(|| {
                anyhow!(tr!(
                    "No credentials saved. Enter them under Search › Adzuna.",
                    "Keine Zugangsdaten hinterlegt. Auf der Suchseite unter „Adzuna“ eintragen."
                ))
            })?;
            let place = locations.first().copied().unwrap_or_default();
            let bases = titles
                .map(|title| adzuna::url(board, key, title, place))
                .collect::<Result<Vec<_>>>()?;
            searches(policy, board, &bases, PAUSE, cx.cancel, |url| {
                check(cx.cancel)?;
                adzuna::spend(cx.feeds, chrono::Utc::now().timestamp())
                    .map_err(|err| SourceStop(err.to_string()))?;
                get(url)
            })?
        } else {
            web_searches(policy, cx, PAUSE, get)?
        };
        batch.notes.push(
            tr!(
                "Job leads: text is an excerpt",
                "Suchhinweise: Text ist nur ein Ausschnitt"
            )
            .into(),
        );
        if terms(cx.query).nth(TITLES).is_some() {
            batch.notes.push(tr_format!(
                "searched only the first {TITLES} titles",
                "nur die ersten {TITLES} Titel gesucht"
            ));
        }
        if source == "Adzuna" && locations.len() > 1 {
            batch.notes.push(
                tr!(
                    "searched only the first location",
                    "nur der erste Ort gesucht"
                )
                .into(),
            );
        }
        return Ok(batch);
    }
    let base = endpoint(source, board)?;
    if policy.access == Access::Feed {
        let dir = cx.feeds.ok_or_else(|| {
            anyhow!(tr!(
                "Missing feed cache.",
                "Zwischenspeicher für Feeds fehlt."
            ))
        })?;
        cached_feed(policy, &base, dir, PAUSE, cx.cancel, get)
    } else {
        collect(policy, board, &base, PAUSE, cx.cancel, get)
    }
}
