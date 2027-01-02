//! Reads the one job page a user pastes, if robots.txt allows it. Portals that are only
//! opened in the browser, local addresses and other hosts are never contacted.

use super::{check, content, listings, policy, posting, send};
use crate::Job;
use crate::model::web_url;
use anyhow::{Context, Result, anyhow, bail, ensure};
use reqwest::{blocking::Client, header::LOCATION};
use scraper::{Html, Selector};
use serde_json::Value;
use std::net::{IpAddr, SocketAddr, ToSocketAddrs};
use std::sync::atomic::AtomicBool;
use std::time::Duration;
use url::{Host, Url};

const AGENT: &str = "job-fainder";
pub const POSTINGS: usize = 20;

struct Reply {
    status: u16,
    location: String,
    body: String,
}

fn allowed(url: &Url) -> Result<&str> {
    ensure!(
        url.scheme() == "https" && url.port().is_none(),
        tr!(
            "Only HTTPS URLs without an explicit port are supported.",
            "Nur https-Adressen ohne Portangabe werden gelesen."
        )
    );
    let host = match url.host() {
        Some(Host::Domain(host)) => host,
        _ => "",
    };
    let local = [
        "localhost",
        "local",
        "internal",
        "intranet",
        "lan",
        "home",
        "corp",
        "private",
        "arpa",
        "test",
        "invalid",
        "onion",
    ];
    ensure!(
        host.rsplit_once('.')
            .is_some_and(|(_, top)| !top.is_empty() && !local.contains(&top)),
        tr!(
            "Only public internet addresses are supported.",
            "Nur öffentliche Internetadressen werden gelesen."
        )
    );
    if let Some(portal) = policy::portal(host) {
        bail!(
            "{} wird nicht automatisch gelesen. Die Stelle bitte von Hand erfassen; der Link ist schon eingetragen.",
            portal.name
        );
    }
    Ok(host)
}

fn public(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(ip) => {
            let [a, b, c, _] = ip.octets();
            !(ip.is_private()
                || ip.is_loopback()
                || ip.is_link_local()
                || ip.is_documentation()
                || a == 0
                || a >= 224
                || (a == 100 && (64..128).contains(&b))
                || (a == 192 && b == 0 && c == 0)
                || (a == 198 && (18..20).contains(&b)))
        }
        IpAddr::V6(ip) => {
            let [a, b, ..] = ip.segments();
            match ip.to_ipv4_mapped() {
                Some(ip) => public(ip.into()),
                // Global unicast without documentation, 6to4 and Teredo addresses.
                None => {
                    a & 0xe000 == 0x2000 && a != 0x2002 && !(a == 0x2001 && matches!(b, 0 | 0xdb8))
                }
            }
        }
    }
}

fn load(url: &Url, cancel: &AtomicBool) -> Result<Reply> {
    check(cancel)?;
    let host = allowed(url)?;
    let addresses: Vec<SocketAddr> = (host, 443)
        .to_socket_addrs()
        .map_err(|_| {
            anyhow!(tr!(
                "Address not found. Check link and internet access.",
                "Adresse nicht gefunden. Link und Internetzugang prüfen."
            ))
        })?
        .collect();
    ensure!(
        !addresses.is_empty() && addresses.iter().all(|a| public(a.ip())),
        tr!(
            "Address points to a private network. Request blocked.",
            "Die Adresse führt in ein privates Netz und wird nicht gelesen."
        )
    );
    // The checked addresses are the ones used, a second lookup could differ.
    let client = Client::builder().resolve_to_addrs(host, &addresses);
    let response = send(client, url, cancel)?;
    let location = response.headers().get(LOCATION);
    Ok(Reply {
        status: response.status().as_u16(),
        location: location
            .and_then(|value| value.to_str().ok())
            .unwrap_or_default()
            .into(),
        body: match String::from_utf8(content(response, cancel)?) {
            Ok(text) => text,
            // Older pages: every Latin-1 byte is the character of the same number.
            Err(err) => err.into_bytes().into_iter().map(char::from).collect(),
        },
    })
}

/// Follows redirects on the same host only.
fn open(url: &Url, get: &mut impl FnMut(&Url) -> Result<Reply>) -> Result<(Url, Reply)> {
    let mut url = url.clone();
    for _ in 0..4 {
        let reply = get(&url)?;
        if !matches!(reply.status, 301 | 302 | 303 | 307 | 308) {
            return Ok((url, reply));
        }
        let next = url
            .join(&reply.location)
            .ok()
            .filter(|n| n.host().is_some());
        let next = next.context(tr!(
            "Page redirects to an invalid address.",
            "Die Seite leitet auf eine ungültige Adresse weiter."
        ))?;
        ensure!(
            next.host() == url.host(),
            "{}",
            tr_format!(
                "Page redirects to {}. Open it in your browser and paste the destination URL.",
                "Die Seite leitet zu {} weiter. Link im Browser öffnen und die Adresse von dort einfügen.",
                next.host_str().unwrap_or_default()
            )
        );
        allowed(&next)?;
        url = next;
    }
    bail!(tr!(
        "Too many redirects. Add the job manually.",
        "Die Seite leitet zu oft weiter. Die Stelle bitte von Hand erfassen."
    ))
}

fn matches(pattern: &str, path: &str) -> bool {
    let (pattern, end) = match pattern.strip_suffix('$') {
        Some(pattern) => (pattern, true),
        None => (pattern, false),
    };
    let mut parts = pattern.split('*');
    let Some(mut rest) = path.strip_prefix(parts.next().unwrap_or_default()) else {
        return false;
    };
    let parts: Vec<_> = parts.collect();
    for (i, part) in parts.iter().enumerate() {
        if end && i + 1 == parts.len() {
            return rest.ends_with(part);
        }
        match rest.find(part) {
            Some(at) => rest = &rest[at + part.len()..],
            None => return false,
        }
    }
    !end || rest.is_empty()
}

/// Compare UTF-8 octets using the same spelling on both sides. Decode only
/// unreserved characters, so %2F cannot become a path separator or %2A a wildcard.
fn robots_path(value: &str) -> String {
    use std::fmt::Write;
    let mut out = String::with_capacity(value.len());
    let mut bytes = value.as_bytes();
    while let Some((&byte, rest)) = bytes.split_first() {
        bytes = rest;
        if byte == b'%'
            && let [hi, lo, ..] = rest
            && let Some(hi) = char::from(*hi).to_digit(16)
            && let Some(lo) = char::from(*lo).to_digit(16)
        {
            let octet = (16 * hi + lo) as u8;
            if octet.is_ascii_alphanumeric() || matches!(octet, b'-' | b'.' | b'_' | b'~') {
                out.push(char::from(octet));
            } else {
                write!(out, "%{octet:02X}").unwrap();
            }
            bytes = &rest[2..];
        } else if byte.is_ascii_graphic() {
            out.push(char::from(byte));
        } else {
            write!(out, "%{byte:02X}").unwrap();
        }
    }
    out
}

/// RFC 9309: rules for this app, otherwise those for all; the longest match decides.
fn permitted(robots: &str, url: &Url) -> Result<Duration> {
    let path = match url.query() {
        Some(query) => format!("{}?{query}", url.path()),
        None => url.path().into(),
    };
    let path = robots_path(&path);
    let (mut own, mut any) = (Vec::new(), Vec::new());
    let (mut own_delay, mut any_delay) = (Duration::ZERO, Duration::ZERO);
    let mut agents: Vec<String> = Vec::new();
    let (mut named, mut in_rules) = (false, false);
    for line in robots.trim_start_matches('\u{feff}').lines() {
        let line = line.split('#').next().unwrap_or_default();
        let Some((key, value)) = line.split_once(':') else {
            continue;
        };
        let value = value.trim();
        match key.trim().to_ascii_lowercase().as_str() {
            "user-agent" => {
                if in_rules {
                    agents.clear();
                    in_rules = false;
                }
                agents.push(value.to_ascii_lowercase());
                named |= value.eq_ignore_ascii_case(AGENT);
            }
            key @ ("allow" | "disallow" | "crawl-delay") => {
                in_rules = true;
                for (agent, rules, delay) in [
                    (AGENT, &mut own, &mut own_delay),
                    ("*", &mut any, &mut any_delay),
                ] {
                    if !agents.iter().any(|a| a == agent) {
                        continue;
                    }
                    if key == "crawl-delay" {
                        // Lever requests one second between requests.
                        let requested = value
                            .parse()
                            .ok()
                            .and_then(|secs| Duration::try_from_secs_f64(secs).ok())
                            .unwrap_or(Duration::MAX);
                        *delay = (*delay).max(requested);
                    } else if !value.is_empty() {
                        let pattern = robots_path(value);
                        if matches(&pattern, &path) {
                            rules.push((pattern.len(), key == "allow"));
                        }
                    }
                }
            }
            _ => (),
        }
    }
    let (rules, delay) = if named {
        (own, own_delay)
    } else {
        (any, any_delay)
    };
    ensure!(
        rules.into_iter().max().is_none_or(|(_, allow)| allow),
        tr!(
            "Site disallows automatic access (robots.txt). Add the job manually.",
            "Die Seite erlaubt keinen automatischen Abruf (robots.txt). Die Stelle bitte von Hand erfassen."
        )
    );
    ensure!(
        delay <= Duration::from_secs(20),
        tr!(
            "Crawl delay in robots.txt unclear or too long. Add the job manually.",
            "Die Wartezeit in robots.txt ist zu lang oder unklar. Die Stelle bitte von Hand erfassen."
        )
    );
    Ok(delay)
}

pub(crate) fn postings(url: &Url, html: &str) -> Vec<Job> {
    let doc = Html::parse_document(html);
    let mut rows = Vec::new();
    for script in doc.select(&Selector::parse("script").unwrap()) {
        let kind = script.attr("type").unwrap_or_default();
        if kind.to_ascii_lowercase().contains("ld+json") {
            // Raw line breaks inside strings are common and invalid.
            let text: String = script.text().collect();
            let text = text.replace(char::is_control, " ");
            if let Ok(data) = serde_json::from_str::<Value>(&text) {
                rows.extend(posting::rows(&data));
            }
        }
    }
    let single = rows.len() == 1;
    let host = url.host_str().unwrap_or_default();
    let mut jobs: Vec<_> = rows
        .into_iter()
        .filter_map(|mut row| {
            let own = row["url"]
                .as_str()
                .filter(|s| !s.is_empty())
                .and_then(|link| url.join(link).ok());
            let link = own.filter(|link| !single && link.scheme() == "https");
            row["url"] = link.as_ref().unwrap_or(url).as_str().into();
            let job = listings::posting("Manuell", "", host, &row)?;
            let shared = !single && link.as_ref().is_none_or(|link| link == url);
            Some((job, shared, row["page_id"].take()))
        })
        // One extra usable row tells the UI to show a truncation notice.
        .take(POSTINGS + 1)
        .collect();
    let links: Vec<_> = jobs.iter().map(|(job, _, _)| job.key()).collect();
    for (i, (job, shared, identifier)) in jobs.iter_mut().enumerate() {
        if *shared
            || links
                .iter()
                .enumerate()
                .any(|(j, link)| j != i && link == &links[i])
        {
            job.assign_page_id(&links[i], identifier.as_str().unwrap_or_default().trim());
        }
    }
    jobs.into_iter().map(|(job, _, _)| job).collect()
}

impl Job {
    /// Keep a second role on the same page independent, including when
    /// the user recognises that a site has reused a single-job URL.
    pub(crate) fn assign_page_id(&mut self, link: &str, id: &str) {
        // Never fabricate a fragment or contact the JSON-LD identifier.
        // Reordering a page must not create another copy of a saved job.
        // This local key is persisted. Keep its encoding independent of
        // the architecture and of Rust's internal hash implementation.
        // Some pages use a recruiting campaign's ID for multiple jobs.
        use sha2::{Digest, Sha256};

        let text = if id.is_empty() {
            &self.description[..]
        } else {
            ""
        };
        let mut digest = Sha256::new();
        for value in [link, id, &self.title, &self.company, &self.location, text] {
            digest.update((value.len() as u64).to_le_bytes());
            digest.update(value.as_bytes());
        }
        self.id = format!("page:{:x}", digest.finalize());
        if !id.is_empty() {
            self.id.push(':');
            self.id.extend(id.chars().take(120));
        }
    }
}

fn visit(
    address: &str,
    cancel: &AtomicBool,
    mut get: impl FnMut(&Url) -> Result<Reply>,
) -> Result<Vec<Job>> {
    let mut url =
        web_url(address.trim()).context("Vollständigen Link zur Stelle einfügen, mit https://.")?;
    url.set_fragment(None);
    allowed(&url)?;
    let mut request = |target: &Url| {
        check(cancel)?;
        get(target)
    };
    let robots = open(&url.join("/robots.txt")?, &mut request)?.1;
    let rules = match robots.status {
        200..=299 => robots.body,
        404 | 410 => String::new(),
        code => bail!(
            "robots.txt der Seite ist nicht lesbar (HTTP {code}), deshalb kein Abruf. Später erneut versuchen oder von Hand erfassen."
        ),
    };
    let (url, page) = open(&url, &mut |url| {
        super::wait(permitted(&rules, url)?, cancel);
        request(url)
    })?;
    match page.status {
        200..=299 => (),
        404 | 410 => bail!(
            "{}",
            tr_format!(
                "Listing offline (HTTP {}). Check link in browser.",
                "Die Anzeige ist nicht mehr online (HTTP {}). Link im Browser prüfen.",
                page.status
            )
        ),
        code => {
            bail!(
                "{}",
                tr_format!(
                    "Site refused access (HTTP {code}). Add the job manually.",
                    "Die Seite lehnt den Abruf ab (HTTP {code}). Die Stelle bitte von Hand erfassen."
                )
            )
        }
    }
    let jobs = postings(&url, &page.body);
    ensure!(
        !jobs.is_empty(),
        tr!(
            "No machine-readable listing (JobPosting). Add the job manually. The link is already filled in.",
            "Die Seite enthält keine maschinenlesbare Stellenanzeige (JobPosting). Die Stelle bitte von Hand erfassen; der Link ist schon eingetragen."
        )
    );
    Ok(jobs)
}

/// Requests robots.txt and the page. Several postings on one page are all returned.
pub fn read(address: &str, cancel: &AtomicBool) -> Result<Vec<Job>> {
    visit(address, cancel, |url| load(url, cancel))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::Mode;

    fn reply(status: u16, body: &str) -> Result<Reply> {
        Ok(Reply {
            status,
            location: String::new(),
            body: body.into(),
        })
    }

    const PAGE: &str = r#"<html><script type="application/ld+json">{"@type":"WebSite","name":"x"}</script>
        <script type="application/LD+JSON; charset=utf-8">{"@context":"https://schema.org","@graph":[{"@type":"Organization"},
        {"@type":["JobPosting"],"title":"Koch (m/w/d)","url":"https://other.example.org/","datePosted":"2026-12-01","dateModified":"2026-12-08T22:30:00+01:00","validThrough":"2099-01-31T00:00",
        "description":"<p>Homeoffice nein.</p>
        <p>Bewerbung an jobs@firma.de</p>","hiringOrganization":{"name":"Firma GmbH"},"employmentType":["FULL_TIME","OTHER"],
        "jobLocation":[{"address":{"addressLocality":"Köln","addressCountry":{"name":"DE"}}},{"address":{"addressLocality":"Bonn"}}],
        "baseSalary":{"currency":"EUR","value":{"value":40000,"unitText":"YEAR"}}}]}</script></html>"#;

    #[test]
    fn page_becomes_a_manual_job() {
        let mut asked = Vec::new();
        let jobs = visit(
            "https://firma.de/jobs/1?id=2#top",
            &AtomicBool::new(false),
            |url| {
                asked.push(url.to_string());
                if url.path() == "/robots.txt" {
                    reply(404, "")
                } else {
                    reply(200, PAGE)
                }
            },
        )
        .unwrap();
        assert_eq!(
            asked,
            [
                "https://firma.de/robots.txt",
                "https://firma.de/jobs/1?id=2"
            ]
        );
        let [job] = &jobs[..] else { panic!("{jobs:?}") };
        assert_eq!(
            [
                &job.source,
                &job.title,
                &job.company,
                &job.location,
                &job.url
            ],
            [
                "Manuell",
                "Koch (m/w/d)",
                "Firma GmbH",
                "Köln, DE; Bonn",
                "https://firma.de/jobs/1?id=2"
            ]
        );
        let d = &job.details;
        assert_eq!(d.updated, "2026-12-08");
        assert!(d.summary().contains("Aktualisiert laut Quelle: 2026-12-08"));
        assert_eq!(
            [&d.published, &d.expires, &d.contract, &d.salary, &d.email],
            [
                "2026-12-01",
                "2099-01-31",
                "Vollzeit",
                "40000 EUR / YEAR",
                "jobs@firma.de"
            ]
        );
        assert_ne!(job.work_mode, Some(Mode::Remote));
    }

    #[test]
    fn employer_can_be_referenced_within_the_same_graph() {
        let html = r##"<script type="application/ld+json">{"@graph":[
            {"@type":"JobPosting","title":"A","hiringOrganization":{"@id":"#firma"}},
            {"@type":"JobPosting","title":"B","hiringOrganization":{"@id":"#firma","name":"Andere GmbH"}},
            {"@type":"JobPosting","title":"C","hiringOrganization":{"@id":"https://andere.de/#firma"}},
            {"@type":"Organization","@id":"#firma","name":"Firma GmbH"}
        ]}</script>"##;
        let jobs = postings(&Url::parse("https://firma.de/jobs").unwrap(), html);
        assert_eq!(jobs[0].company, "Firma GmbH");
        assert_eq!(jobs[1].company, "Andere GmbH");
        assert_eq!(jobs[2].company, "firma.de");
    }

    #[test]
    fn several_postings_keep_their_own_links() {
        let html = r#"<script type="application/ld+json">[{"@type":"JobPosting","title":"A","url":"/a"},
            {"@type":"JobPosting","title":"B","url":"http://firma.de/b","jobLocationType":"TELECOMMUTE"}]</script>"#;
        let url = Url::parse("https://firma.de/jobs").unwrap();
        let jobs = postings(&url, html);
        assert_eq!(jobs[0].url, "https://firma.de/a");
        assert_eq!(jobs[1].url, "https://firma.de/jobs");
        assert_eq!(
            (jobs[0].company.as_str(), jobs[1].remote),
            ("firma.de", true)
        );
    }

    #[test]
    fn closed_portals_and_private_addresses_are_never_contacted() {
        for address in [
            "http://firma.de/1",
            "https://firma.de:8443/1",
            "https://127.0.0.1/1",
            "https://[::1]/1",
            "https://2130706433/",
            "https://localhost/1",
            "https://nas.local/1",
            "https://intranet/1",
            "https://user:pw@firma.de/",
            "file:///c:/1",
            "https://de.linkedin.com/jobs/view/1",
            "https://www.linkedin.com./jobs/view/1",
            "https://www.stepstone.de/1",
            "https://www.stepstone.be/1",
            "https://www.glassdoor.at/1",
            "https://www.google.at/1",
            "https://www.indeed.co.uk/1",
            "https://de.indeed.com/viewjob?jk=1",
            "https://www.arbeitsagentur.de/jobsuche/jobdetail/1",
            "https://www.jobs.ch/de/1",
            "https://www.welcometothejungle.com/en/jobs/1",
            "https://remote.com/jobs/1",
        ] {
            let result = visit(address, &AtomicBool::new(false), |url| {
                panic!("requested {url}")
            });
            assert!(result.is_err(), "{address}");
        }
        for ip in [
            "10.0.0.1",
            "192.168.1.1",
            "172.16.0.1",
            "169.254.1.1",
            "100.64.0.1",
            "0.0.0.0",
            "224.0.0.1",
            "::1",
            "fe80::1",
            "fd00::1",
            "::ffff:10.0.0.1",
            "2002:a00:1::",
        ] {
            assert!(!public(ip.parse().unwrap()), "{ip}");
        }
        for ip in ["93.184.216.34", "2606:4700::1111"] {
            assert!(public(ip.parse().unwrap()), "{ip}");
        }
    }

    #[test]
    fn stop_after_robots_or_redirect_never_requests_another_page() {
        use std::sync::atomic::Ordering;
        for stop_at in ["/robots.txt", "/jobs/1"] {
            let cancel = AtomicBool::new(false);
            let result = visit("https://firma.de/jobs/1", &cancel, |url| {
                assert!(!cancel.load(Ordering::Relaxed), "extra request: {url}");
                if url.path() == stop_at {
                    cancel.store(true, Ordering::Relaxed);
                }
                match url.path() {
                    "/robots.txt" => reply(200, "User-agent: *\nAllow: /"),
                    "/jobs/1" => Ok(Reply {
                        status: 302,
                        location: "/jobs/2".into(),
                        body: String::new(),
                    }),
                    _ => panic!("unexpected request: {url}"),
                }
            });
            assert!(result.unwrap_err().to_string().contains("Abgebrochen"));
        }
    }

    #[test]
    fn stop_interrupts_the_robots_delay() -> Result<()> {
        use std::sync::{Arc, atomic::Ordering, mpsc};
        let cancel = Arc::new(AtomicBool::new(false));
        let stop = cancel.clone();
        let (ready, waiting) = mpsc::channel();
        let (done, result) = mpsc::channel();
        std::thread::spawn(move || {
            let response = visit("https://firma.de/jobs/1", &cancel, |url| {
                assert_eq!(url.path(), "/robots.txt");
                ready.send(())?;
                reply(200, "User-agent: *\nCrawl-delay: 20")
            });
            let _ = done.send(response);
        });
        waiting.recv_timeout(Duration::from_secs(5))?;
        stop.store(true, Ordering::Relaxed);
        let error = result.recv_timeout(Duration::from_secs(5))?.unwrap_err();
        assert!(error.to_string().contains("Abgebrochen"));
        Ok(())
    }

    #[test]
    fn robots_normalizes_utf8_and_unreserved_octets_but_keeps_delimiters() {
        let blocked = |rule: &str, path: &str| {
            let url = Url::parse("https://firma.de").unwrap().join(path).unwrap();
            permitted(&format!("User-agent: *\nDisallow: {rule}"), &url).is_err()
        };
        assert!(blocked("/büro/", "/b%C3%BCro/1"));
        assert!(blocked("/b%c3%bcro/", "/büro/1"));
        assert!(blocked("/%62üro/*?q=ä$", "/büro/1?q=%C3%A4"));
        assert!(blocked("/jobs/~", "/jobs/%7e"));
        assert!(blocked("/a%2fb", "/a%2Fb"));
        assert!(!blocked("/a%2fb", "/a/b"));
        assert!(!blocked("/a/b", "/a%2Fb"));
        assert!(!blocked("/a%3Fb", "/a?b"));
        assert!(!blocked("/a%2Ab", "/axb"));
        let rules = "User-agent: *\nAllow: /b%c3%bcro/\nDisallow: /büro/x";
        assert!(permitted(rules, &Url::parse("https://firma.de/büro/x").unwrap()).is_err());
    }

    #[test]
    fn robots_and_redirects_are_respected() {
        let rules = "User-agent: other\nDisallow: /\n\nUser-agent: *\nDisallow: /jobs/ # no\nAllow: /jobs/open\nDisallow: /*.pdf$\n";
        let ok = |path: &str| {
            permitted(
                rules,
                &Url::parse("https://firma.de").unwrap().join(path).unwrap(),
            )
            .is_ok()
        };
        assert!(ok("/") && ok("/jobs/open/1") && ok("/a.pdf?x=1"));
        assert!(!ok("/jobs/1") && !ok("/a.pdf"));
        let own = format!("{rules}User-Agent: Job-FAInder\nDisallow: /x\n");
        let url = Url::parse("https://firma.de/jobs/1").unwrap();
        assert!(permitted(&own, &url).is_ok());
        let delayed = "User-agent: *\nAllow: /\nCrawl-delay: 1\n";
        assert_eq!(permitted(delayed, &url).unwrap(), Duration::from_secs(1));
        assert!(permitted(&format!("{delayed}Crawl-delay: 200"), &url).is_err());
        let own = format!("{delayed}User-agent: Job-FAInder\nCrawl-delay: 0.5");
        assert_eq!(permitted(&own, &url).unwrap(), Duration::from_millis(500));

        let error = |robots: u16, status: u16, location: &str| {
            let result = visit(
                "https://firma.de/jobs/1",
                &AtomicBool::new(false),
                |url| match url.path() {
                    "/robots.txt" => reply(robots, "User-agent: *\nDisallow: /intern"),
                    "/jobs/1" => Ok(Reply {
                        status,
                        location: location.into(),
                        body: "<html/>".into(),
                    }),
                    _ => reply(200, PAGE),
                },
            );
            result.err().map(|err| err.to_string()).unwrap_or_default()
        };
        assert!(error(503, 200, "").contains("robots.txt"));
        assert!(error(429, 200, "").contains("HTTP 429"));
        assert!(error(403, 200, "").contains("HTTP 403"));
        assert!(error(200, 200, "").contains("JobPosting"));
        assert!(error(200, 403, "").contains("HTTP 403"));
        assert!(error(200, 302, "https://andere.de/1").contains("andere.de"));
        assert!(error(200, 302, "http://firma.de/2").contains("https"));
        assert!(error(200, 302, "/intern/2").contains("robots.txt"));
        assert!(error(200, 302, "/jobs/1").contains("zu oft"));
        assert_eq!(error(200, 301, "/2"), "");
    }
    #[test]
    fn ambiguous_reference_codes_do_not_merge_independent_jobs() {
        let url = Url::parse("https://example.org/stellen").unwrap();
        let jobs = |names: [&str; 2]| {
            let rows = names.map(|title| serde_json::json!({"@type":"JobPosting","title":title,"identifier":{"value":"Gruppen-ID"}}));
            postings(
                &url,
                &format!(
                    r#"<script type="application/ld+json">{}</script>"#,
                    serde_json::to_string(&rows).unwrap()
                ),
            )
        };
        let items = jobs(["Büro", "Montage"]);
        assert_eq!(items.len(), 2);
        assert_ne!(items[0].id, items[1].id);
        assert_eq!(items[1].id, jobs(["Montage", "Büro"])[0].id);
        assert_eq!(items[0].page_reference(), Some("Gruppen-ID"));
    }
}
