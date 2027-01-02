//! One visible browser for one approved posting. The caller owns authorization,
//! source/posting matching and the persistent reservation against retries.
mod cdp;
mod form;

use crate::model::{Contact, Entry, Job, Source, web_url};
use anyhow::{Result, anyhow, ensure};
use serde::Deserialize;
use serde_json::{Value, json};
use std::{
    sync::Mutex,
    thread::sleep,
    time::{Duration, Instant},
};

fn uuid(id: &str) -> bool {
    id.len() == 36
        && id.bytes().enumerate().all(|(i, b)| match i {
            8 | 13 | 18 | 23 => b == b'-',
            _ => b.is_ascii_hexdigit(),
        })
}

fn application_url(raw: &str) -> Option<String> {
    // Reject ambiguous authority, escape and dot-segment spellings *before*
    // the URL parser can turn them into an apparently eligible posting.
    if raw.chars().any(|c| c.is_control() || c.is_whitespace()) {
        return None;
    }
    let direct = raw.split(['?', '#']).next()?.strip_prefix("https://")?;
    let (host, path) = direct.split_once('/')?;
    let parsed = url::Url::parse(raw).ok()?;
    if parsed.host_str()? != host {
        return None;
    }
    let path = path.strip_suffix('/').unwrap_or(path);
    let parts: Vec<_> = path.split('/').collect();
    let tenant = parts.first()?;
    if !(1..=50).contains(&tenant.len())
        || !tenant.as_bytes()[0].is_ascii_alphanumeric()
        || !tenant
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
    {
        return None;
    }
    match (host, parts.as_slice()) {
        (
            "job-boards.greenhouse.io" | "boards.greenhouse.io" | "job-boards.eu.greenhouse.io",
            [_, "jobs", id],
        ) if !id.is_empty() && id.bytes().all(|b| b.is_ascii_digit()) => {
            Some(format!("https://{host}/{path}"))
        }
        ("jobs.lever.co" | "jobs.eu.lever.co", [_, id] | [_, id, "apply"]) if uuid(id) => {
            Some(format!("https://{host}/{tenant}/{id}/apply"))
        }
        ("jobs.ashbyhq.com", [_, id] | [_, id, "application"]) if uuid(id) => {
            Some(format!("https://{host}/{tenant}/{id}/application"))
        }
        _ => None,
    }
}

/// A form on a supported host. Built only from checked parts.
#[derive(Clone, Debug, PartialEq)]
pub struct Target {
    posting: String,
    form: String,
    submits: bool,
}

impl Target {
    /// The address of the posting itself.
    pub fn posting(url: &str) -> Option<Self> {
        let form = application_url(url)?;
        Some(Self {
            posting: form.clone(),
            form,
            submits: true,
        })
    }

    /// The hosted form of a posting that is shown on the employer's own page. The app has not
    /// seen that page, so this form is only ever filled in.
    pub fn greenhouse(board: &str, id: &str) -> Option<Self> {
        let host = "https://job-boards.greenhouse.io";
        let posting = format!("{host}/{board}/jobs/{id}");
        application_url(&posting).filter(|url| *url == posting)?;
        Some(Self {
            posting,
            form: format!("{host}/embed/job_app?for={board}&token={id}"),
            submits: false,
        })
    }

    /// The actual destination can differ from the shared posting address.
    pub fn form_url(&self) -> &str {
        &self.form
    }

    /// Identifies the posting for the lock and for display.
    pub fn address(&self) -> &str {
        &self.posting
    }

    /// Whether submitting may be offered at all.
    pub fn submits(&self) -> bool {
        self.submits
    }

    pub fn belongs(&self, provider: &str, board: &str, id: &str) -> bool {
        let mut parts = self.posting.trim_start_matches("https://").split('/');
        let host = parts.next().unwrap_or_default();
        let hosted = match provider {
            "Greenhouse" => host.ends_with("greenhouse.io"),
            "Lever" => host == "jobs.lever.co",
            "Lever EU" => host == "jobs.eu.lever.co",
            "Ashby" => host == "jobs.ashbyhq.com",
            _ => false,
        };
        hosted
            && parts.next().is_some_and(|s| s.eq_ignore_ascii_case(board))
            && parts
                .find(|s| *s != "jobs")
                .is_some_and(|s| s.eq_ignore_ascii_case(id))
    }
}

pub(crate) fn posting_target(board: &Source, job: &Job) -> Option<Target> {
    let prefix = format!("{}:{}:", board.name, board.board);
    let posting = job
        .id
        .get(..prefix.len())
        .filter(|s| s.eq_ignore_ascii_case(&prefix))
        .map(|_| &job.id[prefix.len()..])?;
    Target::posting(&job.url)
        .filter(|t| t.belongs(&board.name, &board.board, posting))
        .or_else(|| {
            // Employers often link to their own page, the form is hosted all the same.
            let known = web_url(&job.url)?.host_str()?.ends_with("greenhouse.io");
            (board.name == "Greenhouse" && !known)
                .then(|| Target::greenhouse(&board.board, posting))?
        })
}

/// Older workspaces stored the original posting but no separate form address.
/// In that case recover the target from that snapshot, not from a newer listing.
pub(crate) fn reserved_address(e: &Entry) -> Option<String> {
    if !e.form_address.is_empty() {
        return Some(e.form_address.clone());
    }
    let old = e.applied_job.as_ref()?;
    posting_target(e.board.as_ref()?, old).map(|t| t.address().to_owned())
}

pub fn installed() -> bool {
    cdp::executable().is_ok()
}

/// Deletes browser profiles and CV copies left behind when the app ended before the browser.
pub fn cleanup() {
    cdp::cleanup();
}

const LIMIT: usize = 10 * 1024 * 1024;
const MANUAL: &str = "Nichts ausgefüllt: Formular nicht erkannt, Anmeldung nötig oder Seite nicht erreichbar. Bitte im Browser selbst bewerben.";
const FILLED: &str = "Bekannte Felder ausgefüllt, nichts abgesendet. Bitte im Browser prüfen, ergänzen und selbst absenden.";
const UNSENT: &str = "Ausgefüllt, aber nicht abgesendet: Das Formular enthält weitere Fragen oder weicht vom erwarteten Aufbau ab. Bitte im Browser prüfen und selbst absenden.";
const CHANGED_TITLE: &str = "Der Stellentitel hat sich geändert. Daten können bereits übertragen sein. Bitte nicht absenden. Prüfe Stelle und Eingang im Browser und im Postfach.";
const UNCLEAR: &str = "Versand unklar. Bitte den Eingang direkt prüfen und nicht erneut absenden.";
const CONFIRMED: &str = "Das Formular hat den Eingang der Bewerbung bestätigt.";

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Stage {
    /// No personal data reached the page.
    Nothing,
    /// Data is in the form, the app did not submit it.
    Filled,
    Unclear,
    Confirmed,
}

#[derive(Clone, Debug)]
pub struct Outcome {
    pub stage: Stage,
    pub text: String,
    /// Names of the fields the app filled in.
    pub filled: Vec<String>,
    /// Required questions and checks that are left to the user, as labelled by the page.
    pub open: Vec<String>,
}

impl Outcome {
    /// Only a confirmed click warrants checking for a receipt. A lost reply
    /// leaves the attempt locked and retains the fields already reported by fill.
    pub(crate) fn check_submit_reply(&mut self, reply: Option<&str>) -> bool {
        if reply == Some("manual") {
            return false;
        }
        let warning = if reply == Some("titleChanged") {
            CHANGED_TITLE
        } else {
            UNCLEAR
        };
        (self.stage, self.text) = (Stage::Unclear, warning.into());
        reply == Some("clicked")
    }

    fn new(stage: Stage, text: &str) -> Self {
        Self {
            stage,
            text: text.into(),
            filled: Vec::new(),
            open: Vec::new(),
        }
    }

    pub fn nothing(text: String) -> Self {
        Self::new(Stage::Nothing, &text)
    }
}

/// The file handed to the form, unchanged and under the name the employer will see.
pub struct Document {
    name: String,
    mime: &'static str,
    bytes: Vec<u8>,
}

impl Document {
    pub fn file(&self) -> (&str, &[u8]) {
        (&self.name, &self.bytes)
    }

    pub fn new(name: &str, bytes: Vec<u8>) -> Result<Self> {
        let (ext, mime) = if bytes.starts_with(b"%PDF-") {
            (".pdf", "application/pdf")
        } else if bytes.starts_with(b"PK\x03\x04") {
            (
                ".docx",
                "application/vnd.openxmlformats-officedocument.wordprocessingml.document",
            )
        } else {
            ("", "")
        };
        // Only the name: folders on this computer are nobody's business.
        let name: String = name
            .rsplit(['/', '\\'])
            .next()
            .unwrap_or_default()
            .chars()
            .filter(|c| !c.is_control())
            .collect();
        ensure!(
            !ext.is_empty() && name.to_lowercase().ends_with(ext) && bytes.len() <= LIMIT,
            tr!(
                "The form requires a PDF or DOCX up to 10 MiB.",
                "Für das Formular ist eine PDF- oder DOCX-Datei bis 10 MiB nötig."
            )
        );
        Ok(Self { name, mime, bytes })
    }
}

/// Blocking: run on a worker thread. An error means that no form was opened. Never include
/// protocol errors, paths, form values or URL parameters in the result; the only page text
/// are the labels of open questions.
pub fn assist(
    target: &Target,
    title: &str,
    company: &str,
    contact: &Contact,
    cv: &Document,
    send: bool,
) -> Result<Outcome> {
    static ACTIVE: Mutex<()> = Mutex::new(());
    let _guard = ACTIVE.try_lock().map_err(|_| {
        anyhow!(tr!(
            "A form assistant is already active.",
            "Eine Formularassistenz ist bereits aktiv."
        ))
    })?;
    ensure!(
        !title.trim().is_empty(),
        tr!(
            "No job title to compare. Apply manually in your browser.",
            "Kein Stellentitel zum Vergleichen. Bitte selbst im Browser bewerben."
        )
    );
    let mut page = cdp::Page::for_posting(title).map_err(|_| {
        anyhow!(tr!(
            "Could not start Chrome or Chromium in isolation. Apply manually.",
            "Chrome/Chromium konnte nicht isoliert gestartet werden. Bitte manuell bewerben."
        ))
    })?;
    let args = arguments(title, company, contact, cv);
    Ok(drive(
        &mut page,
        target.form_url(),
        args,
        send && target.submits,
    ))
}

fn arguments(title: &str, company: &str, contact: &Contact, cv: &Document) -> Value {
    // Transport each byte as one JS code unit. No local path or file permission
    // is given to the browser or the web page.
    let data: String = cv.bytes.iter().copied().map(char::from).collect();
    json!({
        "title":title, "company":company,
        "first":contact.first.trim(), "last":contact.last.trim(),
        "email":contact.email.trim(), "phone":contact.phone.trim(),
        "name":cv.name, "mime":cv.mime, "data":data
    })
}

fn drive(page: &mut cdp::Page, url: &str, args: Value, send: bool) -> Outcome {
    match find_form(page, url).as_deref() {
        Ok("ready") => (),
        Ok("title") => {
            return Outcome::new(
                Stage::Nothing,
                "Nichts ausgefüllt. Der Stellentitel fehlt, ist uneindeutig oder weicht ab. Bitte Stelle und Firma im Browser prüfen.",
            );
        }
        Ok("unclear") => return Outcome::new(Stage::Unclear, UNCLEAR),
        _ => return Outcome::new(Stage::Nothing, MANUAL),
    }
    // From here on the page may hold personal data, so a lost reply is unclear.
    let Ok(entered) = fill(page, args) else {
        return Outcome::new(Stage::Unclear, UNCLEAR);
    };
    let (complete, mut outcome) = match entered {
        Entered::Nothing => return Outcome::new(Stage::Nothing, MANUAL),
        Entered::TitleChanged => return Outcome::new(Stage::Unclear, CHANGED_TITLE),
        Entered::Unclear => return Outcome::new(Stage::Unclear, UNCLEAR),
        Entered::Known(report) => (
            report.ready_to_submit(),
            Outcome {
                filled: labels(report.filled),
                open: labels(report.open),
                ..Outcome::new(Stage::Filled, if send { UNSENT } else { FILLED })
            },
        ),
    };
    if !send || !complete {
        return outcome;
    }
    // From here on even a transport error could mean the click happened.
    // No retry, including after navigation, timeout or a lost reply.
    if !outcome.check_submit_reply(page.step("submit", Value::Null).as_deref().ok()) {
        return outcome;
    }
    let until = Instant::now() + Duration::from_secs(8);
    while Instant::now() < until {
        match page.step("receipt", Value::Null).as_deref() {
            Ok("confirmed") => {
                // Wait for a possible navigation or an additional verification step.
                // Both checks must see an unambiguous receipt in the same document.
                sleep(Duration::from_millis(350));
                if page
                    .step("receipt", Value::Null)
                    .as_deref()
                    .is_ok_and(|s| s == "confirmed")
                {
                    (outcome.stage, outcome.text) = (Stage::Confirmed, CONFIRMED.into());
                }
                break;
            }
            Ok("wait") => sleep(Duration::from_millis(250)),
            _ => break,
        }
    }
    outcome
}

/// "ready", "manual" or "unclear". Nothing personal is in the page yet.
fn find_form(page: &mut cdp::Page, url: &str) -> Result<String> {
    page.navigate(url)?;
    let until = Instant::now() + Duration::from_secs(10);
    loop {
        let state = page.step("inspect", Value::Null)?;
        if state != "wait" {
            return Ok(state);
        }
        if Instant::now() > until {
            return Ok("manual".into());
        }
        sleep(Duration::from_millis(200));
    }
}

#[derive(Debug, Default, Deserialize)]
struct Report {
    /// Only the known fields exist and all of them hold the given values.
    complete: bool,
    filled: Vec<String>,
    open: Vec<String>,
}

impl Report {
    fn ready_to_submit(&self) -> bool {
        self.complete && self.open.is_empty()
    }
}

enum Entered {
    Nothing,
    TitleChanged,
    Unclear,
    Known(Report),
}

fn fill(page: &mut cdp::Page, args: Value) -> Result<Entered> {
    match page.step("fill", args)?.as_str() {
        "filled" => (),
        "titleChanged" => return Ok(Entered::TitleChanged),
        "manual" => return Ok(Entered::Nothing),
        _ => return Ok(Entered::Unclear),
    }
    // Pages may check or reset the values.
    sleep(Duration::from_millis(850));
    Ok(match page.step("report", Value::Null)?.as_str() {
        "titleChanged" => Entered::TitleChanged,
        "unclear" => Entered::Unclear,
        text => Entered::Known(serde_json::from_str(text)?),
    })
}

/// Page text: bounded and without control characters.
fn labels(list: Vec<String>) -> Vec<String> {
    list.into_iter()
        .take(30)
        .map(|s| s.chars().filter(|c| !c.is_control()).take(160).collect())
        .collect()
}

#[cfg(test)]
mod tests;
