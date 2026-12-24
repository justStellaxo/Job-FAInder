//! Read-only public job sources. Employer boards and feeds return the provider's
//! first page; only SearXNG receives search terms. Ranking happens locally.
//! SmartRecruiters supplies up to 100 summaries. Personio needs public XML on
//! the German host; Teamtailor and We Work Remotely need public RSS. Feeds are
//! cached in memory for an hour (Remotive: six hours, listings delayed by 24h).
//! SearXNG results are web leads; their hosts may differ from the employers.
//! No detail-page requests, redirects, authenticated APIs or pagination.

use crate::Job;
use anyhow::{Result, anyhow, bail, ensure};
use reqwest::{blocking::Client, redirect::Policy};
use std::io::Read;
use std::sync::Mutex;
use std::time::{Duration, Instant};
use url::Url;

mod listings;
mod portals;
mod xml;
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
        "Teamtailor" => format!("https://{board}.teamtailor.com/jobs.rss"),
        "Arbeitnow" => "https://www.arbeitnow.com/api/job-board-api".into(),
        "Jobicy" => "https://jobicy.com/api/jobs?count=100".into(),
        "Remote OK" => "https://remoteok.com/api".into(),
        "Remotive" => "https://remotive.com/api/remote-jobs?limit=50".into(),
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

fn download(url: Url) -> Result<String> {
    // Never propagate reqwest errors: they can include the full URL and query.
    let mut client = Client::builder();
    if local(&url) {
        client = client.no_proxy();
    }
    let response = client
        .user_agent("Job-FAInder/0.1")
        .connect_timeout(Duration::from_secs(5))
        .timeout(Duration::from_secs(20))
        .redirect(Policy::none())
        .build()
        .and_then(|client| client.get(url).send())
        .map_err(|err| {
            if err.is_timeout() {
                anyhow!("Zeitüberschreitung beim Abruf.")
            } else {
                anyhow!("Verbindung zur Stellenquelle fehlgeschlagen.")
            }
        })?;
    let status = response.status();
    ensure!(
        status.is_success(),
        "Stellenquelle meldet HTTP {}.",
        status.as_u16()
    );
    let mut body = Vec::new();
    response
        .take(MAX_BYTES + 1)
        .read_to_end(&mut body)
        .map_err(|_| anyhow!("Antwort konnte nicht gelesen werden."))?;
    ensure!(body.len() as u64 <= MAX_BYTES, "Antwort größer als 20 MB.");
    String::from_utf8(body).map_err(|_| anyhow!("Antwort ist kein UTF-8."))
}

// One lock per fixed feed. Cache only successfully parsed public responses.
// Re-parse on cache hits to re-evaluate expiry dates.
type FeedCache = Mutex<Option<(Instant, String)>>;
static CACHE: [FeedCache; FEEDS.len()] = [const { Mutex::new(None) }; FEEDS.len()];

fn cached_feed(
    source: &str,
    cache: &FeedCache,
    get: impl FnOnce() -> Result<String>,
) -> Result<Vec<Job>> {
    let mut slot = cache
        .lock()
        .map_err(|_| anyhow!("Feed-Cache nicht verfügbar."))?;
    if let Some((expires, body)) = slot.as_ref()
        && *expires > Instant::now()
    {
        return listings::parse(source, "latest", body);
    }
    let body = get()?;
    let jobs = listings::parse(source, "latest", &body)?;
    let ttl = if source == "Remotive" { 21_600 } else { 3_600 };
    *slot = Some((Instant::now() + Duration::from_secs(ttl), body));
    Ok(jobs)
}

/// Blocking GET. `board` is an employer slug; feeds always use "latest".
/// SearXNG accepts a loopback base URL or `/search` endpoint with JSON enabled.
pub fn fetch(
    source: &str,
    board: &str,
    query: &str,
    location: &str,
    searx_url: &str,
) -> Result<Vec<Job>> {
    if source == "SearXNG" {
        let body = download(search_url(searx_url, query, location)?)?;
        return listings::parse(source, "", &body);
    }
    let board = board.trim();
    let url = endpoint(source, board)?;
    if let Some(index) = FEEDS.iter().position(|&name| name == source) {
        return cached_feed(source, &CACHE[index], || download(url));
    }
    listings::parse(source, board, &download(url)?)
}
