//! Job alert mails from local .eml files. Links are kept as search hints and never opened.
//! Manual imports return links only. The optional folder reader also classifies replies locally.

pub mod inbox;
use crate::Job;
use crate::model::{names_job, web_url};
use anyhow::{Context, Result, ensure};
use base64::Engine;
use scraper::{ElementRef, Html, Selector};
use std::collections::HashSet;
use std::path::Path;

/// A link that may lead to a posting; only its text says so.
#[derive(Clone, Debug, PartialEq)]
pub struct Lead {
    pub title: String,
    pub url: String,
    /// Domain of the sender as stated in the mail.
    pub sender: String,
    pub date: String,
}

// Shared with the reader for existing entries. This note belongs to
// the local import history and is never part of a posting.
const NOTICE: &str = "Suchhinweis aus einer Jobalarm-Mail von ";

impl Job {
    pub fn mail_notice(&self) -> bool {
        self.description.trim_start().starts_with(NOTICE)
    }
}

impl Lead {
    /// The employer stays open: alert mails name it only in changing layouts.
    pub fn job(&self) -> Job {
        let date = if self.date.is_empty() {
            String::new()
        } else {
            format!(" vom {}", self.date)
        };
        Job {
            id: self.url.clone(),
            source: "Jobalarm".into(),
            title: self.title.clone(),
            description: format!(
                "{NOTICE}{}{date}. Anzeigentext auf der Zielseite prüfen.",
                self.sender
            ),
            url: self.url.clone(),
            ..Default::default()
        }
    }
}

const MAX_FILE: u64 = 25_000_000;
const DEPTH: usize = 10;

/// Whole link texts of footers and buttons, which never name a posting.
const BUTTONS: &[&str] = &[
    "agb",
    "anmelden",
    "ansehen",
    "app store",
    "apply job",
    "bearbeiten",
    "contact us",
    "datenschutz",
    "datenschutzerklärung",
    "details",
    "einstellungen",
    "google play",
    "hilfe",
    "impressum",
    "kontakt",
    "mehr anzeigen",
    "mehr erfahren",
    "newsletter",
    "online ansehen",
    "passwort ändern",
    "privacy",
    "privacy policy",
    "profil",
    "profil bearbeiten",
    "settings",
    "terms",
    "terms & conditions",
    "view job",
    "view jobs",
    "zum job",
    "zum stellenangebot",
    "zur anzeige",
    "zur stelle",
];
/// The same as part of a longer text.
const PHRASES: &[&str] = &[
    "abbestellen",
    "abmelden",
    "alle jobs",
    "alle stellen",
    "im browser",
    "jetzt bewerben",
    "job alert",
    "jobalarm",
    "jobs anzeigen",
    "mehr jobs",
    "see all",
    "stellen anzeigen",
    "unsubscribe",
    "view all",
    "view in browser",
    "weitere jobs",
    "weitere stellen",
];

pub fn read(path: &Path) -> Result<Vec<Lead>> {
    let size = path
        .metadata()
        .context(tr!("Cannot read file.", "Datei nicht lesbar."))?
        .len();
    ensure!(
        size <= MAX_FILE,
        tr!("File exceeds 25 MB.", "Datei größer als 25 MB.")
    );
    let leads =
        parse(&std::fs::read(path).context(tr!("Cannot read file.", "Datei nicht lesbar."))?);
    ensure!(
        !leads.is_empty(),
        tr!(
            "No job links found. Use .eml files containing HTML.",
            "Keine Links zu Stellen gefunden. Gelesen werden .eml-Dateien mit HTML-Teil."
        )
    );
    Ok(leads)
}

fn parse(mail: &[u8]) -> Vec<Lead> {
    let (head, body) = split(mail);
    let from = header(&head, "from");
    let sender = from
        .rsplit_once('@')
        .map(|(_, domain)| {
            domain
                .chars()
                .take_while(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-'))
                .collect::<String>()
                .to_lowercase()
        })
        .filter(|domain| !domain.is_empty())
        .unwrap_or_else(|| "unbekannt".into());
    let date = chrono::DateTime::parse_from_rfc2822(header(&head, "date").trim())
        .map(|date| date.date_naive().to_string())
        .unwrap_or_default();
    let mut pages = Vec::new();
    html(&head, body, 0, &mut pages);
    let mut seen = HashSet::new();
    let mut leads = Vec::new();
    for (title, url) in pages.iter().flat_map(|page| links(page, &sender)) {
        if seen.insert(url.clone()) {
            leads.push(Lead {
                title,
                url,
                sender: sender.clone(),
                date: date.clone(),
            });
        }
    }
    leads
}

/// Unfolded header lines and the body behind the first empty line.
fn split(part: &[u8]) -> (Vec<String>, &[u8]) {
    let mut head: Vec<String> = Vec::new();
    let mut at = 0;
    while at < part.len() {
        let end = part[at..]
            .iter()
            .position(|b| *b == b'\n')
            .map_or(part.len(), |n| at + n + 1);
        let line = decode(&part[at..end], "utf-8");
        let line = line.trim_end();
        at = end;
        if line.is_empty() {
            break;
        }
        match head.last_mut() {
            Some(last) if line.starts_with([' ', '\t']) => {
                last.push(' ');
                last.push_str(line.trim_start());
            }
            _ => head.push(line.into()),
        }
    }
    (head, &part[at..])
}

fn header<'a>(head: &'a [String], name: &str) -> &'a str {
    head.iter()
        .filter_map(|line| line.split_once(':'))
        .find(|(key, _)| key.trim().eq_ignore_ascii_case(name))
        .map_or("", |(_, value)| value.trim())
}

/// `charset` or `boundary` of a content type.
fn parameter(kind: &str, name: &str) -> Option<String> {
    let mut rest = kind;
    while let Some((_, tail)) = rest.split_once(';') {
        rest = tail;
        let Some((key, value)) = tail.split_once('=') else {
            break;
        };
        if key.trim().eq_ignore_ascii_case(name) {
            let value = value.trim_start();
            return match value.strip_prefix('"') {
                Some(quoted) => quoted.split('"').next(),
                None => value.split([';', ' ']).next(),
            }
            .map(Into::into);
        }
    }
    None
}

fn html(head: &[String], body: &[u8], depth: usize, out: &mut Vec<String>) {
    // Linked files and forwarded content are not part of the alert body.
    if header(head, "content-disposition")
        .split(';')
        .next()
        .is_some_and(|kind| kind.trim().eq_ignore_ascii_case("attachment"))
    {
        return;
    }
    let kind = header(head, "content-type");
    let lower = kind.to_ascii_lowercase();
    if lower.starts_with("multipart/") && depth < DEPTH {
        let Some(boundary) = parameter(kind, "boundary").filter(|b| !b.is_empty()) else {
            return;
        };
        for part in parts(body, &boundary) {
            let (head, body) = split(part);
            html(&head, body, depth + 1, out);
        }
    } else if lower.starts_with("text/html") {
        let raw = match header(head, "content-transfer-encoding")
            .to_ascii_lowercase()
            .as_str()
        {
            "quoted-printable" => quoted(body),
            "base64" => base64(body),
            _ => body.to_vec(),
        };
        let charset = parameter(kind, "charset").unwrap_or_default();
        out.push(decode(&raw, &charset));
    }
}

/// The pieces between the boundary lines; a missing end is tolerated.
fn parts<'a>(body: &'a [u8], boundary: &str) -> Vec<&'a [u8]> {
    let marker = format!("--{boundary}");
    let mut parts = Vec::new();
    let mut start = None;
    let mut at = 0;
    for line in body.split_inclusive(|b| *b == b'\n') {
        if let Some(rest) = line.strip_prefix(marker.as_bytes())
            && matches!(rest.trim_ascii(), b"" | b"--")
        {
            if let Some(start) = start {
                parts.push(&body[start..at]);
            }
            start = (rest.trim_ascii() != b"--").then_some(at + line.len());
        }
        at += line.len();
    }
    if let Some(start) = start {
        parts.push(&body[start..]);
    }
    parts
}

fn quoted(body: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(body.len());
    let mut at = 0;
    while at < body.len() {
        let rest = &body[at + 1..];
        let code = rest.get(..2).and_then(|two| {
            let two = std::str::from_utf8(two).ok()?;
            u8::from_str_radix(two, 16).ok()
        });
        if body[at] != b'=' {
            out.push(body[at]);
            at += 1;
        } else if let Some(byte) = code {
            out.push(byte);
            at += 3;
        } else if rest.starts_with(b"\r\n") {
            at += 3;
        } else if rest.starts_with(b"\n") {
            at += 2;
        } else {
            out.push(b'=');
            at += 1;
        }
    }
    out
}

fn base64(body: &[u8]) -> Vec<u8> {
    let mut data: Vec<u8> = body
        .iter()
        .copied()
        .filter(|b| b.is_ascii_alphanumeric() || matches!(b, b'+' | b'/'))
        .collect();
    // A truncated mail keeps everything up to the last full group.
    if data.len() % 4 == 1 {
        data.pop();
    }
    base64::engine::general_purpose::STANDARD_NO_PAD
        .decode(&data)
        .unwrap_or_default()
}

/// UTF-8 and the Western single-byte sets; mails often label Windows-1252 as ISO-8859-1.
fn decode(raw: &[u8], charset: &str) -> String {
    const EXTRA: &str = "€\u{81}‚ƒ„…†‡ˆ‰Š‹Œ\u{8d}Ž\u{8f}\u{90}‘’“”•–—˜™š›œ\u{9d}žŸ";
    let charset = charset.to_ascii_lowercase();
    if !charset.starts_with("iso-8859-1") && !charset.starts_with("windows-125") {
        return String::from_utf8_lossy(raw).into_owned();
    }
    raw.iter()
        .map(|&b| match b {
            0x80..=0x9f => EXTRA.chars().nth(usize::from(b - 0x80)).unwrap_or(' '),
            0xa4 if charset == "iso-8859-15" => '€',
            _ => char::from(b),
        })
        .collect()
}

/// A sender is a layout hint only. The title may be a small part of a linked
/// card. Always take the actual href, never an originalsrc or a redirect parameter.
fn portal_titles(sender: &str) -> Option<Selector> {
    let css = match sender {
        "linkedin.com" => "a[href].font-bold.text-md",
        "google.com" => "a[href] td > div > span:first-child",
        "notification.prod.jobteaser.net" => ".card-content a[href] .t-head",
        "alertes.lesjeudis.com" => "a[href] td > div:first-child",
        "emails.hellowork.com" => ".bg-dark-cards a[href].dark-style-color",
        // The middle link names the job, between employer and location.
        "welcometothejungle.com" => ".job-item-inner tr:nth-child(3) a[href]",
        "indeed.com" | "indeed.de" | "de.indeed.com" | "match.indeed.com" => {
            "h2 a[href].strong-text-link"
        }
        "glassdoor.de" | "glassdoor.com" => {
            "a[href] p[style*='font-weight:600'], a[href] p[style*='font-weight: 600']"
        }
        // Digest and single recommendation, respectively.
        "app.instaffo.com" => {
            "a[href][style*='font-weight:600'], a[href][style*='font-weight: 600'], \
             div[style*='font-size:20px'] > a[href], div[style*='font-size: 20px'] > a[href]"
        }
        _ => return None,
    };
    Some(Selector::parse(css).unwrap())
}

fn listing(title: ElementRef<'_>, link: ElementRef<'_>) -> Option<(String, String)> {
    let text: Vec<&str> = title.text().flat_map(str::split_whitespace).collect();
    let title: String = text.join(" ").chars().take(200).collect();
    let lower = title.to_lowercase();
    let letters = title.chars().filter(|c| c.is_alphabetic()).count();
    // Keep established three-letter job titles without admitting generic
    // links such as FAQ, App, AGB or three-letter company names.
    let short_role = matches!(
        lower.as_str(),
        "ceo" | "cfo" | "cto" | "coo" | "cio" | "cmo" | "cpo" | "cso" | "cdo" | "cxo"
    );
    if (letters < 4 && !short_role)
        || title.contains("://")
        || BUTTONS.contains(&lower.as_str())
        || PHRASES.iter().any(|s| lower.contains(s))
    {
        return None;
    }
    Some((title, tidy(link.attr("href")?.trim())?))
}

fn links(page: &str, sender: &str) -> Vec<(String, String)> {
    let doc = Html::parse_document(page);
    let anchors = Selector::parse("a[href]").unwrap();
    if let Some(selector) = portal_titles(sender) {
        let postings: Vec<_> = doc
            .select(&selector)
            .filter_map(|title| {
                let link = std::iter::once(title)
                    .chain(title.ancestors().filter_map(ElementRef::wrap))
                    .find(|el| anchors.matches(el))?;
                listing(title, link)
            })
            .collect();
        if !postings.is_empty() {
            return postings;
        }
    }
    // PeelJobs repeats the posting URL on its action button. Use that list
    // to distinguish vacancy titles from links to skills, locations and firms.
    // Never apply the provider's layout to links from another site.
    let peel_jobs = |url: &str| {
        web_url(url)
            .is_some_and(|url| matches!(url.host_str(), Some("peeljobs.com" | "www.peeljobs.com")))
    };
    let vacancies: HashSet<_> = doc
        .select(&anchors)
        .filter(|link| {
            link.text()
                .collect::<String>()
                .trim()
                .eq_ignore_ascii_case("apply job")
        })
        .filter_map(|link| tidy(link.attr("href")?.trim()))
        .filter(|url| peel_jobs(url))
        .collect();
    doc.select(&anchors)
        .filter_map(|link| listing(link, link))
        .filter(|(_, url)| vacancies.is_empty() || !peel_jobs(url) || vacancies.contains(url))
        .collect()
}

/// Removes tokens of the reader where the address of the posting is known without them.
fn tidy(link: &str) -> Option<String> {
    let mut url = web_url(link)?;
    let host = url.host_str()?.trim_start_matches("www.").to_owned();
    let on = |domain: &str| host == domain || host.ends_with(&format!(".{domain}"));
    if on("linkedin.com") && url.path().contains("/jobs/view/") {
        let path = url.path().trim_start_matches("/comm").to_owned();
        url.set_path(&path);
        url.set_query(None);
    } else if on("indeed.com") {
        let id = url.query_pairs().find(|(key, _)| key == "jk");
        if let Some(id) = id.map(|(_, id)| id.into_owned()) {
            url.set_path("/viewjob");
            url.query_pairs_mut().clear().append_pair("jk", &id);
        }
    }
    if !url.fragment().is_some_and(names_job) {
        url.set_fragment(None);
    }
    Some(url.into())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn titles(leads: &[Lead]) -> Vec<&str> {
        leads.iter().map(|l| l.title.as_str()).collect()
    }

    #[test]
    fn short_job_titles_survive_without_admitting_footer_links() {
        let page = concat!(
            "<a class='font-bold text-md' href='https://example.org/1'>CTO</a>",
            "<a class='font-bold text-md' href='https://example.org/2'>CFO</a>",
            "<a class='font-bold text-md' href='https://example.org/3'>Pflegekraft</a>",
            "<a class='font-bold text-md' href='https://example.org/4'>AGB</a>",
            "<a class='font-bold text-md' href='https://example.org/5'>FAQ</a>",
            "<a class='font-bold text-md' href='https://example.org/6'>App</a>",
            "<a class='font-bold text-md' href='mailto:test@example.org'>CEO</a>"
        );
        for sender in ["linkedin.com", "example.org"] {
            let mail = format!("From: alert@{sender}\r\nContent-Type: text/html\r\n\r\n{page}");
            assert_eq!(
                titles(&parse(mail.as_bytes())),
                ["CTO", "CFO", "Pflegekraft"]
            );
        }
    }

    #[test]
    fn portal_cards_only_use_the_title_and_its_own_link() {
        let cases = [
            (
                "linkedin.com",
                "<a href='URL' class='text-md font-bold'>Pflegekraft</a>",
            ),
            (
                "google.com",
                "<a href='URL'><table><tr><td>R</td><td><div><span>Pflegekraft</span><div>Berlin</div></div></td></tr></table></a>",
            ),
            (
                "notification.prod.jobteaser.net",
                "<div class='card-content'><a href='URL'>Klinik <span class='t-head'><b>Pflegekraft</b></span> Berlin</a></div>",
            ),
            (
                "alertes.lesjeudis.com",
                "<a href='URL'><table><tr><td><div>Pflegekraft</div><div>Berlin</div></td></tr></table></a>",
            ),
            (
                "emails.hellowork.com",
                "<div class='bg-dark-cards'><a class='dark-style-color' href='URL'>Pflegekraft</a><a href='https://example.org/apply'>Bewerben</a></div>",
            ),
            (
                "welcometothejungle.com",
                concat!(
                    "<table class='job-item-inner'><tr><td><a href='https://example.org/firma'>Klinik</a></td></tr>",
                    "<tr><td></td></tr><tr><td><a href='URL'>Pflegekraft</a></td></tr>",
                    "<tr><td></td></tr><tr><td><a href='https://example.org/ort'>Berlin</a></td></tr></table>"
                ),
            ),
            (
                "indeed.com",
                "<h2><a href='URL' class='strong-text-link'>Pflegekraft</a></h2>",
            ),
            (
                "glassdoor.de",
                "<a href='URL'>Klinik <p style='font-weight: 600'>Pflegekraft</p><p>Berlin</p></a>",
            ),
            (
                "app.instaffo.com",
                "<a style='font-weight:600' href='URL'>Pflegekraft</a>",
            ),
            (
                "app.instaffo.com",
                "<div style='font-size:20px'><a href='URL'>Pflegekraft</a></div>",
            ),
        ];
        let url =
            "https://eu.safelinks.protection.outlook.com/?url=https%3A%2F%2Fexample.org%2F1&test=2";
        for (domain, card) in cases {
            let card = card.replace(
                "href='URL'",
                &format!("href='{url}' originalsrc='https://example.org/wrong'"),
            );
            let mail = format!(
                "From: test@{domain}\r\nContent-Type: text/html\r\n\r\n{card}\
                <a href='https://example.org/account'>Mein Konto</a>"
            );
            let leads = parse(mail.as_bytes());
            assert_eq!(titles(&leads), ["Pflegekraft"], "{domain}");
            assert_eq!(leads[0].url, url, "{domain}");
        }
    }

    #[test]
    fn generic_alerts_need_no_specific_layout() {
        let page = "<a href='https://example.org/1' class='font-bold text-md'>Produktmanager</a>\
                    <a href='https://example.org/2'>Buchhaltung</a>";
        for sender in ["linkedin.com.example.org", "google.com", "unbekannt"] {
            assert_eq!(links(page, sender).len(), 2);
        }
        let changed = "<a href='mailto:test@example.org' class='font-bold text-md'>Service</a>\
                       <a href='https://example.org/2'>Buchhaltung</a>";
        assert_eq!(
            links(changed, "linkedin.com"),
            [("Buchhaltung".into(), "https://example.org/2".into())]
        );
    }

    /// Only read the selected anonymous copy. Never print the path, mail or extracted links.
    #[test]
    #[ignore = "requires an anonymized local .eml and expected count, see docs/lokale-abnahme.md"]
    fn local_alert_acceptance() -> Result<()> {
        use anyhow::anyhow;

        let file = std::env::var_os("JOBFINDER_TEST_EML")
            .map(std::path::PathBuf::from)
            .ok_or_else(|| anyhow!("Kein Testpfad angegeben."))?;
        let expected = std::env::var("JOBFINDER_TEST_EML_COUNT")
            .ok()
            .and_then(|s| s.parse::<usize>().ok())
            .filter(|n| *n > 0)
            .ok_or_else(|| anyhow!("Positive Anzahl erwarteter Stellen angeben."))?;
        ensure!(
            file.is_absolute()
                && file
                    .extension()
                    .and_then(|ext| ext.to_str())
                    .is_some_and(|ext| ext.eq_ignore_ascii_case("eml"))
                && file.symlink_metadata().is_ok_and(|m| m.is_file()),
            "Absolute Adresse einer lokalen .eml-Datei ohne symbolischen Link erforderlich."
        );
        let leads = read(&file).map_err(|_| anyhow!("Testmail nicht als Jobalarm lesbar."))?;
        ensure!(
            leads.len() == expected,
            "Anzahl der Suchhinweise weicht ab."
        );
        let mut urls = HashSet::new();
        for lead in &leads {
            let job = lead.job();
            ensure!(
                !lead.title.trim().is_empty()
                    && web_url(&lead.url).is_some()
                    && urls.insert(&lead.url)
                    && job.source == "Jobalarm"
                    && job.excerpt()
                    && job.title == lead.title
                    && job.url == lead.url,
                "Ungültiger oder doppelter Suchhinweis."
            );
        }
        Ok(())
    }

    #[test]
    fn portal_alert_keeps_titles_but_not_company_and_skill_links() {
        let mail = concat!(
            "Content-Type: text/html\r\n\r\n",
            "<a href='https://peeljobs.com/'>Peeljobs</a>",
            "<a href='https://peeljobs.com/test-1/'>Software Developer</a>",
            "<a href='https://peeljobs.com/example-job-openings/'>Muster GmbH</a>",
            "<a href='https://peeljobs.com/jobs-for-rust/'>Rust</a>",
            "<a href='https://peeljobs.com/test-1/'>Apply Job</a>",
            "<a href='https://peeljobs.com/test-2/'> Apply Job </a>",
            "<a href='https://peeljobs.com/test-2/'>QA Engineer</a>",
            "<a href='https://peeljobs.com/page/about-us/'>About Peeljobs</a>",
            "<a href='https://other.example.org/jobs/3'>Pflegekraft</a>"
        );
        assert_eq!(
            titles(&parse(mail.as_bytes())),
            ["Software Developer", "QA Engineer", "Pflegekraft"]
        );
    }

    #[test]
    fn nested_quoted_printable_mail() {
        let mail = concat!(
            "Received: from x\r\n",
            "From: =?utf-8?q?J=C3=B6bs?= <alerts@Mail.Example.org>\r\n",
            "Date: Sat, 26 Dec 2026 08:00:00 +0100\r\n",
            "Subject: Geheim\r\n",
            "Content-Type: multipart/mixed;\r\n boundary=\"a b\"\r\n\r\n",
            "--a b\r\nContent-Type: multipart/alternative; boundary=in\r\n\r\n",
            "--in\r\nContent-Type: text/plain\r\n\r\nhttps://example.org/plain\r\n",
            "--in\r\nContent-Type: text/html; charset=ISO-8859-1\r\n",
            "Content-Transfer-Encoding: quoted-printable\r\n\r\n",
            "<a href=3D\"https://www.linkedin.com/comm/jobs/view/42/?otpToken=3Dgeheim&amp;x=3D1\"><b>K=F6chin</b>\r\n (m/w/d)</a>\r\n",
            "<a href=3D\"https://www.linkedin.com/comm/jobs/view/42/?trk=3Dbutton\">Koch noch einmal</a>\r\n",
            "<a href=3D\"https://click.example.org/t?u=3D1\">Verk=E4ufer =\r\nin Bonn =96 Teilzeit</a>\r\n",
            "<a href=3D\"https://example.org/h\">K=FCchenhilfe</a><a href=3D\"https://example.org/i\">Hilfe</a>\r\n",
            "<a href=3D\"https://example.org/x\">Jobalarm abbestellen</a><a href=3D\"mailto:a@b.de\">Schreiben</a>\r\n",
            "--in--\r\n--a b--\r\n"
        );
        let leads = parse(mail.as_bytes());
        assert_eq!(
            titles(&leads),
            [
                "Köchin (m/w/d)",
                "Verkäufer in Bonn – Teilzeit",
                "Küchenhilfe"
            ]
        );
        assert_eq!(leads[0].url, "https://www.linkedin.com/jobs/view/42/");
        assert_eq!(leads[1].url, "https://click.example.org/t?u=1");
        assert_eq!(
            (leads[0].sender.as_str(), leads[0].date.as_str()),
            ("mail.example.org", "2026-12-26")
        );
        let job = serde_json::to_string(&leads[0].job()).unwrap();
        assert!(
            job.contains("Suchhinweis") && !job.contains("eheim"),
            "{job}"
        );
    }

    #[test]
    fn distinct_jobs_in_fragments_but_no_links_from_attachments() {
        let mail = concat!(
            "Content-Type: multipart/mixed; boundary=alert\r\n\r\n",
            "--alert\r\nContent-Type: text/html\r\nContent-Disposition: inline\r\n\r\n",
            "<a href='https://example.org/#/job/101'>Projektleitung</a>\r\n",
            "<a href='https://example.org/#/job/102'>Assistenz</a>\r\n",
            "<a href='https://example.org/3#apply'>Werkstudent</a>\r\n",
            "<a href='https://example.org/3'>Werkstudent</a>\r\n",
            "--alert\r\nContent-Type: text/html\r\n",
            "Content-Disposition: ATTACHMENT; filename=sonstiges.html\r\n\r\n",
            "<a href='https://example.org/4'>Anhang</a>\r\n--alert--\r\n",
        );
        let leads = parse(mail.as_bytes());
        assert_eq!(
            titles(&leads),
            ["Projektleitung", "Assistenz", "Werkstudent"]
        );
        assert_eq!(leads[0].url, "https://example.org/#/job/101");
        assert_ne!(leads[0].job().key(), leads[1].job().key());
        assert_eq!(leads[2].url, "https://example.org/3");
    }

    #[test]
    fn base64_mail_and_damaged_input() {
        let page =
            "<a href='https://de.indeed.com/rc/clk?jk=ab12&from=ja&tk=geheim'>Pflegekraft Köln</a>";
        let data = base64::engine::general_purpose::STANDARD.encode(page);
        let (one, two) = data.split_at(40);
        let mail = format!(
            "from: a@b.de\ncontent-type: TEXT/HTML; charset=\"UTF-8\"\ncontent-transfer-encoding: BASE64\n\n{one}\n{two}\n"
        );
        let leads = parse(mail.as_bytes());
        assert_eq!(titles(&leads), ["Pflegekraft Köln"]);
        assert_eq!(leads[0].url, "https://de.indeed.com/viewjob?jk=ab12");
        assert!(leads[0].date.is_empty());

        let mut nested: String = (0..50)
            .map(|i| format!("Content-Type: multipart/mixed; boundary=b{i}x\n\n--b{i}x\n"))
            .collect();
        nested.push_str("Content-Type: text/html\n\n<a href='https://a.de/1'>Koch gesucht</a>");
        assert!(parse(nested.as_bytes()).is_empty());
        for broken in [
            &b""[..],
            b"=",
            b"\n\n\n",
            b"Content-Type: multipart/x\n\n--",
            &[0xff; 99],
        ] {
            assert!(parse(broken).is_empty());
        }
        assert_eq!(quoted(b"a=3D=\r\nb=\nc=ZZ="), b"a=bc=ZZ=");

        let file = tempfile::NamedTempFile::new().unwrap();
        std::fs::write(file.path(), mail).unwrap();
        assert_eq!(read(file.path()).unwrap().len(), 1);
        std::fs::write(file.path(), "Kein Link").unwrap();
        assert!(read(file.path()).unwrap_err().to_string().contains(".eml"));
    }
}
