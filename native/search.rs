use crate::{model::*, sources};
use anyhow::{Context, Result, bail, ensure};
use std::{
    io::Read,
    net::TcpListener,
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
        std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("dist/searxng")
            .join(format!("jobfinder-searxng{}", std::env::consts::EXE_SUFFIX))
    };
    ensure!(
        exe.is_file(),
        "SearXNG fehlt neben der App. Bundle installieren oder lokale URL angeben."
    );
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
            .context("SearXNG konnte nicht gestartet werden.")?,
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
        ensure!(
            child.0.try_wait()?.is_none(),
            "SearXNG wurde beim Start beendet."
        );
        if client
            .get(format!("{base}/healthz"))
            .send()
            .is_ok_and(|r| r.status().is_success())
        {
            return Ok((child, base));
        }
        std::thread::sleep(Duration::from_millis(150));
    }
    bail!("SearXNG nach 45 Sekunden nicht bereit.")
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
        "SearXNG: Lokale Testabfrage fehlgeschlagen."
    );
    Ok(())
}

pub struct Request {
    pub sources: Vec<Source>,
    pub query: String,
    pub region: String,
    pub local_url: String,
}

pub enum Event {
    Progress(String),
    Batch(Source, Result<Vec<Job>>),
    Finished(bool),
    Message(Result<String>),
    Resume(Result<String>),
    Research(Result<Vec<Reference>>),
}

fn endpoint(local_url: &str, cancel: &AtomicBool) -> Result<(Option<Sidecar>, String)> {
    let base = local_url.trim().trim_end_matches('/').to_owned();
    if base.is_empty() {
        let (child, base) = start(cancel)?;
        Ok((Some(child), base))
    } else {
        let url = web_url(&base).context("Lokale SearXNG-URL prüfen.")?;
        ensure!(
            matches!(url.host_str(), Some("127.0.0.1" | "localhost" | "[::1]"))
                && url.query().is_none()
                && url.fragment().is_none(),
            "Nur lokale SearXNG-Instanzen erlaubt."
        );
        Ok((None, base))
    }
}

pub fn research(local_url: &str, company: &str) -> Result<Vec<Reference>> {
    let (_child, base) = endpoint(local_url, &AtomicBool::new(false))?;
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
    let reply = request
        .send()
        .and_then(|r| r.error_for_status())
        .map_err(|_| anyhow::anyhow!("Firmenrecherche fehlgeschlagen. SearXNG prüfen."))?;
    let data: serde_json::Value = serde_json::from_reader(reply.take(2_000_000))?;
    let rows = data["results"]
        .as_array()
        .context("Keine Suchergebnisse im JSON-Format.")?;
    Ok(rows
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
        .collect())
}

pub fn probe(local_url: &str) -> Result<String> {
    let (_child, base) = endpoint(local_url, &AtomicBool::new(false))?;
    let reply = reqwest::blocking::Client::builder()
        .no_proxy()
        .redirect(reqwest::redirect::Policy::none())
        .timeout(Duration::from_secs(20))
        .build()?
        .get(format!("{}/search", base.trim_end_matches("/search")))
        .query(&[("q", "jobs"), ("format", "json")])
        .send()
        .map_err(|_| anyhow::anyhow!("SearXNG nicht erreichbar."))?;
    match reply.status().as_u16() {
        200 => (),
        403 => bail!("JSON gesperrt. search.formats in SearXNG prüfen."),
        429 => bail!("Zu viele Anfragen. Später erneut versuchen."),
        code => bail!("SearXNG meldet HTTP {code}."),
    }
    let data: serde_json::Value =
        serde_json::from_reader(reply.take(2_000_000)).context("Ungültige SearXNG-Antwort.")?;
    let n = data["results"]
        .as_array()
        .context("Trefferliste fehlt.")?
        .len();
    let failed = data["unresponsive_engines"].as_array().map_or(0, Vec::len);
    Ok(format!(
        "SearXNG erreichbar · {n} Treffer · {failed} ausgefallene Suchmaschinen"
    ))
}

impl Request {
    fn fetch(&self, s: &Source, cancel: &AtomicBool) -> Result<Vec<Job>> {
        if s.name == "Demo" {
            return Ok(demo());
        }
        let (_child, base) = if s.name == "SearXNG" {
            endpoint(&self.local_url, cancel)?
        } else {
            (None, String::new())
        };
        sources::fetch(&s.name, &s.board, &self.query, &self.region, &base)
    }

    pub fn execute(self, tx: Sender<Event>, cancel: Arc<AtomicBool>) {
        for s in &self.sources {
            if cancel.load(Ordering::Relaxed) || tx.send(Event::Progress(s.label())).is_err() {
                break;
            }
            let result = self.fetch(s, &cancel);
            if tx.send(Event::Batch(s.clone(), result)).is_err() {
                return;
            }
        }
        let _ = tx.send(Event::Finished(cancel.load(Ordering::Relaxed)));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    fn fixture(status: u16, reply: &'static str) -> String {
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
    fn searxng_probe_distinguishes_unavailable_from_empty() {
        assert!(
            probe(&fixture(403, ""))
                .unwrap_err()
                .to_string()
                .contains("JSON")
        );
        assert!(
            probe(&fixture(429, ""))
                .unwrap_err()
                .to_string()
                .contains("viele")
        );
        let msg = probe(&fixture(
            200,
            r#"{"results":[],"unresponsive_engines":[["demo","timeout"]]}"#,
        ))
        .unwrap();
        assert!(msg.contains("0 Treffer") && msg.contains("1 ausgefallene"));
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
        };
        let jobs = request.fetch(&source, &AtomicBool::new(false))?;
        assert_eq!(jobs.len(), 1);
        assert_eq!(jobs[0].title, "Example");
        assert_eq!(research(&fixture(200, reply), "Example")?.len(), 1);
        Ok(())
    }
}
