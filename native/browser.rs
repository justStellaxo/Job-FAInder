//! One visible browser for one approved posting. The caller owns authorization,
//! source/posting matching and the persistent reservation against retries.
mod cdp;
mod form;

use anyhow::{Result, anyhow};
use serde_json::{Value, json};
use std::{
    fs::File,
    io::Read,
    path::Path,
    sync::Mutex,
    thread::sleep,
    time::{Duration, Instant},
};

#[derive(Clone, Default)]
pub struct Contact {
    pub expected_title: String,
    pub first: String,
    pub last: String,
    pub email: String,
    pub phone: String,
}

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

pub fn supported(url: &str) -> bool {
    application_url(url).is_some()
}

pub fn installed() -> bool {
    cdp::executable().is_ok()
}

pub const PROFILE: &str = cdp::PROFILE;

/// Deletes browser profiles and CV copies left behind when the app ended before the browser.
pub fn cleanup() {
    cdp::cleanup();
}

const LIMIT: u64 = 10 * 1024 * 1024;
const MANUAL: &str = "Kein automatischer Klick. Bitte im Browser manuell prüfen. Bei möglichem Versand nicht erneut absenden.";
const FILLED: &str =
    "Kontaktdaten und Lebenslauf eingefügt. Bitte im Browser prüfen und selbst absenden.";
const UNCLEAR: &str = "Versand unklar. Bitte den Eingang direkt prüfen und nicht erneut absenden.";
const CONFIRMED: &str = "Das Formular hat den Eingang der Bewerbung bestätigt.";

struct Resume {
    bytes: Vec<u8>,
    name: &'static str,
    mime: &'static str,
}

fn resume(path: &Path) -> Result<Resume> {
    let invalid = || anyhow!("Bitte eine lesbare PDF- oder DOCX-Datei bis 10 MiB wählen.");
    let file = File::open(path).map_err(|_| invalid())?;
    let meta = file.metadata().map_err(|_| invalid())?;
    if !meta.is_file() || meta.len() > LIMIT {
        return Err(invalid());
    }
    let mut bytes = Vec::new();
    file.take(LIMIT + 1)
        .read_to_end(&mut bytes)
        .map_err(|_| invalid())?;
    if bytes.len() as u64 != meta.len() {
        return Err(invalid());
    }
    let ext = path
        .extension()
        .and_then(|s| s.to_str())
        .ok_or_else(invalid)?;
    let (name, mime) = if ext.eq_ignore_ascii_case("pdf") && bytes.starts_with(b"%PDF-") {
        ("resume.pdf", "application/pdf")
    } else if ext.eq_ignore_ascii_case("docx") && bytes.starts_with(b"PK\x03\x04") {
        (
            "resume.docx",
            "application/vnd.openxmlformats-officedocument.wordprocessingml.document",
        )
    } else {
        return Err(invalid());
    };
    Ok(Resume { bytes, name, mime })
}

/// Blocking: run on a worker thread. Never include protocol errors, paths,
/// page text, or URL parameters in the status returned to the UI.
pub fn assist(url: &str, contact: &Contact, cv: &Path, send: bool) -> Result<String> {
    static ACTIVE: Mutex<()> = Mutex::new(());
    let _guard = ACTIVE
        .try_lock()
        .map_err(|_| anyhow!("Eine Formularassistenz ist bereits aktiv."))?;
    let target = application_url(url)
        .ok_or_else(|| anyhow!("Nur direkte unterstützte Stellenlinks sind zulässig."))?;
    let cv = resume(cv)?;
    let mut page = cdp::Page::launch().map_err(|_| {
        anyhow!("Chrome/Chromium konnte nicht isoliert gestartet werden. Bitte manuell bewerben.")
    })?;
    let result = drive(&mut page, &target, contact, &cv, send);
    Ok(result.to_owned())
}

fn drive(
    page: &mut cdp::Page,
    target: &str,
    contact: &Contact,
    cv: &Resume,
    send: bool,
) -> &'static str {
    match prepare(page, target, contact, cv) {
        Ok(Preparation::Filled) if send => (),
        Ok(Preparation::Filled) => return FILLED,
        Ok(Preparation::Unclear) => return UNCLEAR,
        Ok(Preparation::Manual) | Err(_) => return MANUAL,
    }
    // From here on even a transport error could mean the click happened.
    // No retry, including after navigation, timeout or a lost reply.
    match page.step("submit", Value::Null).as_deref() {
        Ok("manual") => return MANUAL,
        Ok("clicked") => (),
        _ => return UNCLEAR,
    }
    let until = Instant::now() + Duration::from_secs(8);
    while Instant::now() < until {
        match page.step("receipt", Value::Null).as_deref() {
            Ok("confirmed") => return CONFIRMED,
            Ok("wait") => sleep(Duration::from_millis(250)),
            _ => break,
        }
    }
    UNCLEAR
}

#[derive(Debug, PartialEq)]
enum Preparation {
    Manual,
    Filled,
    Unclear,
}

fn prepare(
    page: &mut cdp::Page,
    target: &str,
    contact: &Contact,
    cv: &Resume,
) -> Result<Preparation> {
    page.navigate(target)?;
    let until = Instant::now() + Duration::from_secs(10);
    loop {
        match page.step("inspect", Value::Null)?.as_str() {
            "ready" => break,
            "wait" if Instant::now() < until => sleep(Duration::from_millis(200)),
            "unclear" => return Ok(Preparation::Unclear),
            _ => return Ok(Preparation::Manual),
        }
    }
    // Transport each byte as one JS code unit. No local path, file permission
    // or original filename is given to the browser or the web page.
    let data: String = cv.bytes.iter().copied().map(char::from).collect();
    let args = json!({
        "title":contact.expected_title,
        "first":contact.first.trim(), "last":contact.last.trim(),
        "email":contact.email.trim(), "phone":contact.phone.trim(),
        "name":cv.name, "mime":cv.mime, "data":data
    });
    match page.step("fill", args)?.as_str() {
        "filled" => (),
        "unclear" => return Ok(Preparation::Unclear),
        _ => return Ok(Preparation::Manual),
    }
    sleep(Duration::from_millis(850));
    Ok(match page.step("check", Value::Null)?.as_str() {
        "filled" => Preparation::Filled,
        "unclear" => Preparation::Unclear,
        _ => Preparation::Manual,
    })
}

#[cfg(test)]
mod tests;
