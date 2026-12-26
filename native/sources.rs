//! Read-only public job sources. Employer boards and feeds never receive search
//! terms, only SearXNG does; ranking happens locally. Several pages are read
//! where the provider documents paging, up to the cap in `policy`. Feeds are
//! cached on disk (one hour, Remotive six hours). Personio needs public XML on
//! the German host; Teamtailor and We Work Remotely need public RSS.
//! SearXNG results are web leads; their hosts may differ from the employers.
//! No detail-page requests, redirects or authenticated APIs.

use crate::Job;
use anyhow::{Result, anyhow, bail, ensure};
use reqwest::{blocking::Client, redirect::Policy as Redirect};
use std::collections::{BTreeMap, HashSet};
use std::io::Read;
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};
use url::Url;

mod cache;
mod listings;
mod policy;
mod portals;
mod xml;
pub use policy::{Access, POLICIES};
use policy::{Policy, policy};
pub use portals::portals;

#[cfg(test)]
mod tests;

pub const BOARDS: &[&str] = &[
    "Greenhouse",
    "Lever",
    "Ashby",
    "SmartRecruiters",
    "Personio",
    "Recruitee",
    "Workable",
    "Teamtailor",
];

pub const FEEDS: &[&str] = &[
    "Arbeitnow",
    "Jobicy",
    "Remote OK",
    "Remotive",
    "We Work Remotely",
    "Himalayas",
];

fn endpoint(source: &str, board: &str) -> Result<Url> {
    if BOARDS.contains(&source) {
        ensure!(
            (1..=50).contains(&board.len())
                && board.as_bytes()[0].is_ascii_alphanumeric()
                && board
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_')),
            "Ungültige Arbeitgeber-ID."
        );
        if matches!(source, "Personio" | "Recruitee" | "Teamtailor") {
            ensure!(
                !board.contains('_') && !board.ends_with('-'),
                "Ungültige Subdomain."
            );
        }
    }
    let address = match source {
        "Greenhouse" => {
            format!("https://boards-api.greenhouse.io/v1/boards/{board}/jobs?content=true")
        }
        "Lever" => format!("https://api.lever.co/v0/postings/{board}?mode=json"),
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
        "Arbeitnow" => "https://www.arbeitnow.com/api/job-board-api".into(),
        "Jobicy" => "https://jobicy.com/api/jobs?count=100".into(),
        "Remote OK" => "https://remoteok.com/api".into(),
        "Remotive" => "https://remotive.com/api/remote-jobs".into(),
        "We Work Remotely" => "https://weworkremotely.com/remote-jobs.rss".into(),
        "Himalayas" => "https://himalayas.app/jobs/api?limit=20".into(),
        _ => bail!("Unbekannte Stellenquelle."),
    };
    Ok(Url::parse(&address)?)
}

fn local(url: &Url) -> bool {
    matches!(url.host_str(), Some("127.0.0.1" | "localhost" | "[::1]"))
}

fn search_url(base: &str, query: &str, location: &str) -> Result<Url> {
    let mut url = Url::parse(base.trim()).map_err(|_| anyhow!("Ungültige SearXNG-Adresse."))?;
    ensure!(
        matches!(url.scheme(), "https" | "http")
            && local(&url)
            && url.username().is_empty()
            && url.password().is_none()
            && url.query().is_none()
            && url.fragment().is_none(),
        "SearXNG: Lokale HTTP(S)-Adresse ohne Zugangsdaten oder Parameter angeben."
    );
    let mut path = url.path().trim_end_matches('/').to_owned();
    if !path.ends_with("/search") {
        path.push_str("/search");
    }
    url.set_path(&path);
    let terms = [query.trim(), location.trim(), "jobs"]
        .into_iter()
        .filter(|s| !s.is_empty())
        .collect::<Vec<_>>()
        .join(" ");
    url.query_pairs_mut()
        .append_pair("q", &terms)
        .append_pair("format", "json");
    Ok(url)
}

const MAX_BYTES: u64 = 20_000_000;
const PAUSE: Duration = Duration::from_millis(500);

/// The provider gave no usable answer, so its feed interval does not start.
#[derive(Debug)]
struct Offline(&'static str);
impl std::fmt::Display for Offline {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.0)
    }
}
impl std::error::Error for Offline {}

fn check(cancel: &AtomicBool) -> Result<()> {
    if cancel.load(Ordering::Relaxed) {
        bail!(Offline("Abgebrochen."));
    }
    Ok(())
}

fn download(policy: &Policy, url: &Url, cancel: &AtomicBool) -> Result<String> {
    check(cancel)?;
    let mut client = Client::builder();
    if policy.access == Access::Search && local(url) {
        client = client.no_proxy();
    } else {
        ensure!(policy.permits(url), "Abruf für diese Quelle nicht erlaubt.");
    }
    // Never propagate reqwest errors: they can include the full URL and query.
    let mut response = client
        .user_agent(concat!("Job-FAInder/", env!("CARGO_PKG_VERSION")))
        .connect_timeout(Duration::from_secs(5))
        .timeout(Duration::from_secs(20))
        .redirect(Redirect::none())
        .build()
        .and_then(|client| client.get(url.clone()).send())
        .map_err(|err| {
            Offline(if err.is_timeout() {
                "Zeitüberschreitung beim Abruf."
            } else {
                "Verbindung zur Stellenquelle fehlgeschlagen."
            })
        })?;
    match response.status().as_u16() {
        200..=299 => (),
        403 if policy.access == Access::Search => {
            bail!("JSON gesperrt. search.formats in SearXNG prüfen.")
        }
        404 => bail!("Stellenquelle nicht gefunden (HTTP 404)."),
        429 => bail!("Zu viele Anfragen (HTTP 429). Später erneut versuchen."),
        code @ 300..=399 => bail!("Weiterleitung blockiert (HTTP {code})."),
        code => bail!("Stellenquelle meldet HTTP {code}."),
    }
    // The client timeout restarts with every read, so bound the whole body here.
    let deadline = Instant::now() + Duration::from_secs(60);
    let mut body = Vec::new();
    let mut chunk = vec![0; 65_536];
    loop {
        check(cancel)?;
        if Instant::now() > deadline {
            bail!(Offline("Zeitüberschreitung beim Abruf."));
        }
        let count = response
            .read(&mut chunk)
            .map_err(|_| Offline("Antwort konnte nicht gelesen werden."))?;
        if count == 0 {
            break;
        }
        body.extend_from_slice(&chunk[..count]);
        ensure!(body.len() as u64 <= MAX_BYTES, "Antwort größer als 20 MB.");
    }
    String::from_utf8(body).map_err(|_| anyhow!("Antwort ist kein UTF-8."))
}

/// Everything one source delivered. `loaded` counts all received entries;
/// `jobs`, `inactive`, `repeated` and `rejected` add up to it.
#[derive(Default, Debug)]
pub struct Batch {
    pub jobs: Vec<Job>,
    /// Set if pages are missing; the jobs read before are kept.
    pub error: Option<String>,
    loaded: usize,
    inactive: usize,
    repeated: usize,
    rejected: usize,
    pages: usize,
    notes: Vec<String>,
    engines: BTreeMap<String, String>,
    seen: HashSet<String>,
    /// The missing pages are not the provider's fault: never cache them.
    offline: bool,
}

impl From<Vec<Job>> for Batch {
    fn from(jobs: Vec<Job>) -> Self {
        Self {
            loaded: jobs.len(),
            pages: 1,
            jobs,
            ..Default::default()
        }
    }
}

impl Batch {
    /// Run log line. `accepted` and `filtered` come from the profile rules.
    pub fn report(&self, accepted: usize, filtered: usize, time: Duration) -> String {
        let mut parts = vec![
            format!("{} geladen", self.loaded),
            format!("{accepted} übernommen"),
            format!("{filtered} gefiltert"),
            format!("{} verworfen", self.rejected),
        ];
        for (count, label) in [
            (self.inactive, "abgelaufen oder geschlossen"),
            (self.repeated, "doppelt"),
        ] {
            if count > 0 {
                parts.push(format!("{count} {label}"));
            }
        }
        if self.pages > 1 {
            parts.push(format!("{} Seiten", self.pages));
        }
        parts.push(format!("{:.1} s", time.as_secs_f32()).replace('.', ","));
        parts.extend(self.notes.iter().cloned());
        if let Some(err) = &self.error {
            parts.push(format!("unvollständig: {err}"));
        }
        parts.join(" · ")
    }

    /// Whether every job of the source was read, so that a missing one is gone there.
    pub fn complete(&self) -> bool {
        self.error.is_none()
            && self.rejected == 0
            && !self.notes.iter().any(|n| n.starts_with("gekürzt"))
    }

    fn shorten(&mut self, total: Option<i64>) {
        self.notes.push(match total {
            Some(total) if total > self.loaded as i64 => {
                format!("gekürzt ({} von {total})", self.loaded)
            }
            _ => format!("gekürzt nach Seite {}", self.pages),
        });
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
    loop {
        let page = get(&url).and_then(|body| {
            bytes += body.len() as u64;
            listings::read(policy.name, board, &body, &mut batch)
        });
        let page = match page {
            Ok(page) => page,
            Err(err) if batch.pages == 0 => return Err(err),
            Err(err) => {
                batch.offline = err.is::<Offline>();
                batch.error = Some(format!("Seite {}: {err}", batch.pages + 1));
                break;
            }
        };
        batch.pages += 1;
        let stalled = page.repeated && policy.access != Access::Search;
        let Some(next) = page.next.filter(|_| !page.repeated) else {
            if stalled || page.total.is_some_and(|total| total > batch.loaded as i64) {
                batch.shorten(page.total);
            } else if matches!(policy.name, "Remote OK" | "We Work Remotely") {
                batch.notes.push("Feed enthält nur neueste Stellen".into());
            }
            break;
        };
        if batch.pages >= policy.pages || bytes > MAX_BYTES {
            batch.shorten(page.total);
            break;
        }
        let resume = Instant::now() + pause;
        while Instant::now() < resume && !cancel.load(Ordering::Relaxed) {
            std::thread::sleep(Duration::from_millis(25));
        }
        url = base.clone();
        url.query_pairs_mut().append_pair(policy.param, &next);
    }
    if !batch.engines.is_empty() {
        let engines: Vec<_> = batch
            .engines
            .iter()
            .map(|(name, reason)| format!("{name} ({reason})"))
            .collect();
        batch.notes.push(format!(
            "ausgefallene Suchmaschinen: {}",
            engines.join(", ")
        ));
        if batch.loaded == 0 && batch.error.is_none() {
            batch.error = Some("keine Antwort der Suchmaschinen".into());
        }
    }
    Ok(batch)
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
    let now = chrono::Utc::now().timestamp();
    if let Some(entry) = cache::load(dir, policy.name, policy.ttl(), now) {
        let next = clock(entry.expires(policy.ttl()));
        let mut pages = entry.pages.into_iter();
        let replay = collect(
            policy,
            "latest",
            base,
            Duration::ZERO,
            &AtomicBool::new(false),
            |_| pages.next().ok_or_else(|| anyhow!("Seite fehlt.")),
        );
        match (replay, entry.error) {
            (Ok(mut batch), error) if error.is_some() || batch.error.is_none() => {
                batch.error = error;
                batch.notes.push(format!(
                    "Zwischenspeicher vom {}, nächster Abruf ab {next}",
                    clock(entry.fetched)
                ));
                return Ok(batch);
            }
            (Err(_), Some(error)) => bail!("{error} Nächster Abruf ab {next}."),
            // Unusable content without a recorded provider error: fetch again.
            _ => (),
        }
    }
    let mut pages = Vec::new();
    let mut result = collect(policy, "latest", base, pause, cancel, |url| {
        let body = get(url)?;
        pages.push(body.clone());
        Ok(body)
    });
    let error = match &result {
        Ok(batch) if batch.offline => return result,
        Err(err) if err.is::<Offline>() => return result,
        Ok(batch) => batch.error.clone(),
        Err(err) => Some(err.to_string()),
    };
    let entry = cache::Entry {
        fetched: now,
        pages,
        error,
    };
    if cache::save(dir, policy.name, &entry).is_err()
        && let Ok(batch) = &mut result
    {
        batch
            .notes
            .push("Zwischenspeicher nicht beschreibbar".into());
    }
    result
}

pub struct Context<'a> {
    pub query: &'a str,
    pub location: &'a str,
    /// Loopback base URL or `/search` endpoint with JSON enabled.
    pub searx_url: &'a str,
    /// Directory for the feed cache; `None` disables it.
    pub feeds: Option<&'a Path>,
    pub cancel: &'a AtomicBool,
}

/// Blocking GETs. `board` is an employer slug; feeds always use "latest".
pub fn fetch(source: &str, board: &str, cx: &Context) -> Result<Batch> {
    let Some(policy) = policy(source) else {
        bail!("Unbekannte Stellenquelle.")
    };
    ensure!(
        policy.access != Access::External,
        "{source} wird nur extern im Browser geöffnet."
    );
    let get = |url: &Url| download(policy, url, cx.cancel);
    let board = board.trim();
    let (board, base) = if policy.access == Access::Search {
        ("", search_url(cx.searx_url, cx.query, cx.location)?)
    } else {
        (board, endpoint(source, board)?)
    };
    match cx.feeds {
        Some(dir) if policy.access == Access::Feed => {
            cached_feed(policy, &base, dir, PAUSE, cx.cancel, get)
        }
        _ => {
            let board = if policy.access == Access::Feed {
                "latest"
            } else {
                board
            };
            collect(policy, board, &base, PAUSE, cx.cancel, get)
        }
    }
}
