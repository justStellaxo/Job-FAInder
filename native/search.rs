use crate::{model::*, sources};
use anyhow::{Context, Result, bail, ensure};
use std::{
    collections::BTreeMap,
    io::Read,
    net::TcpListener,
    path::{Path, PathBuf},
    process::{Child, Command, Stdio},
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
        mpsc::Sender,
    },
    time::{Duration, Instant},
};

struct Sidecar(Child);
impl Drop for Sidecar {
    fn drop(&mut self) {
        drop(self.0.stdin.take());
        for _ in 0..30 {
            if matches!(self.0.try_wait(), Ok(Some(_))) {
                return;
            }
            std::thread::sleep(Duration::from_millis(50));
        }
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

fn start(cancel: &AtomicBool) -> Result<(Sidecar, String)> {
    let exe = std::env::current_exe()?
        .with_file_name("searxng")
        .join(format!("jobfinder-searxng{}", std::env::consts::EXE_SUFFIX));
    #[cfg(debug_assertions)]
    let exe = if exe.is_file() {
        exe
    } else {
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("dist/searxng")
            .join(format!("jobfinder-searxng{}", std::env::consts::EXE_SUFFIX))
    };
    ensure!(
        exe.is_file(),
        tr!(
            "SearXNG missing. Install the bundle or enter a local URL.",
            "SearXNG fehlt neben der App. Bundle installieren oder lokale URL angeben."
        )
    );
    // The port is free only until the listener closes. If another process takes
    // it first, the sidecar exits and a new port is tried.
    for _ in 0..3 {
        if let Some(ready) = launch(&exe, cancel)? {
            return Ok(ready);
        }
    }
    bail!(tr!(
        "SearXNG exited during startup.",
        "SearXNG wurde beim Start beendet."
    ))
}

/// `None` if the process ended before it was ready.
fn launch(exe: &Path, cancel: &AtomicBool) -> Result<Option<(Sidecar, String)>> {
    sources::check(cancel)?;
    let port = TcpListener::bind(("127.0.0.1", 0))?.local_addr()?.port();
    let mut cmd = Command::new(exe);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x08000000);
    }
    let mut child = Sidecar(
        cmd.arg(port.to_string())
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .context(tr!(
                "Could not start SearXNG.",
                "SearXNG konnte nicht gestartet werden."
            ))?,
    );
    let base = format!("http://127.0.0.1:{port}");
    let client = reqwest::blocking::Client::builder()
        .no_proxy()
        .timeout(Duration::from_secs(1))
        .redirect(reqwest::redirect::Policy::none())
        .build()?;
    let deadline = Instant::now() + Duration::from_secs(45);
    while Instant::now() < deadline {
        ensure!(!cancel.load(Ordering::Relaxed), "Abgebrochen");
        let ready = client
            .get(format!("{base}/healthz"))
            .send()
            .is_ok_and(|r| r.status().is_success());
        // Checked after the request: a foreign server may answer on the port.
        if child.0.try_wait()?.is_some() {
            return Ok(None);
        }
        if ready {
            return Ok(Some((child, base)));
        }
        std::thread::sleep(Duration::from_millis(150));
    }
    bail!(tr!(
        "SearXNG not ready after 45 seconds.",
        "SearXNG nach 45 Sekunden nicht bereit."
    ))
}

pub fn smoke() -> Result<()> {
    let (_child, base) = start(&AtomicBool::new(false))?;
    // Use the local statistics answerer, independent of web engine availability.
    let response = reqwest::blocking::Client::builder()
        .no_proxy()
        .redirect(reqwest::redirect::Policy::none())
        .timeout(Duration::from_secs(10))
        .build()?
        .get(format!("{base}/search?format=json&q=sum%2017%2025"))
        .send()?
        .error_for_status()?;
    let json: serde_json::Value = response.json()?;
    ensure!(
        json["results"].is_array()
            && json["answers"]
                .as_array()
                .is_some_and(
                    |answers| answers.iter().any(|a| a["engine"] == "answerer: sum"
                        && a["answer"]
                            .as_str()
                            .is_some_and(|s| s.trim().ends_with("= 42")))
                ),
        tr!(
            "SearXNG local test query failed.",
            "SearXNG: Lokale Testabfrage fehlgeschlagen."
        )
    );
    Ok(())
}

/// One flag per source, shared by the reader and the UI while it applies
/// that source. Never reset a flag between sources: a queued stop must stick.
#[derive(Default)]
pub struct Cancellation {
    all: AtomicBool,
    sources: Vec<(Source, AtomicBool)>,
}

impl Cancellation {
    pub fn new(sources: &[Source]) -> Self {
        Self {
            sources: sources
                .iter()
                .cloned()
                .map(|s| (s, AtomicBool::new(false)))
                .collect(),
            ..Default::default()
        }
    }

    fn flag(&self, source: &Source) -> Option<&AtomicBool> {
        self.sources
            .iter()
            .find(|(s, _)| s == source)
            .map(|(_, flag)| flag)
    }

    pub fn stop(&self, source: &Source) {
        if let Some(flag) = self.flag(source) {
            flag.store(true, Ordering::Relaxed);
        }
    }

    pub fn stop_all(&self) {
        self.all.store(true, Ordering::Relaxed);
        for (_, flag) in &self.sources {
            flag.store(true, Ordering::Relaxed);
        }
    }

    pub fn all(&self) -> bool {
        self.all.load(Ordering::Relaxed)
    }

    pub fn stopped(&self, source: &Source) -> bool {
        self.all()
            || self
                .flag(source)
                .is_some_and(|flag| flag.load(Ordering::Relaxed))
    }
}

pub struct Request {
    pub sources: Vec<Source>,
    pub query: String,
    pub region: String,
    pub local_url: String,
    pub feeds: Option<PathBuf>,
    /// Employer names by source label, for boards that only deliver their id.
    pub employers: BTreeMap<String, String>,
    pub adzuna: Option<sources::adzuna::Key>,
}

/// Runs on the UI thread with the result of a background task.
pub type Apply = Box<dyn FnOnce(&mut crate::ui::App) -> Result<()> + Send>;

pub enum Event {
    Progress(String),
    Batch(Source, Result<Box<sources::Batch>>, Duration),
    Finished(bool),
    Done(Apply),
    Message(Result<String>),
    Research(Result<Vec<Reference>>),
}

fn endpoint(local_url: &str, cancel: &AtomicBool) -> Result<(Option<Sidecar>, String)> {
    sources::check(cancel)?;
    let base = local_url.trim().trim_end_matches('/').to_owned();
    if base.is_empty() {
        let (child, base) = start(cancel)?;
        Ok((Some(child), base))
    } else {
        let url = web_url(&base).context(tr!(
            "Check the local SearXNG URL.",
            "Lokale SearXNG-URL prüfen."
        ))?;
        ensure!(
            matches!(url.host_str(), Some("127.0.0.1" | "localhost" | "[::1]"))
                && url.query().is_none()
                && url.fragment().is_none(),
            tr!(
                "Only local SearXNG instances are allowed.",
                "Nur lokale SearXNG-Instanzen erlaubt."
            )
        );
        Ok((None, base))
    }
}

pub fn research(local_url: &str, company: &str, cancel: &AtomicBool) -> Result<Vec<Reference>> {
    let (_child, base) = endpoint(local_url, cancel)?;
    let request = reqwest::blocking::Client::builder()
        .no_proxy()
        .timeout(Duration::from_secs(20))
        .redirect(reqwest::redirect::Policy::none())
        .build()?
        .get(format!("{}/search", base.trim_end_matches("/search")))
        .query(&[
            ("format", "json"),
            ("q", &format!("\"{company}\" Standorte Karriere Impressum")),
        ]);
    sources::check(cancel)?;
    let reply = request
        .send()
        .and_then(|r| r.error_for_status())
        .map_err(|_| {
            anyhow::anyhow!(tr!(
                "Company research failed. Check SearXNG.",
                "Firmenrecherche fehlgeschlagen. SearXNG prüfen."
            ))
        })?;
    let data: serde_json::Value = serde_json::from_reader(reply.take(2_000_000))?;
    let rows = data["results"].as_array().context(tr!(
        "No JSON search results.",
        "Keine Suchergebnisse im JSON-Format."
    ))?;
    let references: Vec<_> = rows
        .iter()
        .filter_map(|r| {
            let url = web_url(r["url"].as_str()?)?;
            Some(Reference {
                title: r["title"].as_str()?.chars().take(200).collect(),
                url: url.into(),
                snippet: r["content"]
                    .as_str()
                    .unwrap_or_default()
                    .chars()
                    .take(500)
                    .collect(),
            })
        })
        .take(6)
        .collect();
    if references.is_empty()
        && data["unresponsive_engines"]
            .as_array()
            .is_some_and(|engines| !engines.is_empty())
    {
        bail!(tr!(
            "Search engines failed during company research. Saved companies are unchanged. Try again later.",
            "Bei der Firmenrecherche sind Suchmaschinen ausgefallen. Gespeicherte Firmenquellen bleiben erhalten. Bitte später erneut versuchen."
        ));
    }
    Ok(references)
}

pub fn probe(local_url: &str, cancel: &AtomicBool) -> Result<String> {
    let (_child, base) = endpoint(local_url, cancel)?;
    let request = reqwest::blocking::Client::builder()
        .no_proxy()
        .redirect(reqwest::redirect::Policy::none())
        .timeout(Duration::from_secs(20))
        .build()?
        .get(format!("{}/search", base.trim_end_matches("/search")))
        .query(&[("q", "jobs"), ("format", "json")]);
    sources::check(cancel)?;
    let reply = request
        .send()
        .map_err(|_| anyhow::anyhow!(tr!("Cannot reach SearXNG.", "SearXNG nicht erreichbar.")))?;
    match reply.status().as_u16() {
        200 => (),
        403 => bail!(tr!(
            "JSON disabled. Check search.formats in SearXNG.",
            "JSON gesperrt. search.formats in SearXNG prüfen."
        )),
        429 => bail!(tr!(
            "Too many requests. Try again later.",
            "Zu viele Anfragen. Später erneut versuchen."
        )),
        code => bail!(
            "{}",
            tr_format!(
                "SearXNG returned HTTP {code}.",
                "SearXNG meldet HTTP {code}."
            )
        ),
    }
    let data: serde_json::Value = serde_json::from_reader(reply.take(2_000_000)).context(tr!(
        "Invalid SearXNG response.",
        "Ungültige SearXNG-Antwort."
    ))?;
    let n = data["results"]
        .as_array()
        .context(tr!("Missing results list.", "Trefferliste fehlt."))?
        .len();
    let failed = data["unresponsive_engines"].as_array().map_or(0, Vec::len);
    Ok(tr_format!(
        "SearXNG connected · {n} results · {failed} search engines failed",
        "SearXNG erreichbar · {n} Treffer · {failed} ausgefallene Suchmaschinen"
    ))
}

impl Request {
    fn fetch(&self, s: &Source, cancel: &AtomicBool) -> Result<sources::Batch> {
        if s.name == "Demo" {
            return Ok(demo().into());
        }
        let (_child, base) = if s.name == "SearXNG" {
            endpoint(&self.local_url, cancel)?
        } else {
            (None, String::new())
        };
        let context = sources::Context {
            query: &self.query,
            location: &self.region,
            searx_url: &base,
            feeds: self.feeds.as_deref(),
            adzuna: self.adzuna.as_ref(),
            cancel,
        };
        let mut batch = sources::fetch(&s.name, &s.board, &context)?;
        self.name_employer(s, &mut batch.jobs);
        Ok(batch)
    }

    fn name_employer(&self, s: &Source, jobs: &mut [Job]) {
        let name = self
            .employers
            .get(&s.label())
            .map(|name| name.trim())
            .filter(|name| !name.is_empty())
            .or_else(|| sources::employer_name(s));
        if let Some(name) = name {
            for job in jobs.iter_mut().filter(|job| job.company == s.board) {
                job.company = name.into();
            }
        }
    }

    pub fn execute(self, tx: Sender<Event>, cancel: Arc<Cancellation>) {
        self.execute_with(tx, &cancel, Self::fetch);
    }

    fn execute_with(
        &self,
        tx: Sender<Event>,
        cancel: &Cancellation,
        mut fetch: impl FnMut(&Self, &Source, &AtomicBool) -> Result<sources::Batch>,
    ) {
        // All selected countries share a key and the same request quota.
        let mut adzuna_stop: Option<String> = None;
        for s in &self.sources {
            let begin = Instant::now();
            // Report skipped sources too, so that they can be repeated.
            let result = if cancel.stopped(s) {
                Err(anyhow::anyhow!(tr!(
                    "canceled, not queried",
                    "abgebrochen, nicht abgefragt"
                )))
            } else if s.name == "Adzuna"
                && let Some(reason) = &adzuna_stop
            {
                Err(anyhow::anyhow!(
                    "{}",
                    tr_format!("Not queried. {reason}", "Nicht abgefragt. {reason}")
                ))
            } else {
                if tx.send(Event::Progress(s.label())).is_err() {
                    return;
                }
                let result = fetch(self, s, cancel.flag(s).unwrap_or(&cancel.all)).map(Box::new);
                if s.name == "Adzuna" {
                    adzuna_stop = match &result {
                        Err(err) if err.is::<sources::SourceStop>() => Some(err.to_string()),
                        Ok(batch) if batch.stopped => batch.error.clone(),
                        _ => None,
                    };
                }
                result
            };
            let event = Event::Batch(s.clone(), result, begin.elapsed());
            if tx.send(event).is_err() {
                return;
            }
        }
        let _ = tx.send(Event::Finished(cancel.all()));
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use std::io::{BufRead, BufReader, Write};

    pub(crate) fn fixture(status: u16, reply: &'static str) -> String {
        let server = TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = server.local_addr().unwrap();
        std::thread::spawn(move || {
            let (mut stream, _) = server.accept().unwrap();
            let mut buf = [0; 4096];
            let count = stream.read(&mut buf).unwrap();
            let request = String::from_utf8_lossy(&buf[..count]);
            assert!(request.starts_with("GET /search?") && request.contains("format=json"));
            let _ = write!(
                stream,
                "HTTP/1.1 {status} Response\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{reply}",
                reply.len()
            );
        });
        format!("http://{addr}")
    }

    #[test]
    fn cancelled_research_and_probe_do_not_contact_searxng() -> Result<()> {
        let listener = TcpListener::bind("127.0.0.1:0")?;
        listener.set_nonblocking(true)?;
        let url = format!("http://{}", listener.local_addr()?);
        let cancel = AtomicBool::new(true);
        assert!(
            probe(&url, &cancel)
                .unwrap_err()
                .to_string()
                .contains("Abgebrochen")
        );
        assert!(
            research(&url, "Firma", &cancel)
                .unwrap_err()
                .to_string()
                .contains("Abgebrochen")
        );
        assert_eq!(
            listener.accept().unwrap_err().kind(),
            std::io::ErrorKind::WouldBlock
        );
        Ok(())
    }

    #[test]
    fn searxng_probe_distinguishes_unavailable_from_empty() {
        let cancel = AtomicBool::new(false);
        // Port zero cannot host a TCP service. No race with another test
        // binding a recently closed port.
        assert_eq!(
            probe("http://127.0.0.1:0", &cancel)
                .unwrap_err()
                .to_string(),
            "SearXNG nicht erreichbar."
        );
        assert!(
            probe(&fixture(403, ""), &cancel)
                .unwrap_err()
                .to_string()
                .contains("JSON")
        );
        assert!(
            probe(&fixture(429, ""), &cancel)
                .unwrap_err()
                .to_string()
                .contains("viele")
        );
        let msg = probe(
            &fixture(
                200,
                r#"{"results":[],"unresponsive_engines":[["demo","timeout"]]}"#,
            ),
            &cancel,
        )
        .unwrap();
        assert!(msg.contains("0 Treffer") && msg.contains("1 ausgefallene"));
    }

    #[test]
    fn executing_a_search_only_requests_results_not_company_research() -> Result<()> {
        let server = TcpListener::bind("127.0.0.1:0")?;
        let addr = server.local_addr()?;
        // Keep listening until execute returns, including after the last page.
        // An unexpected request must be counted even if its answer is ignored.
        let recorder = std::thread::spawn(move || -> Result<Vec<String>> {
            let mut requests = Vec::new();
            loop {
                let (mut stream, _) = server.accept()?;
                stream.set_read_timeout(Some(Duration::from_secs(5)))?;
                let mut lines = BufReader::new(&stream).lines();
                let Some(line) = lines.next().transpose()? else {
                    return Ok(requests);
                };
                requests.push(line);
                for header in lines {
                    if header?.is_empty() {
                        break;
                    }
                }
                let body = if requests.len() == 1 {
                    r#"{"results":[{"title":"Rust Developer","url":"https://example.invalid/job","company":"Beispiel GmbH","content":"Rust in Berlin"}]}"#
                } else {
                    r#"{"results":[]}"#
                };
                write!(
                    stream,
                    "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                    body.len()
                )?;
            }
        });
        let request = Request {
            sources: vec![Source::new("SearXNG", "")],
            query: "Rust".into(),
            region: "Berlin".into(),
            local_url: format!("http://{addr}"),
            feeds: None,
            employers: BTreeMap::new(),
            adzuna: None,
        };
        let (tx, rx) = std::sync::mpsc::channel();
        request.execute(tx, Arc::default());
        // A connection without an HTTP request ends the recording.
        drop(std::net::TcpStream::connect(addr)?);
        let requests = recorder.join().unwrap()?;
        assert_eq!(requests.len(), 2, "{requests:?}");
        for (index, line) in requests.iter().enumerate() {
            let path = line
                .strip_prefix("GET ")
                .unwrap()
                .split_whitespace()
                .next()
                .unwrap();
            let url = url::Url::parse(&format!("http://{addr}{path}"))?;
            assert_eq!(url.path(), "/search");
            let terms: Vec<_> = url
                .query_pairs()
                .filter(|(k, _)| k == "q")
                .map(|(_, v)| v.into_owned())
                .collect();
            assert_eq!(
                terms,
                [
                    r#"Stellenausschreibung Rust Berlin ("jetzt bewerben" OR "m/w/d") -site:indeed.com -site:indeed.de"#
                ]
            );
            let page = url
                .query_pairs()
                .find(|(k, _)| k == "pageno")
                .map(|(_, v)| v);
            assert_eq!(page.as_deref(), (index == 1).then_some("2"));
        }
        let events: Vec<_> = rx.iter().collect();
        assert!(
            matches!(events.as_slice(), [Event::Progress(_), Event::Batch(_, Ok(batch), _), Event::Finished(false)]
            if batch.error.is_none() && batch.jobs.len() == 1 && batch.jobs[0].company == "Beispiel GmbH")
        );
        Ok(())
    }

    #[test]
    fn adzuna_stop_applies_to_the_same_account_across_countries() {
        let [first, skipped, other] = [
            Source::new("Adzuna", "de"),
            Source::new("Adzuna", "at"),
            Source::new("Demo", ""),
        ];
        let request = Request {
            sources: vec![first.clone(), skipped.clone(), other.clone()],
            query: "Test".into(),
            region: String::new(),
            local_url: String::new(),
            feeds: None,
            employers: BTreeMap::new(),
            adzuna: None,
        };
        for partial in [true, false] {
            let (tx, rx) = std::sync::mpsc::channel();
            let mut asked = Vec::new();
            request.execute_with(tx, &Cancellation::new(&request.sources), |_, source, _| {
                asked.push(source.clone());
                if source == &first {
                    if !partial {
                        return Err(anyhow::anyhow!(sources::SourceStop("HTTP 429".into())));
                    }
                    let mut batch = sources::Batch::from(demo());
                    batch.stopped = true;
                    batch.error = Some("Titel 2: HTTP 429".into());
                    return Ok(batch);
                }
                Ok(demo().into())
            });
            assert_eq!(asked, [first.clone(), other.clone()]);
            let events: Vec<_> = rx.iter().collect();
            assert!(events.iter().any(|e| matches!(e, Event::Batch(s, Err(err), _) if *s == skipped && err.to_string().contains("HTTP 429"))));
            assert!(matches!(events.last(), Some(Event::Finished(false))));
        }
    }

    #[test]
    fn cancelled_run_reports_skipped_sources() {
        let sources = vec![Source::new("Demo", ""), Source::new("Lever", "acme")];
        let request = Request {
            sources: sources.clone(),
            query: String::new(),
            region: String::new(),
            local_url: String::new(),
            feeds: None,
            employers: BTreeMap::new(),
            adzuna: None,
        };
        let (tx, rx) = std::sync::mpsc::channel();
        let cancel = Arc::new(Cancellation::new(&sources));
        cancel.stop_all();
        request.execute(tx, cancel);
        let events: Vec<_> = rx.iter().collect();
        assert_eq!(events.len(), 3);
        for (event, source) in events.iter().zip(&sources) {
            assert!(matches!(event, Event::Batch(s, Err(_), _) if s == source));
        }
        assert!(matches!(events[2], Event::Finished(true)));
    }

    #[test]
    fn stopping_active_and_waiting_sources_leaves_the_next_source_running() {
        let active = Source::new("SmartRecruiters", "acme");
        let waiting = Source::new("SmartRecruiters", "other");
        let next = Source::new("Demo", "");
        let request = Request {
            sources: vec![active.clone(), waiting.clone(), next.clone()],
            query: "Rust".into(),
            region: String::new(),
            local_url: String::new(),
            feeds: None,
            employers: BTreeMap::new(),
            adzuna: None,
        };
        let cancel = Cancellation::new(&request.sources);
        let (tx, rx) = std::sync::mpsc::channel();
        let mut calls = Vec::new();
        request.execute_with(tx, &cancel, |_, source, flag| {
            assert!(!flag.load(Ordering::Relaxed));
            calls.push(source.clone());
            if source == &active {
                sources::sample_pages("SmartRecruiters", flag, |_| {
                    ensure!(!flag.load(Ordering::Relaxed), "Abgebrochen.");
                    cancel.stop(&active);
                    cancel.stop(&waiting);
                    assert!(flag.load(Ordering::Relaxed));
                    Ok(r#"{"totalFound":2,"content":[{"id":1,"name":"Rust"}]}"#.into())
                })
            } else {
                assert_eq!(source, &next);
                Ok(demo().into())
            }
        });
        assert_eq!(calls, [active, next]);
        let events: Vec<_> = rx.iter().collect();
        assert_eq!(events.len(), 6);
        assert!(
            matches!(&events[1], Event::Batch(_, Ok(b), _) if b.jobs.len() == 1
            && b.error.as_deref() == Some("Seite 2: Abgebrochen."))
        );
        assert!(matches!(&events[2], Event::Batch(s, Err(_), _) if s == &waiting));
        assert!(matches!(&events[4], Event::Batch(_, Ok(b), _) if b.jobs.len() == 3));
        assert!(matches!(events[5], Event::Finished(false)));
    }

    #[test]
    fn sidecar_exit_during_start_allows_another_port() -> Result<()> {
        // The test binary treats the port as a filter without matches and exits.
        let exe = std::env::current_exe()?;
        assert!(launch(&exe, &AtomicBool::new(false))?.is_none());
        assert!(launch(&exe, &AtomicBool::new(true)).is_err());
        Ok(())
    }

    #[test]
    #[ignore = "starts the bundled SearXNG and queries public search engines"]
    fn live_searxng_pages() -> Result<()> {
        let source = Source::new("SearXNG", "");
        let request = Request {
            sources: vec![source.clone()],
            query: "Rust".into(),
            region: "Berlin".into(),
            local_url: String::new(),
            feeds: None,
            employers: BTreeMap::new(),
            adzuna: None,
        };
        let batch = request.fetch(&source, &AtomicBool::new(false))?;
        let report = batch.report(batch.jobs.len(), 0, Duration::ZERO);
        println!("{report}");
        assert!(
            !batch.jobs.is_empty(),
            "Keine Suchmaschine hat geantwortet: {report}"
        );
        Ok(())
    }

    #[test]
    fn employer_name_replaces_only_the_board_id() {
        let source = Source::new("Lever", "acme");
        let mut request = Request {
            sources: vec![],
            query: String::new(),
            region: String::new(),
            local_url: String::new(),
            feeds: None,
            employers: [(source.label(), " Acme GmbH ".into())].into(),
            adzuna: None,
        };
        let mut jobs = demo();
        jobs[0].company = "acme".into();
        let other = jobs[1].company.clone();
        request.name_employer(&source, &mut jobs);
        assert_eq!(
            (jobs[0].company.as_str(), &jobs[1].company),
            ("Acme GmbH", &other)
        );
        let known = Source::new("Pinpoint", "careersforyou");
        jobs[0].company = known.board.clone();
        request.name_employer(&known, &mut jobs);
        assert_eq!(jobs[0].company, "Lingoda");
        request
            .employers
            .insert(known.label(), "Eigene Angabe".into());
        jobs[0].company = known.board.clone();
        request.name_employer(&known, &mut jobs);
        assert_eq!(jobs[0].company, "Eigene Angabe");
        assert_eq!(jobs[1].company, other);
    }

    #[test]
    fn local_search_and_research_use_json_and_reject_unsafe_links() -> Result<()> {
        let reply = r#"{"results":[{"url":"https://example.org","title":"Example","content":"Rust"},{"url":"file:///private","title":"bad"}]}"#;
        let source = Source::new("SearXNG", "");
        let request = Request {
            sources: vec![source.clone()],
            query: "Rust".into(),
            region: "Berlin".into(),
            local_url: fixture(200, reply),
            feeds: None,
            employers: BTreeMap::new(),
            adzuna: None,
        };
        let batch = request.fetch(&source, &AtomicBool::new(false))?;
        // The fixture answers once, so the second page fails.
        assert!(batch.error.as_ref().unwrap().starts_with("Seite 2"));
        let jobs = batch.jobs;
        assert_eq!(jobs.len(), 1);
        assert_eq!(jobs[0].title, "Example");
        assert_eq!(
            research(&fixture(200, reply), "Example", &AtomicBool::new(false))?.len(),
            1
        );
        Ok(())
    }
}
