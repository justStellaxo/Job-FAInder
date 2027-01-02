//! Read-only classification and application matching for a local `.eml` folder.
//! Attachments are never executed or parsed as mail text, and remote content is never fetched.

use super::Lead;
use crate::model::{Entry, Workspace, application_status, fold, web_url};
use anyhow::{Context, Result, ensure};
use scraper::{Html, Selector};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::{BTreeSet, HashSet};
use std::fs::{self, File};
use std::io::Read;
use std::path::{Path, PathBuf};

const MAX_FILE: u64 = super::MAX_FILE;
const MAX_TOTAL_BYTES: u64 = 100_000_000;
const MAX_FILES: usize = 2_000;
const MAX_DIR_DEPTH: usize = 4;
const MAX_BODY_CHARS: usize = 16_384;
const MAX_SUBJECT_CHARS: usize = 300;
const MAX_URLS: usize = 64;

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
    "nv",
    "ohg",
    "oy",
    "plc",
    "sa",
    "sarl",
    "se",
    "srl",
    "ug",
];

const GENERIC_EMPLOYER_WORDS: &[&str] = &[
    "admin",
    "arbeitgeber",
    "bewerbung",
    "career",
    "careers",
    "company",
    "contact",
    "firma",
    "hr",
    "info",
    "job",
    "jobs",
    "karriere",
    "kontakt",
    "mail",
    "noreply",
    "office",
    "personal",
    "recruiting",
    "service",
    "support",
    "team",
];

/// Freemailers, shared job portals and ATS platforms cannot identify one
/// employer by domain alone.
const SHARED_DOMAINS: &[&str] = &[
    "adzuna.com",
    "adzuna.de",
    "aol.com",
    "arbeitsagentur.de",
    "ashbyhq.com",
    "bamboohr.com",
    "breezy.hr",
    "d-vinci.de",
    "dvinci-hr.com",
    "freenet.de",
    "glassdoor.com",
    "glassdoor.de",
    "gmail.com",
    "gmx.at",
    "gmx.ch",
    "gmx.de",
    "gmx.net",
    "googlemail.com",
    "greenhouse.io",
    "hellowork.com",
    "hotmail.com",
    "hotmail.de",
    "icims.com",
    "icloud.com",
    "indeed.com",
    "indeed.de",
    "instaffo.com",
    "jazz.co",
    "jobteaser.com",
    "jobteaser.net",
    "jobvite.com",
    "join.com",
    "kimeta.de",
    "lesjeudis.com",
    "lever.co",
    "linkedin.com",
    "live.com",
    "live.de",
    "mailbox.org",
    "me.com",
    "monster.com",
    "monster.de",
    "myworkdayjobs.com",
    "onlyfy.jobs",
    "outlook.com",
    "outlook.de",
    "peeljobs.com",
    "personio.com",
    "personio.de",
    "personio.jobs",
    "posteo.de",
    "prescreen.io",
    "proton.me",
    "protonmail.com",
    "recruitee.com",
    "smartrecruiters.com",
    "softgarden.de",
    "softgarden.io",
    "stellenanzeigen.de",
    "stepstone.de",
    "successfactors.com",
    "successfactors.eu",
    "t-online.de",
    "taleo.net",
    "teamtailor.com",
    "web.de",
    "welcometothejungle.com",
    "workable.com",
    "workday.com",
    "xing.com",
    "yahoo.com",
    "yahoo.de",
    "yandex.com",
    "zoho.com",
];

const JOB_PORTAL_DOMAINS: &[&str] = &[
    "adzuna.com",
    "adzuna.de",
    "arbeitsagentur.de",
    "get-in-it.de",
    "glassdoor.com",
    "glassdoor.de",
    "hellowork.com",
    "honeypot.io",
    "indeed.com",
    "indeed.de",
    "instaffo.com",
    "jobs.ch",
    "jobteaser.com",
    "jobteaser.net",
    "jobware.de",
    "join.com",
    "karriere.at",
    "kimeta.de",
    "lesjeudis.com",
    "linkedin.com",
    "monster.com",
    "monster.de",
    "peeljobs.com",
    "stellenanzeigen.de",
    "stepstone.de",
    "wearedevelopers.com",
    "welcometothejungle.com",
    "xing.com",
];

const MAIL_SUBDOMAINS: &[&str] = &[
    "apply",
    "bewerbung",
    "bewerbungen",
    "career",
    "careers",
    "hr",
    "job",
    "jobs",
    "karriere",
    "mail",
    "recruiting",
    "talent",
    "www",
];

const RESERVED_BASES: &[&str] = &["example.com", "example.net", "example.org"];

const TITLE_FILLERS: &[&str] = &[
    "am", "and", "at", "bei", "das", "der", "die", "for", "fur", "im", "in", "mit", "the", "und",
];

const SHORT_ROLES: &[&str] = &[
    "cdo", "ceo", "cfo", "cio", "cmo", "coo", "cpo", "cso", "cto", "cxo",
];

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub enum Kind {
    Invitation,
    Rejection,
    Alert,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Message {
    pub id: String,
    pub kind: Kind,
    pub subject: String,
    pub leads: Vec<Lead>,
    /// Sender domain as stated in the mail, matching `Lead::sender`.
    pub sender: String,
    from_address: String,
    reply_to_address: String,
    from_name: String,
    body_folded: String,
    urls: Vec<String>,
}

#[derive(Clone, Copy)]
struct Limits {
    max_file: u64,
    max_total_bytes: u64,
    max_files: usize,
    max_depth: usize,
}

impl Default for Limits {
    fn default() -> Self {
        Self {
            max_file: MAX_FILE,
            max_total_bytes: MAX_TOTAL_BYTES,
            max_files: MAX_FILES,
            max_depth: MAX_DIR_DEPTH,
        }
    }
}

/// Scans a local folder of `.eml` files read-only, skipping previously seen IDs,
/// duplicates within the same scan, non-`.eml` files, symlinks, defective files
/// and oversized messages.
pub fn scan(dir: &Path, seen: &BTreeSet<String>) -> Result<Vec<Message>> {
    scan_bounded(dir, seen, Limits::default())
}

fn scan_bounded(dir: &Path, seen: &BTreeSet<String>, limits: Limits) -> Result<Vec<Message>> {
    let meta =
        fs::symlink_metadata(dir).context(tr!("Cannot read folder.", "Ordner nicht lesbar."))?;
    ensure!(
        meta.is_dir(),
        tr!("Path is not a folder.", "Pfad ist kein Ordner.")
    );

    let max_entries = limits.max_files.saturating_mul(10).max(limits.max_files);
    let mut visited = 0;
    let mut paths = Vec::new();
    collect_eml_paths(dir, 0, &limits, max_entries, &mut visited, &mut paths)?;

    let mut local_seen = HashSet::new();
    let mut messages = Vec::new();
    let mut total_bytes: u64 = 0;

    for path in paths {
        let remaining = limits.max_total_bytes.saturating_sub(total_bytes);
        if remaining == 0 {
            break;
        }
        let Some((raw, charged)) = read_bounded_file(&path, limits.max_file, remaining) else {
            continue;
        };
        total_bytes = total_bytes.saturating_add(charged);
        let Some(message) = parse_message(&raw) else {
            continue;
        };
        if seen.contains(&message.id) || !local_seen.insert(message.id.clone()) {
            continue;
        }
        messages.push(message);
    }

    Ok(messages)
}

fn collect_eml_paths(
    dir: &Path,
    depth: usize,
    limits: &Limits,
    max_entries: usize,
    visited: &mut usize,
    out: &mut Vec<PathBuf>,
) -> Result<()> {
    let entries = fs::read_dir(dir).context(tr!("Cannot read folder.", "Ordner nicht lesbar."))?;
    let mut children: Vec<(PathBuf, fs::FileType)> = Vec::new();
    for entry in entries.flatten() {
        if *visited >= max_entries {
            break;
        }
        *visited += 1;
        let Ok(ft) = entry.file_type() else {
            continue;
        };
        if ft.is_symlink() {
            continue;
        }
        children.push((entry.path(), ft));
    }
    children.sort_by(|(a, _), (b, _)| a.cmp(b));

    for (path, ft) in children {
        if out.len() >= limits.max_files {
            break;
        }
        if ft.is_file() {
            let is_eml = path
                .extension()
                .and_then(|ext| ext.to_str())
                .is_some_and(|ext| ext.eq_ignore_ascii_case("eml"));
            if is_eml {
                out.push(path);
            }
        } else if ft.is_dir() && depth < limits.max_depth {
            // Unreadable subdirectories must not abort the remaining scan.
            let _ = collect_eml_paths(&path, depth + 1, limits, max_entries, visited, out);
        }
    }
    Ok(())
}

/// Reads a single regular file up to `min(max_file, remaining)` bytes without
/// following symlinks. Returns the buffer and the bytes charged to the budget.
fn read_bounded_file(path: &Path, max_file: u64, remaining: u64) -> Option<(Vec<u8>, u64)> {
    let meta = fs::symlink_metadata(path).ok()?;
    if !meta.file_type().is_file() {
        return None;
    }
    let cap = max_file.min(remaining);
    if meta.len() > cap {
        return None;
    }
    let file = File::open(path).ok()?;
    let mut buf = Vec::new();
    file.take(cap.saturating_add(1))
        .read_to_end(&mut buf)
        .ok()?;
    let len = buf.len() as u64;
    if len > cap {
        return None;
    }
    Some((buf, len))
}

fn parse_message(raw: &[u8]) -> Option<Message> {
    let (head, body) = super::split(raw);
    if !is_valid_header_block(raw, &head, body) {
        return None;
    }

    let raw_from = super::header(&head, "from");
    let raw_reply_to = super::header(&head, "reply-to");
    let raw_subject = super::header(&head, "subject");
    let raw_date = super::header(&head, "date");

    let (from_name, from_address) = parse_address(raw_from);
    let (_, reply_to_address) = parse_address(raw_reply_to);
    let sender = email_domain(&from_address)
        .or_else(|| email_domain(&reply_to_address))
        .unwrap_or_else(|| "unbekannt".into());
    let subject: String = clean_header(&decode_header_words(raw_subject))
        .chars()
        .take(MAX_SUBJECT_CHARS)
        .collect();
    let date = chrono::DateTime::parse_from_rfc2822(raw_date.trim())
        .map(|d| d.date_naive().to_string())
        .unwrap_or_default();

    let mut plain_chunks = Vec::new();
    plain_parts(&head, body, 0, &mut plain_chunks);

    let mut html_pages = Vec::new();
    super::html(&head, body, 0, &mut html_pages);

    let mut urls = Vec::new();
    let mut seen_urls = HashSet::new();
    let mut body_text = String::new();

    for chunk in &plain_chunks {
        collect_plain_urls(chunk, &mut seen_urls, &mut urls);
        push_bounded(&mut body_text, chunk, MAX_BODY_CHARS);
    }
    for page in &html_pages {
        collect_html_urls(page, &mut seen_urls, &mut urls);
        let text = html_visible_text(page);
        push_bounded(&mut body_text, &text, MAX_BODY_CHARS);
    }

    let body_folded = fold(&body_text);
    let subject_words = words(&fold(&subject));
    let body_words = words(&body_folded);
    let from_words = words(&fold(&from_name));

    let parsed_leads = super::parse(raw);
    let kind = classify(
        &subject_words,
        &body_words,
        &from_words,
        &from_address,
        &sender,
        &parsed_leads,
    )?;

    let leads = if kind == Kind::Alert {
        parsed_leads
    } else {
        Vec::new()
    };

    let id = stable_id(&head, &from_address, &date, &subject, body);

    Some(Message {
        id,
        kind,
        subject,
        leads,
        sender,
        from_address,
        reply_to_address,
        from_name,
        body_folded,
        urls,
    })
}

fn is_valid_header_block(raw: &[u8], head: &[String], body: &[u8]) -> bool {
    if raw.is_empty() || head.is_empty() {
        return false;
    }
    let header_len = raw.len().saturating_sub(body.len());
    if raw[..header_len]
        .iter()
        .any(|&b| b == 0 || (b < 0x20 && !matches!(b, b'\t' | b'\r' | b'\n')) || b == 0x7f)
    {
        return false;
    }
    for (idx, line) in head.iter().enumerate() {
        if idx == 0 && line.starts_with("From ") {
            continue;
        }
        let Some((name, _)) = line.split_once(':') else {
            return false;
        };
        let name = name.trim();
        if name.is_empty() || !name.bytes().all(|b| (33..=126).contains(&b) && b != b':') {
            return false;
        }
    }
    ["from", "subject", "content-type", "date", "message-id"]
        .iter()
        .any(|name| !super::header(head, name).is_empty())
}

fn stable_id(
    head: &[String],
    from_address: &str,
    date: &str,
    subject: &str,
    body: &[u8],
) -> String {
    let mut digest = Sha256::new();
    let msg_id = super::header(head, "message-id")
        .trim()
        .trim_matches(|c: char| c.is_whitespace() || matches!(c, '<' | '>'))
        .to_ascii_lowercase();
    if msg_id.len() >= 3 && !msg_id.chars().any(char::is_whitespace) {
        digest.update(b"mid\0");
        digest.update(msg_id.as_bytes());
    } else {
        digest.update(b"eml\0");
        for field in [from_address.as_bytes(), date.as_bytes(), subject.as_bytes()] {
            digest.update((field.len() as u64).to_le_bytes());
            digest.update(field);
        }
        // Normalize CRLF vs LF so identical mails hash identically across platforms.
        for chunk in body.split(|&b| b == b'\r') {
            digest.update(chunk);
        }
    }
    format!("{:x}", digest.finalize())
}

fn plain_parts(head: &[String], body: &[u8], depth: usize, out: &mut Vec<String>) {
    if super::header(head, "content-disposition")
        .split(';')
        .next()
        .is_some_and(|kind| kind.trim().eq_ignore_ascii_case("attachment"))
    {
        return;
    }
    let kind = super::header(head, "content-type");
    let lower = kind.to_ascii_lowercase();
    if lower.starts_with("multipart/") && depth < super::DEPTH {
        let Some(boundary) = super::parameter(kind, "boundary").filter(|b| !b.is_empty()) else {
            return;
        };
        for part in super::parts(body, &boundary) {
            let (part_head, part_body) = super::split(part);
            plain_parts(&part_head, part_body, depth + 1, out);
        }
    } else if lower.starts_with("text/plain")
        || (lower.is_empty() && (depth == 0 || !head.is_empty()))
    {
        let raw = match super::header(head, "content-transfer-encoding")
            .to_ascii_lowercase()
            .as_str()
        {
            "quoted-printable" => super::quoted(body),
            "base64" => super::base64(body),
            _ => body.to_vec(),
        };
        let charset = super::parameter(kind, "charset").unwrap_or_default();
        out.push(super::decode(&raw, &charset));
    }
}

fn html_visible_text(page: &str) -> String {
    let doc = Html::parse_document(page);
    let mut out = String::new();
    for node in doc.root_element().descendants() {
        if let Some(text) = node.value().as_text()
            && !node.ancestors().any(|ancestor| {
                ancestor.value().as_element().is_some_and(|el| {
                    matches!(
                        el.name(),
                        "script" | "style" | "template" | "noscript" | "head" | "title"
                    )
                })
            })
        {
            if !out.is_empty() {
                out.push(' ');
            }
            out.push_str(&text.text);
        }
    }
    out
}

fn collect_html_urls(page: &str, seen: &mut HashSet<String>, out: &mut Vec<String>) {
    if out.len() >= MAX_URLS {
        return;
    }
    let doc = Html::parse_document(page);
    let anchors = Selector::parse("a[href]").unwrap();
    for link in doc.select(&anchors) {
        if out.len() >= MAX_URLS {
            break;
        }
        if let Some(href) = link.attr("href")
            && let Some(url) = super::tidy(href.trim())
            && seen.insert(url.clone())
        {
            out.push(url);
        }
    }
}

fn collect_plain_urls(text: &str, seen: &mut HashSet<String>, out: &mut Vec<String>) {
    for token in text.split_whitespace() {
        if out.len() >= MAX_URLS {
            break;
        }
        let trimmed = token.trim_matches(|c: char| {
            matches!(
                c,
                '<' | '>' | '(' | ')' | '[' | ']' | '"' | '\'' | ',' | '.' | ';' | ':' | '!' | '?'
            )
        });
        if (trimmed.starts_with("https://") || trimmed.starts_with("http://"))
            && let Some(url) = super::tidy(trimmed)
            && seen.insert(url.clone())
        {
            out.push(url);
        }
    }
}

fn push_bounded(target: &mut String, chunk: &str, max_chars: usize) {
    let used = target.chars().count();
    if used >= max_chars {
        return;
    }
    if !target.is_empty() {
        target.push(' ');
    }
    let remaining = max_chars.saturating_sub(target.chars().count());
    target.extend(chunk.chars().take(remaining));
}

fn decode_header_words(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    let mut rest = input;
    let mut last_encoded = false;
    while let Some(pos) = rest.find("=?") {
        let before = &rest[..pos];
        let tail = &rest[pos + 2..];
        if let Some((decoded, consumed)) = parse_encoded_word(tail) {
            if !(last_encoded && before.chars().all(|c| c == ' ' || c == '\t')) {
                out.push_str(before);
            }
            out.push_str(&decoded);
            rest = &tail[consumed..];
            last_encoded = true;
        } else {
            out.push_str(before);
            out.push_str("=?");
            rest = tail;
            last_encoded = false;
        }
    }
    out.push_str(rest);
    out
}

fn parse_encoded_word(tail: &str) -> Option<(String, usize)> {
    let q1 = tail.find('?')?;
    let raw_charset = &tail[..q1];
    if raw_charset.is_empty()
        || raw_charset
            .chars()
            .any(|c| c.is_whitespace() || c.is_control())
    {
        return None;
    }
    let charset = raw_charset.split('*').next().unwrap_or(raw_charset);
    let after_q1 = &tail[q1 + 1..];
    let q2 = after_q1.find('?')?;
    let encoding = &after_q1[..q2];
    if encoding.len() != 1 {
        return None;
    }
    let after_q2 = &after_q1[q2 + 1..];
    let end = after_q2.find("?=")?;
    let payload = &after_q2[..end];
    if payload
        .chars()
        .any(|c| c.is_whitespace() || c.is_control() || c == '?')
    {
        return None;
    }
    let raw = match encoding.as_bytes()[0] {
        b'B' | b'b' => super::base64(payload.as_bytes()),
        b'Q' | b'q' => {
            let spaced = payload.replace('_', " ");
            super::quoted(spaced.as_bytes())
        }
        _ => return None,
    };
    let consumed = q1 + 1 + q2 + 1 + end + 2;
    Some((super::decode(&raw, charset), consumed))
}

fn clean_header(text: &str) -> String {
    text.split(|c: char| c.is_control() || c.is_whitespace())
        .filter(|part| !part.is_empty())
        .collect::<Vec<_>>()
        .join(" ")
}

fn parse_address(raw: &str) -> (String, String) {
    if let Some(open) = raw.rfind('<')
        && let Some(rel_close) = raw[open + 1..].find('>')
        && let Some(addr) = valid_email(&raw[open + 1..open + 1 + rel_close])
    {
        let name = clean_header(&decode_header_words(&raw[..open]))
            .trim_matches(|c: char| matches!(c, '"' | '\'' | '(' | ')' | ' '))
            .to_owned();
        return (name, addr);
    }

    let decoded = decode_header_words(raw);
    let mut email = String::new();
    let mut name_parts = Vec::new();
    for token in decoded.split_whitespace() {
        if email.is_empty()
            && let Some(addr) = valid_email(token)
        {
            email = addr;
            continue;
        }
        let cleaned = token.trim_matches(|c: char| matches!(c, '"' | '\'' | '(' | ')' | ',' | ';'));
        if !cleaned.is_empty() {
            name_parts.push(cleaned);
        }
    }
    (clean_header(&name_parts.join(" ")), email)
}

fn valid_email(raw: &str) -> Option<String> {
    let addr = raw
        .trim()
        .trim_matches(|c: char| matches!(c, '<' | '>' | '"' | '\'' | '(' | ')' | ',' | ';'));
    let (user, host) = addr.split_once('@')?;
    let ok = !user.is_empty()
        && !host.is_empty()
        && addr.len() <= 254
        && user
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || "!#$%&'*+-/=?^_`{|}~.".contains(c))
        && host
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '.'))
        && host.contains('.')
        && !host.split('.').any(str::is_empty);
    ok.then(|| addr.to_ascii_lowercase())
}

fn email_domain(addr: &str) -> Option<String> {
    let (_, domain) = addr.rsplit_once('@')?;
    let clean: String = domain
        .chars()
        .take_while(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-'))
        .collect::<String>()
        .to_ascii_lowercase();
    (!clean.is_empty()).then_some(clean)
}

fn words(folded: &str) -> Vec<String> {
    folded
        .split(|c: char| !c.is_alphanumeric() && !matches!(c, '+' | '#'))
        .filter(|w| !w.is_empty())
        .map(str::to_owned)
        .collect()
}

fn contains_words(haystack: &[String], needle: &[String]) -> bool {
    !needle.is_empty()
        && haystack
            .windows(needle.len())
            .any(|window| window == needle)
}

fn has_phrase(haystack: &[String], phrase: &str) -> bool {
    let needle = words(&fold(phrase));
    contains_words(haystack, &needle)
}

fn has_any_phrase(haystack: &[String], phrases: &[&str]) -> bool {
    phrases.iter().any(|phrase| has_phrase(haystack, phrase))
}

fn has_unnegated_word(haystack: &[String], raw_word: &str) -> bool {
    let target = fold(raw_word);
    const NEGATIONS: &[&str] = &[
        "cannot", "kein", "keine", "keinen", "keiner", "keines", "leider", "nicht", "no", "not",
        "ohne", "unable", "without",
    ];
    for (idx, word) in haystack.iter().enumerate() {
        if *word != target {
            continue;
        }
        let start = idx.saturating_sub(4);
        if !haystack[start..idx]
            .iter()
            .any(|prev| NEGATIONS.contains(&prev.as_str()))
        {
            return true;
        }
    }
    false
}

fn classify(
    subject_words: &[String],
    body_words: &[String],
    from_words: &[String],
    from_address: &str,
    sender: &str,
    leads: &[Lead],
) -> Option<Kind> {
    if is_alert_subject(subject_words, leads) {
        return Some(Kind::Alert);
    }

    let mut all_words = Vec::with_capacity(subject_words.len() + body_words.len());
    all_words.extend_from_slice(subject_words);
    all_words.extend_from_slice(body_words);

    if is_rejection(subject_words, &all_words, from_words, from_address) {
        return Some(Kind::Rejection);
    }

    if is_invitation(subject_words, &all_words, from_words, from_address) {
        return Some(Kind::Invitation);
    }

    if !leads.is_empty() && has_alert_evidence(sender, from_address, from_words, &all_words, leads)
    {
        return Some(Kind::Alert);
    }

    None
}

fn is_alert_subject(subject_words: &[String], leads: &[Lead]) -> bool {
    const EXPLICIT: &[&str] = &[
        "daily job digest",
        "job alarm",
        "job alert",
        "job openings for you",
        "jobalarm",
        "jobalert",
        "jobempfehlung",
        "jobempfehlungen",
        "jobs matching",
        "matching jobs",
        "neue jobangebote",
        "neue jobs",
        "neue stellen",
        "neue stellenangebote",
        "new jobs for you",
        "passende jobangebote",
        "passende jobs",
        "passende stellen",
        "passende stellenangebote",
        "recommended jobs",
        "stellen alarm",
        "stellenalarm",
        "stellenempfehlung",
        "stellenempfehlungen",
        "weekly job digest",
    ];
    has_any_phrase(subject_words, EXPLICIT)
        || (has_phrase(subject_words, "suchauftrag")
            && (!leads.is_empty()
                || has_any_phrase(
                    subject_words,
                    &["ergebnisse", "jobs", "neue", "stellen", "treffer"],
                )))
}

fn has_job_context(all_words: &[String], from_words: &[String], from_address: &str) -> bool {
    const CONTEXT: &[&str] = &[
        "application",
        "assessment",
        "auswahl",
        "berufsweg",
        "bewerber",
        "bewerberin",
        "bewerbung",
        "bewerbungsgespräch",
        "bewerbungsprozess",
        "candidate",
        "careers",
        "einladung",
        "erstgespräch",
        "fachgespräch",
        "gespräch",
        "hr",
        "interview",
        "job",
        "kandidat",
        "kandidatin",
        "karriere",
        "kennenlernen",
        "kennenlerngespräch",
        "personal",
        "personalabteilung",
        "position",
        "probearbeit",
        "recruiting",
        "role",
        "stelle",
        "stellenanzeige",
        "stellenangebot",
        "talent",
        "telefoninterview",
        "termin",
        "unterlagen",
        "videointerview",
        "vorstellungsgespräch",
        "zusage",
    ];
    if has_any_phrase(all_words, CONTEXT) || has_any_phrase(from_words, CONTEXT) {
        return true;
    }
    let local = from_address.split('@').next().unwrap_or_default();
    [
        "bewerbung",
        "career",
        "hr",
        "job",
        "karriere",
        "personal",
        "recruit",
        "talent",
    ]
    .iter()
    .any(|kw| local.contains(kw))
}

fn is_rejection(
    subject_words: &[String],
    all_words: &[String],
    from_words: &[String],
    from_address: &str,
) -> bool {
    const STRONG: &[&str] = &[
        "absage auf deine bewerbung",
        "absage auf ihre bewerbung",
        "absage zu deiner bewerbung",
        "absage zu ihrer bewerbung",
        "anderweitig besetzt",
        "anderweitig entschieden",
        "anderweitig vergeben",
        "application declined",
        "application has not been successful",
        "application is unsuccessful",
        "application was not successful",
        "application was unsuccessful",
        "bewerbungsabsage",
        "cannot invite you",
        "cannot offer you",
        "chosen another candidate",
        "decided not to move forward",
        "decided not to proceed",
        "für andere bewerber entschieden",
        "für andere kandidaten entschieden",
        "für eine andere bewerberin entschieden",
        "für eine andere kandidatin entschieden",
        "für eine andere person entschieden",
        "für einen anderen bewerber entschieden",
        "für einen anderen kandidaten entschieden",
        "keine einladung",
        "keine positive nachricht",
        "keine positive rückmeldung",
        "keine zusage",
        "leider absagen",
        "leider eine absage",
        "leider keine zusage",
        "leider nicht berücksichtigt",
        "leider nicht berücksichtigen",
        "leider nicht einladen",
        "leider nicht gepasst",
        "leider nicht weiterberücksichtigen",
        "leider nicht zum zug",
        "moving forward with other candidates",
        "nicht berücksichtigen",
        "nicht für die engere auswahl",
        "nicht in die engere auswahl",
        "nicht weiter berücksichtigen",
        "nicht weiterberücksichtigen",
        "nicht zu einem gespräch einladen",
        "nicht zu einem interview einladen",
        "nicht zu einem kennenlerngespräch einladen",
        "nicht zu einem vorstellungsgespräch einladen",
        "nicht zum gespräch einladen",
        "nicht zum kennenlerngespräch einladen",
        "nicht zum vorstellungsgespräch einladen",
        "not be moving forward",
        "not be proceeding with your application",
        "not move forward",
        "not moving forward",
        "not proceed with your application",
        "position bereits besetzt",
        "position has been filled",
        "position wurde bereits besetzt",
        "pursuing other candidates",
        "regret to inform",
        "role has been filled",
        "selected another candidate",
        "stelle bereits besetzt",
        "stelle wurde bereits besetzt",
        "unable to invite you",
        "unable to offer you",
        "unable to progress",
    ];
    if has_any_phrase(all_words, STRONG) {
        return true;
    }
    if has_any_phrase(subject_words, &["absage", "rejection"]) {
        return true;
    }
    let job_ctx = has_job_context(all_words, from_words, from_address);
    if !job_ctx {
        return false;
    }
    if has_any_phrase(all_words, &["absage", "rejection"]) {
        return true;
    }
    if has_phrase(all_words, "bedauern")
        && has_any_phrase(
            all_words,
            &[
                "absage",
                "absagen",
                "anderweitig",
                "mitteilen",
                "nicht",
                "unterlagen",
            ],
        )
    {
        return true;
    }
    if has_phrase(all_words, "leider")
        && has_any_phrase(
            all_words,
            &[
                "abgesagt",
                "absagen",
                "anderweitig",
                "keinen erfolg",
                "nicht weiterkommen",
                "nicht weiterverfolgen",
            ],
        )
    {
        return true;
    }
    has_phrase(all_words, "unfortunately")
        && has_any_phrase(
            all_words,
            &[
                "another candidate",
                "cannot proceed",
                "not able to move forward",
                "not selected",
                "not shortlisted",
                "other candidates",
                "unsuccessful",
                "will not be",
            ],
        )
}

fn is_invitation(
    subject_words: &[String],
    all_words: &[String],
    from_words: &[String],
    from_address: &str,
) -> bool {
    const STRONG: &[&str] = &[
        "book an interview",
        "book your interview",
        "einladung zu einem gespräch",
        "einladung zu einem interview",
        "einladung zu einem kennenlerngespräch",
        "einladung zu einem vorstellungsgespräch",
        "einladung zum auswahlgespräch",
        "einladung zum bewerbungsgespräch",
        "einladung zum erstgespräch",
        "einladung zum fachgespräch",
        "einladung zum gespräch",
        "einladung zum interview",
        "einladung zum kennenlernen",
        "einladung zum kennenlerngespräch",
        "einladung zum telefoninterview",
        "einladung zum videointerview",
        "einladung zum vorstellungsgespräch",
        "first round interview",
        "gerne persönlich kennenlernen",
        "gesprächseinladung",
        "happy to invite you",
        "hiring manager interview",
        "interview invitation",
        "intervieweinladung",
        "introductory call",
        "invitation for an interview",
        "invitation to an interview",
        "invitation to interview",
        "invite you for an interview",
        "invite you to a call",
        "invite you to an interview",
        "invite you to an introductory",
        "invite you to interview",
        "laden dich gerne ein",
        "laden dich herzlich ein",
        "laden sie gerne ein",
        "laden sie herzlich ein",
        "möchten dich einladen",
        "möchten dich gerne einladen",
        "möchten dich gerne kennenlernen",
        "möchten sie einladen",
        "möchten sie gerne einladen",
        "möchten sie gerne kennenlernen",
        "next stage interview",
        "pleased to invite you",
        "schedule an interview",
        "schedule your interview",
        "scheduling an interview",
        "screening call",
        "technical interview",
        "termin für das gespräch",
        "termin für ein gespräch",
        "termin zum gespräch",
        "termin zum kennenlernen",
        "würden dich gerne einladen",
        "würden dich gerne kennenlernen",
        "würden sie gerne einladen",
        "würden sie gerne kennenlernen",
        "zu einem gespräch einladen",
        "zu einem interview einladen",
        "zu einem kennenlerngespräch einladen",
        "zu einem vorstellungsgespräch einladen",
        "zum erstgespräch einladen",
        "zum gespräch einladen",
        "zum interview einladen",
        "zum kennenlerngespräch einladen",
        "zum vorstellungsgespräch einladen",
    ];
    if has_any_phrase(all_words, STRONG) {
        return true;
    }

    const INTERVIEW_WORDS: &[&str] = &[
        "auswahlgespräch",
        "bewerbungsgespräch",
        "erstgespräch",
        "kennenlerngespräch",
        "telefoninterview",
        "videointerview",
        "vorstellungsgespräch",
    ];
    if INTERVIEW_WORDS
        .iter()
        .any(|word| has_unnegated_word(all_words, word))
    {
        return true;
    }

    let job_ctx = has_job_context(all_words, from_words, from_address);
    if !job_ctx {
        return false;
    }

    if (has_unnegated_word(subject_words, "einladung")
        || has_unnegated_word(all_words, "einladung"))
        && has_any_phrase(
            all_words,
            &[
                "bewerbung",
                "call",
                "gespräch",
                "hr",
                "interview",
                "kennenlernen",
                "position",
                "recruiting",
                "stelle",
                "termin",
                "videoanruf",
                "videocall",
            ],
        )
    {
        return true;
    }

    if has_any_phrase(all_words, &["terminvorschlag", "terminvorschläge"])
        && has_any_phrase(all_words, &["gespräch", "interview", "kennenlernen"])
    {
        return true;
    }

    has_any_phrase(
        all_words,
        &[
            "excited to invite you",
            "gerne einladen",
            "herzlich einladen",
            "like to invite you",
            "would like to meet you",
            "would love to meet you",
        ],
    ) && has_any_phrase(
        all_words,
        &[
            "application",
            "bewerbung",
            "call",
            "chat",
            "conversation",
            "gespräch",
            "interview",
            "kennenlernen",
            "meet",
            "position",
            "role",
            "stelle",
            "termin",
        ],
    )
}

fn has_alert_evidence(
    sender: &str,
    from_address: &str,
    from_words: &[String],
    all_words: &[String],
    leads: &[Lead],
) -> bool {
    if is_job_portal_domain(sender) {
        return true;
    }
    let local = from_address.split('@').next().unwrap_or_default();
    if [
        "alert", "alerts", "career", "careers", "job", "jobs", "karriere", "stellen", "vacanc",
    ]
    .iter()
    .any(|kw| local.contains(kw))
    {
        return true;
    }
    const ALERT_PHRASES: &[&str] = &[
        "job alarm",
        "job alert",
        "job openings",
        "jobalarm",
        "jobalert",
        "jobangebote",
        "jobempfehlungen",
        "matching jobs",
        "neue jobs",
        "neue stellen",
        "new jobs",
        "passende jobs",
        "passende stellen",
        "recommended jobs",
        "stellenalarm",
        "stellenangebote",
        "stellenempfehlungen",
        "suchauftrag",
    ];
    if has_any_phrase(from_words, ALERT_PHRASES) || has_any_phrase(all_words, ALERT_PHRASES) {
        return true;
    }
    leads.iter().any(|lead| {
        let lower = lead.url.to_ascii_lowercase();
        [
            "/career/",
            "/careers/",
            "/job/",
            "/jobs/",
            "/karriere/",
            "/openings/",
            "/position/",
            "/stelle/",
            "/stellen/",
            "/stellenangebot",
            "/vacancies/",
            "/vacancy/",
            "/viewjob",
        ]
        .iter()
        .any(|seg| lower.contains(seg))
    })
}

fn is_job_portal_domain(domain: &str) -> bool {
    JOB_PORTAL_DOMAINS
        .iter()
        .any(|portal| domain == *portal || domain.ends_with(&format!(".{portal}")))
}

struct MatchInput<'a> {
    addresses: Vec<&'a str>,
    domains: Vec<String>,
    domain_stems: Vec<(Vec<String>, String)>,
    from_words: Vec<String>,
    subject_words: Vec<String>,
    body_words: Vec<String>,
    stripped_subject: String,
    urls: &'a [String],
}

struct CandidateScore {
    url_match: bool,
    email_match: bool,
    domain_match: bool,
    company_match: bool,
    employer_words: Vec<String>,
    title_in_subject: usize,
    title_in_body: usize,
    draft_subject_match: bool,
}

impl CandidateScore {
    fn has_identity(&self) -> bool {
        self.url_match || self.email_match || self.domain_match || self.company_match
    }
}

impl Message {
    /// Returns the matching application entry key in `Workspace` only when the
    /// match is unambiguous. Job alerts, non-application entries, unknown
    /// senders and ambiguous candidates always return `None`.
    pub fn matched(&self, w: &Workspace) -> Option<String> {
        if !matches!(self.kind, Kind::Invitation | Kind::Rejection) {
            return None;
        }
        let addresses: Vec<&str> = [self.from_address.as_str(), self.reply_to_address.as_str()]
            .into_iter()
            .filter(|addr| !addr.is_empty())
            .collect();
        let mut domains = Vec::new();
        for raw in addresses
            .iter()
            .filter_map(|addr| email_domain(addr))
            .chain(
                (!self.sender.is_empty() && self.sender != "unbekannt")
                    .then(|| self.sender.clone()),
            )
        {
            if let Some(domain) = matching_domain(&raw)
                && !domains.contains(&domain)
            {
                domains.push(domain);
            }
        }
        let domain_stems = domains
            .iter()
            .filter_map(|domain| domain_stem(domain))
            .collect();
        let input = MatchInput {
            addresses,
            domains,
            domain_stems,
            from_words: words(&fold(&self.from_name)),
            subject_words: words(&fold(&self.subject)),
            body_words: words(&self.body_folded),
            stripped_subject: strip_subject_prefixes(&self.subject),
            urls: &self.urls,
        };

        let mut candidates = Vec::new();
        for (key, entry) in &w.entries {
            if !application_status(&entry.status) {
                continue;
            }
            let score = evaluate_entry(entry, &input);
            if score.has_identity() {
                candidates.push((key.as_str(), score));
            }
        }

        resolve_candidates(&candidates)
    }
}

fn evaluate_entry(entry: &Entry, input: &MatchInput<'_>) -> CandidateScore {
    let mut entry_emails = Vec::new();
    for raw in [
        Some(entry.job.details.email.as_str()),
        entry
            .applied_job
            .as_ref()
            .map(|job| job.details.email.as_str()),
        entry.mail_draft.as_ref().map(|draft| draft.to.as_str()),
    ]
    .into_iter()
    .flatten()
    .chain(entry.people.iter().map(|person| person.email.as_str()))
    {
        let (_, addr) = parse_address(raw);
        if !addr.is_empty() && !entry_emails.contains(&addr) {
            entry_emails.push(addr);
        }
    }

    let email_match = entry_emails
        .iter()
        .any(|addr| input.addresses.iter().any(|msg_addr| msg_addr == addr));

    let mut entry_domains = Vec::new();
    for raw_domain in entry_emails
        .iter()
        .filter_map(|addr| email_domain(addr))
        .chain(
            [
                Some(entry.job.url.as_str()),
                entry.applied_job.as_ref().map(|job| job.url.as_str()),
                (!entry.form_address.is_empty()).then_some(entry.form_address.as_str()),
            ]
            .into_iter()
            .flatten()
            .filter_map(url_host),
        )
    {
        if let Some(domain) = matching_domain(&raw_domain)
            && !entry_domains.contains(&domain)
        {
            entry_domains.push(domain);
        }
    }

    let domain_match = entry_domains
        .iter()
        .any(|ed| input.domains.iter().any(|md| domains_match(ed, md)));

    let url_match = [
        Some(entry.job.url.as_str()),
        entry.applied_job.as_ref().map(|job| job.url.as_str()),
        (!entry.form_address.is_empty()).then_some(entry.form_address.as_str()),
    ]
    .into_iter()
    .flatten()
    .filter_map(specific_posting_url)
    .any(|posting_url| input.urls.iter().any(|msg_url| msg_url == &posting_url));

    let mut employers = Vec::new();
    for raw_employer in [
        entry.employer(),
        entry
            .applied_job
            .as_ref()
            .and_then(|job| job.employer_name(entry.board.as_ref())),
        (!entry.proof_company.trim().is_empty()).then_some(entry.proof_company.as_str()),
    ]
    .into_iter()
    .flatten()
    {
        if let Some(emp) = normalize_employer(raw_employer)
            && !employers.contains(&emp)
        {
            employers.push(emp);
        }
    }

    let company_match = employers.iter().any(|emp| {
        let compact = emp.concat();
        contains_words(&input.from_words, emp)
            || contains_words(&input.subject_words, emp)
            || contains_words(&input.body_words, emp)
            || input
                .domain_stems
                .iter()
                .any(|(stem_words, stem_compact)| *stem_words == *emp || *stem_compact == compact)
    });

    let employer_words = employers
        .into_iter()
        .max_by_key(Vec::len)
        .unwrap_or_default();

    let mut title_in_subject = 0;
    let mut title_in_body = 0;
    for raw_title in [
        Some(entry.job.title.as_str()),
        entry.applied_job.as_ref().map(|job| job.title.as_str()),
        (!entry.proof_title.trim().is_empty()).then_some(entry.proof_title.as_str()),
    ]
    .into_iter()
    .flatten()
    {
        if let Some(title) = normalize_title(raw_title) {
            if matches_title(&input.subject_words, &title) {
                title_in_subject = title_in_subject.max(title.len());
            }
            if matches_title(&input.body_words, &title) {
                title_in_body = title_in_body.max(title.len());
            }
        }
    }

    let draft_subject_match = entry
        .mail_draft
        .as_ref()
        .map(|draft| strip_subject_prefixes(&draft.subject))
        .filter(|draft_sub| draft_sub.len() >= 10 && words(draft_sub).len() >= 2)
        .is_some_and(|draft_sub| {
            !input.stripped_subject.is_empty()
                && (input.stripped_subject == draft_sub
                    || input.stripped_subject.contains(&draft_sub))
        });

    CandidateScore {
        url_match,
        email_match,
        domain_match,
        company_match,
        employer_words,
        title_in_subject,
        title_in_body,
        draft_subject_match,
    }
}

fn resolve_candidates(candidates: &[(&str, CandidateScore)]) -> Option<String> {
    if candidates.is_empty() {
        return None;
    }
    if candidates.len() == 1 {
        return Some(candidates[0].0.to_owned());
    }
    if let Some(key) = unique_where(candidates, |score| score.url_match) {
        return Some(key);
    }
    if let Some(key) = unique_max_by(candidates, |score| score.title_in_subject) {
        return Some(key);
    }
    if let Some(key) = unique_max_by(candidates, |score| score.title_in_body) {
        return Some(key);
    }
    if let Some(key) = unique_where(candidates, |score| score.draft_subject_match) {
        return Some(key);
    }

    // Two different employers may share a holding or ATS address; disambiguate
    // only when exactly one employer name matched and does not overlap another's.
    let company_hits: Vec<(&str, &CandidateScore)> = candidates
        .iter()
        .filter(|(_, score)| score.company_match && !score.employer_words.is_empty())
        .map(|(key, score)| (*key, score))
        .collect();
    if company_hits.len() == 1 {
        let (winner_key, winner) = company_hits[0];
        let overlaps_other = candidates.iter().any(|(key, other)| {
            *key != winner_key
                && !other.employer_words.is_empty()
                && (contains_words(&other.employer_words, &winner.employer_words)
                    || contains_words(&winner.employer_words, &other.employer_words))
        });
        if !overlaps_other {
            return Some(winner_key.to_owned());
        }
    }

    None
}

fn unique_where(
    candidates: &[(&str, CandidateScore)],
    pred: impl Fn(&CandidateScore) -> bool,
) -> Option<String> {
    let mut matched = None;
    for (key, score) in candidates {
        if pred(score) {
            if matched.is_some() {
                return None;
            }
            matched = Some(*key);
        }
    }
    matched.map(str::to_owned)
}

fn unique_max_by(
    candidates: &[(&str, CandidateScore)],
    rank: impl Fn(&CandidateScore) -> usize,
) -> Option<String> {
    let mut best = 0;
    let mut winner = None;
    let mut tied = false;
    for (key, score) in candidates {
        let value = rank(score);
        if value == 0 {
            continue;
        }
        if value > best {
            best = value;
            winner = Some(*key);
            tied = false;
        } else if value == best {
            tied = true;
        }
    }
    (!tied).then_some(winner).flatten().map(str::to_owned)
}

fn url_host(raw: &str) -> Option<String> {
    let url = web_url(raw.trim())?;
    Some(url.host_str()?.to_ascii_lowercase())
}

fn specific_posting_url(raw: &str) -> Option<String> {
    let tidied = super::tidy(raw.trim())?;
    let url = web_url(&tidied)?;
    let has_specific_path = url.path().trim_matches('/').len() >= 2
        || url.query().is_some()
        || url.fragment().is_some();
    has_specific_path.then_some(tidied)
}

fn matching_domain(raw: &str) -> Option<String> {
    let mut host = raw.trim().trim_matches('.').to_ascii_lowercase();
    if host.is_empty()
        || !host.contains('.')
        || host.split('.').any(str::is_empty)
        || !host
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '.'))
    {
        return None;
    }
    let is_shared = |domain: &str| {
        SHARED_DOMAINS
            .iter()
            .any(|shared| domain == *shared || domain.ends_with(&format!(".{shared}")))
    };
    if is_shared(&host) {
        return None;
    }
    while let Some((first, rest)) = host.split_once('.') {
        if MAIL_SUBDOMAINS.contains(&first)
            && rest.contains('.')
            && !RESERVED_BASES.contains(&rest)
            && !is_shared(rest)
        {
            host = rest.to_owned();
        } else {
            break;
        }
    }
    Some(host)
}

fn domains_match(a: &str, b: &str) -> bool {
    if a == b {
        return true;
    }
    if RESERVED_BASES.contains(&a) || RESERVED_BASES.contains(&b) {
        return false;
    }
    a.ends_with(&format!(".{b}")) || b.ends_with(&format!(".{a}"))
}

fn domain_stem(domain: &str) -> Option<(Vec<String>, String)> {
    let stem = domain.split('.').next()?;
    if stem == "example" {
        return None;
    }
    let stem_words = words(&fold(stem));
    let compact = stem_words.concat();
    (compact.chars().count() >= 3).then_some((stem_words, compact))
}

fn normalize_employer(raw: &str) -> Option<Vec<String>> {
    let mut tokens = words(&fold(raw));
    while let Some(last) = tokens.last() {
        if LEGAL_FORMS.contains(&last.as_str())
            || (last == "haftungsbeschrankt"
                && tokens.len() >= 2
                && tokens[tokens.len() - 2] == "ug")
        {
            tokens.pop();
            continue;
        }
        if last.len() != 1 {
            break;
        }
        let mut cut = tokens.len();
        let mut suffix = String::new();
        for (idx, part) in tokens.iter().enumerate().rev().take(5) {
            if part.len() != 1 {
                break;
            }
            suffix.insert_str(0, part);
            if LEGAL_FORMS.contains(&suffix.as_str()) {
                cut = idx;
            }
        }
        if cut == tokens.len() {
            break;
        }
        tokens.truncate(cut);
    }
    if tokens.is_empty() {
        return None;
    }
    let total_chars: usize = tokens.iter().map(|w| w.chars().count()).sum();
    if total_chars < 3 {
        return None;
    }
    if tokens.len() == 1 && GENERIC_EMPLOYER_WORDS.contains(&tokens[0].as_str()) {
        return None;
    }
    Some(tokens)
}

fn normalize_title(raw: &str) -> Option<Vec<String>> {
    let cleaned = strip_gender_tags(raw);
    let mut tokens = words(&fold(&cleaned));
    if tokens.iter().any(|w| !TITLE_FILLERS.contains(&w.as_str())) {
        tokens.retain(|w| !TITLE_FILLERS.contains(&w.as_str()));
    }
    if tokens.is_empty() {
        return None;
    }
    let total_chars: usize = tokens.iter().map(|w| w.chars().count()).sum();
    let short_role = tokens.len() == 1 && SHORT_ROLES.contains(&tokens[0].as_str());
    (total_chars >= 4 || short_role).then_some(tokens)
}

fn strip_gender_tags(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    let mut rest = raw;
    while let Some(open) = rest.find('(') {
        out.push_str(&rest[..open]);
        let after = &rest[open + 1..];
        if let Some(close) = after.find(')') {
            let inner = &after[..close];
            if !is_gender_tag(inner) {
                out.push(' ');
                out.push_str(inner);
                out.push(' ');
            }
            rest = &after[close + 1..];
        } else {
            out.push_str(after);
            return out;
        }
    }
    out.push_str(rest);
    out
}

fn is_gender_tag(inner: &str) -> bool {
    let folded = fold(inner);
    if matches!(
        folded.as_str(),
        "all genders" | "any gender" | "gn" | "mwd" | "wmd" | "dmw" | "mfd" | "fmd"
    ) {
        return true;
    }
    let parts: Vec<&str> = folded
        .split(|c: char| !c.is_alphanumeric())
        .filter(|s| !s.is_empty())
        .collect();
    !parts.is_empty()
        && parts
            .iter()
            .all(|part| matches!(*part, "m" | "w" | "d" | "f" | "x" | "gn" | "div" | "divers"))
}

fn matches_title(target: &[String], title: &[String]) -> bool {
    if title.is_empty() {
        return false;
    }
    if contains_words(target, title) {
        return true;
    }
    title.len() >= 2 && title.iter().all(|word| target.iter().any(|t| t == word))
}

fn strip_subject_prefixes(raw: &str) -> String {
    let mut current = fold(raw);
    loop {
        let trimmed = current.trim_start();
        let next = ["re:", "aw:", "fwd:", "wg:", "antwort:"]
            .iter()
            .find_map(|prefix| trimmed.strip_prefix(prefix));
        if let Some(rest) = next {
            current = rest.trim_start().to_owned();
        } else {
            return trimmed.to_owned();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{Job, MailDraft, Person};
    use base64::Engine;

    fn write_eml(dir: &Path, name: &str, content: impl AsRef<[u8]>) {
        let path = dir.join(name);
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).unwrap();
        }
        fs::write(path, content).unwrap();
    }

    fn application(
        title: &str,
        company: &str,
        url: &str,
        email: &str,
        status: &str,
    ) -> (String, Entry) {
        let mut job = Job {
            title: title.into(),
            company: company.into(),
            url: url.into(),
            source: "Demo".into(),
            id: format!("{company}-{title}"),
            ..Default::default()
        };
        job.details.email = email.into();
        let key = job.key();
        let entry = Entry {
            job,
            status: status.into(),
            ..Default::default()
        };
        (key, entry)
    }

    fn workspace_with(entries: Vec<(String, Entry)>) -> Workspace {
        let mut w = Workspace::default();
        for (key, entry) in entries {
            w.entries.insert(key, entry);
        }
        w
    }

    #[test]
    fn classifies_alert_invitation_rejection_and_ignores_unrelated_mails() {
        let dir = tempfile::tempdir().unwrap();

        write_eml(
            dir.path(),
            "01_alert.eml",
            concat!(
                "From: Jobalarm <alerts@jobs.example>\r\n",
                "Date: Sat, 02 Jan 2027 08:00:00 +0100\r\n",
                "Subject: Jobalarm: 2 neue Stellen für Rust\r\n",
                "Message-ID: <alert-1@jobs.example>\r\n",
                "Content-Type: text/html; charset=utf-8\r\n\r\n",
                "<a href=\"https://jobs.example/jobs/101\">Rust Developer</a>\r\n",
                "<a href=\"https://jobs.example/jobs/102\">Backend Engineer</a>\r\n",
                "<a href=\"https://jobs.example/unsub\">Jobalarm abbestellen</a>\r\n",
            ),
        );

        let b64_subject =
            base64::engine::general_purpose::STANDARD.encode("Einladung zum Gespräch");
        write_eml(
            dir.path(),
            "02_invitation.eml",
            format!(
                "From: =?UTF-8?Q?Nordlicht_Beispiel_GmbH?= <hr@nordlicht-beispiel.example>\r\n\
                 Date: Sat, 02 Jan 2027 09:00:00 +0100\r\n\
                 Subject: =?UTF-8?B?{b64_subject}?=\r\n\
                 Message-ID: <inv-1@nordlicht-beispiel.example>\r\n\
                 Content-Type: text/plain; charset=utf-8\r\n\r\n\
                 Guten Tag,\r\n\
                 wir möchten Sie gerne zu einem Vorstellungsgespräch einladen.\r\n"
            ),
        );

        write_eml(
            dir.path(),
            "03_rejection.eml",
            concat!(
                "From: personal@muster-studio.example\r\n",
                "Date: Sat, 02 Jan 2027 10:00:00 +0100\r\n",
                "Subject: Rückmeldung zu Ihrer Bewerbung\r\n",
                "Message-ID: <rej-1@muster-studio.example>\r\n",
                "Content-Type: text/plain; charset=utf-8\r\n\r\n",
                "Vielen Dank für das angenehme Vorstellungsgespräch.\r\n",
                "Leider müssen wir Ihnen mitteilen, dass wir uns anderweitig entschieden haben.\r\n",
            ),
        );

        write_eml(
            dir.path(),
            "04_english_invite.eml",
            concat!(
                "From: Recruiting <talent@acme-labs.example>\r\n",
                "Subject: Interview invitation - Platform Engineer\r\n",
                "Message-ID: <inv-2@acme-labs.example>\r\n\r\n",
                "We would like to invite you to an interview next week.\r\n",
            ),
        );

        write_eml(
            dir.path(),
            "05_english_rejection.eml",
            concat!(
                "From: Recruiting <talent@beta-works.example>\r\n",
                "Subject: Update on your application\r\n",
                "Message-ID: <rej-2@beta-works.example>\r\n\r\n",
                "Thank you for applying. Unfortunately, we will not be moving forward with your application.\r\n",
            ),
        );

        // Unrelated personal invite and shopping mail must be ignored.
        write_eml(
            dir.path(),
            "06_party.eml",
            concat!(
                "From: freund@privat.example\r\n",
                "Subject: Einladung zur Geburtstagsparty\r\n",
                "Message-ID: <party-1@privat.example>\r\n\r\n",
                "Kommst du am Samstag vorbei?\r\n",
            ),
        );
        write_eml(
            dir.path(),
            "07_shop.eml",
            concat!(
                "From: newsletter@laden.example\r\n",
                "Subject: Winterschlussverkauf\r\n",
                "Message-ID: <shop-1@laden.example>\r\n",
                "Content-Type: text/html; charset=utf-8\r\n\r\n",
                "<a href=\"https://laden.example/jacken\">Winterjacken reduziert</a>\r\n",
            ),
        );
        write_eml(
            dir.path(),
            "08_receipt.eml",
            concat!(
                "From: hr@nordlicht-beispiel.example\r\n",
                "Subject: Eingangsbestätigung Ihrer Bewerbung\r\n",
                "Message-ID: <ack-1@nordlicht-beispiel.example>\r\n\r\n",
                "Vielen Dank für Ihre Bewerbung. Wir prüfen Ihre Unterlagen.\r\n",
            ),
        );

        let seen = BTreeSet::new();
        let messages = scan(dir.path(), &seen).unwrap();
        assert_eq!(messages.len(), 5);

        assert_eq!(messages[0].kind, Kind::Alert);
        assert_eq!(messages[0].leads.len(), 2);
        assert_eq!(messages[0].leads[0].title, "Rust Developer");
        assert_eq!(messages[0].leads[1].title, "Backend Engineer");
        assert_eq!(messages[0].id.len(), 64);
        assert!(
            messages[0]
                .id
                .chars()
                .all(|c| c.is_ascii_hexdigit() && !c.is_ascii_uppercase())
        );

        assert_eq!(messages[1].kind, Kind::Invitation);
        assert_eq!(messages[1].subject, "Einladung zum Gespräch");
        assert!(messages[1].leads.is_empty());

        // Post-interview rejection must not be misclassified as an invitation.
        assert_eq!(messages[2].kind, Kind::Rejection);
        assert!(messages[2].leads.is_empty());

        assert_eq!(messages[3].kind, Kind::Invitation);
        assert_eq!(messages[4].kind, Kind::Rejection);
    }

    #[test]
    fn deduplicates_across_rescans_duplicate_files_and_line_endings() {
        let dir = tempfile::tempdir().unwrap();
        let invite_with_id = concat!(
            "From: hr@nordlicht.example\r\n",
            "Subject: Einladung zum Vorstellungsgespräch\r\n",
            "Message-ID: <dup-1@nordlicht.example>\r\n\r\n",
            "Wir laden Sie herzlich ein.\r\n",
        );
        let invite_same_id_changed_status = concat!(
            "X-Mozilla-Status: 0001\r\n",
            "From: hr@nordlicht.example\r\n",
            "Subject: Einladung zum Vorstellungsgespräch\r\n",
            "Message-ID: <DUP-1@Nordlicht.Example>\r\n\r\n",
            "Wir laden Sie herzlich ein.\r\n",
        );
        let no_id_crlf = concat!(
            "From: hr@muster.example\r\n",
            "Date: Sat, 02 Jan 2027 11:00:00 +0100\r\n",
            "Subject: Absage\r\n\r\n",
            "Leider können wir Ihre Bewerbung nicht berücksichtigen.\r\n",
        );
        let no_id_lf = no_id_crlf.replace("\r\n", "\n");

        write_eml(dir.path(), "a.eml", invite_with_id);
        write_eml(dir.path(), "b_copy.eml", invite_same_id_changed_status);
        write_eml(dir.path(), "c_crlf.eml", no_id_crlf);
        write_eml(dir.path(), "d_lf.eml", no_id_lf);

        let mut seen = BTreeSet::new();
        let first = scan(dir.path(), &seen).unwrap();
        assert_eq!(first.len(), 2);

        // Stable IDs across independent scans without `seen`.
        let repeat = scan(dir.path(), &seen).unwrap();
        assert_eq!(
            first.iter().map(|m| &m.id).collect::<Vec<_>>(),
            repeat.iter().map(|m| &m.id).collect::<Vec<_>>()
        );

        // Rescanning with `seen` yields no duplicates.
        for msg in &first {
            seen.insert(msg.id.clone());
        }
        assert!(scan(dir.path(), &seen).unwrap().is_empty());

        // Adding one genuinely new mail returns only that message.
        write_eml(
            dir.path(),
            "e_new.eml",
            concat!(
                "From: hr@nordlicht.example\r\n",
                "Subject: Einladung zum Zweitgespräch\r\n",
                "Message-ID: <new-2@nordlicht.example>\r\n\r\n",
                "Wir laden Sie zum zweiten Vorstellungsgespräch ein.\r\n",
            ),
        );
        let second = scan(dir.path(), &seen).unwrap();
        assert_eq!(second.len(), 1);
        assert_eq!(second[0].subject, "Einladung zum Zweitgespräch");
    }

    #[test]
    fn matches_applications_unambiguously_and_blocks_unknown_or_ambiguous_senders() {
        let (rust_key, rust_entry) = application(
            "Rust Developer (m/w/d)",
            "Nordlicht Beispiel GmbH",
            "https://karriere.nordlicht-beispiel.example/jobs/rust-1",
            "jobs@nordlicht-beispiel.example",
            "Beworben",
        );
        let (analyst_key, analyst_entry) = application(
            "Data Analyst (m/w/d)",
            "Beispiel Labor AG",
            "https://beispiel-labor.example/stellen/42",
            "personal@beispiel-labor.example",
            "Gespräch",
        );
        let (_new_key, new_entry) = application(
            "Frontend Engineer",
            "Unbeworben GmbH",
            "https://unbeworben.example/jobs/1",
            "hr@unbeworben.example",
            "Neu",
        );
        let w = workspace_with(vec![
            (rust_key.clone(), rust_entry),
            (analyst_key.clone(), analyst_entry),
            (_new_key, new_entry),
        ]);

        let dir = tempfile::tempdir().unwrap();
        write_eml(
            dir.path(),
            "01_exact.eml",
            concat!(
                "From: jobs@nordlicht-beispiel.example\r\n",
                "Subject: Einladung zum Vorstellungsgespräch\r\n",
                "Message-ID: <m-1@nordlicht.example>\r\n\r\n",
                "Wir möchten Sie gerne kennenlernen.\r\n",
            ),
        );
        write_eml(
            dir.path(),
            "02_ats_company.eml",
            concat!(
                "From: Beispiel Labor via Softgarden <no-reply@softgarden.io>\r\n",
                "Subject: Absage zu Ihrer Bewerbung\r\n",
                "Message-ID: <m-2@softgarden.io>\r\n\r\n",
                "Leider können wir Ihre Bewerbung nicht berücksichtigen.\r\n",
            ),
        );
        write_eml(
            dir.path(),
            "03_unknown_sender.eml",
            concat!(
                "From: hr@fremde-firma.example\r\n",
                "Subject: Einladung zum Vorstellungsgespräch als Rust Developer\r\n",
                "Message-ID: <m-3@fremde-firma.example>\r\n\r\n",
                "Guten Tag, wir möchten Sie für die Stelle Rust Developer einladen.\r\n",
            ),
        );
        write_eml(
            dir.path(),
            "04_not_applied.eml",
            concat!(
                "From: hr@unbeworben.example\r\n",
                "Subject: Einladung zum Vorstellungsgespräch\r\n",
                "Message-ID: <m-4@unbeworben.example>\r\n\r\n",
                "Wir laden Sie herzlich ein.\r\n",
            ),
        );
        write_eml(
            dir.path(),
            "05_alert.eml",
            concat!(
                "From: alerts@nordlicht-beispiel.example\r\n",
                "Subject: Jobalarm: Rust Developer\r\n",
                "Message-ID: <m-5@nordlicht.example>\r\n",
                "Content-Type: text/html; charset=utf-8\r\n\r\n",
                "<a href=\"https://karriere.nordlicht-beispiel.example/jobs/rust-1\">Rust Developer</a>\r\n",
            ),
        );

        let messages = scan(dir.path(), &BTreeSet::new()).unwrap();
        assert_eq!(messages.len(), 5);
        assert_eq!(messages[0].matched(&w).as_deref(), Some(rust_key.as_str()));
        assert_eq!(
            messages[1].matched(&w).as_deref(),
            Some(analyst_key.as_str())
        );
        // Unknown sender never matches even if the job title matches.
        assert_eq!(messages[2].matched(&w), None);
        // Non-application entries ("Neu") never match.
        assert_eq!(messages[3].matched(&w), None);
        // Alerts never match an application.
        assert_eq!(messages[4].kind, Kind::Alert);
        assert_eq!(messages[4].matched(&w), None);
    }

    #[test]
    fn ambiguous_sender_returns_none_unless_uniquely_disambiguated() {
        let (rust_key, rust_entry) = application(
            "Rust Developer (m/w/d)",
            "Nordlicht Beispiel GmbH",
            "https://nordlicht-beispiel.example/jobs/rust-1",
            "jobs@nordlicht-beispiel.example",
            "Beworben",
        );
        let (qa_key, mut qa_entry) = application(
            "QA Engineer (m/w/d)",
            "Nordlicht Beispiel GmbH",
            "https://nordlicht-beispiel.example/jobs/qa-2",
            "jobs@nordlicht-beispiel.example",
            "Beworben",
        );
        qa_entry.mail_draft = Some(MailDraft {
            to: "jobs@nordlicht-beispiel.example".into(),
            subject: "Bewerbung als QA Engineer Kennziffer 77".into(),
            body: String::new(),
        });
        let w = workspace_with(vec![
            (rust_key.clone(), rust_entry),
            (qa_key.clone(), qa_entry),
        ]);

        let dir = tempfile::tempdir().unwrap();
        write_eml(
            dir.path(),
            "01_ambiguous.eml",
            concat!(
                "From: jobs@nordlicht-beispiel.example\r\n",
                "Subject: Einladung zum Gespräch\r\n",
                "Message-ID: <amb-1@nordlicht.example>\r\n\r\n",
                "Guten Tag, wir möchten Sie gerne zu einem Gespräch einladen.\r\n",
            ),
        );
        write_eml(
            dir.path(),
            "02_title_disambiguated.eml",
            concat!(
                "From: jobs@nordlicht-beispiel.example\r\n",
                "Subject: Einladung zum Gespräch - Rust Developer\r\n",
                "Message-ID: <amb-2@nordlicht.example>\r\n\r\n",
                "Guten Tag, wir möchten Sie gerne kennenlernen.\r\n",
            ),
        );
        write_eml(
            dir.path(),
            "03_url_disambiguated.eml",
            concat!(
                "From: jobs@nordlicht-beispiel.example\r\n",
                "Subject: Rückmeldung zu Ihrer Bewerbung\r\n",
                "Message-ID: <amb-3@nordlicht.example>\r\n\r\n",
                "Leider müssen wir Ihnen für https://nordlicht-beispiel.example/jobs/qa-2 absagen.\r\n",
            ),
        );
        write_eml(
            dir.path(),
            "04_draft_subject_disambiguated.eml",
            concat!(
                "From: jobs@nordlicht-beispiel.example\r\n",
                "Subject: Re: Bewerbung als QA Engineer Kennziffer 77\r\n",
                "Message-ID: <amb-4@nordlicht.example>\r\n\r\n",
                "Wir laden Sie herzlich zu einem Vorstellungsgespräch ein.\r\n",
            ),
        );

        let messages = scan(dir.path(), &BTreeSet::new()).unwrap();
        assert_eq!(messages.len(), 4);
        assert_eq!(messages[0].matched(&w), None);
        assert_eq!(messages[1].matched(&w).as_deref(), Some(rust_key.as_str()));
        assert_eq!(messages[2].matched(&w).as_deref(), Some(qa_key.as_str()));
        assert_eq!(messages[3].matched(&w).as_deref(), Some(qa_key.as_str()));
    }

    #[test]
    fn shared_freemail_domain_does_not_match_without_exact_address_or_employer() {
        let (key_a, mut entry_a) = application(
            "Backend Developer",
            "Alpha Werk GmbH",
            "https://boards.greenhouse.io/alpha/jobs/1",
            "recruiter.alpha@gmail.com",
            "Beworben",
        );
        entry_a.people.push(Person {
            name: "Alex Muster".into(),
            role: "HR".into(),
            email: "alex.muster@alpha-werk.example".into(),
            phone: String::new(),
        });
        let (key_b, entry_b) = application(
            "Frontend Developer",
            "Beta Werk GmbH",
            "https://boards.greenhouse.io/beta/jobs/2",
            "recruiter.beta@gmail.com",
            "Beworben",
        );
        let w = workspace_with(vec![(key_a.clone(), entry_a), (key_b, entry_b)]);

        let dir = tempfile::tempdir().unwrap();
        write_eml(
            dir.path(),
            "01_other_gmail.eml",
            concat!(
                "From: stranger@gmail.com\r\n",
                "Subject: Einladung zum Vorstellungsgespräch\r\n",
                "Message-ID: <g-1@gmail.com>\r\n\r\n",
                "Wir laden Sie herzlich ein.\r\n",
            ),
        );
        write_eml(
            dir.path(),
            "02_greenhouse_generic.eml",
            concat!(
                "From: no-reply@greenhouse.io\r\n",
                "Subject: Absage\r\n",
                "Message-ID: <g-2@greenhouse.io>\r\n\r\n",
                "Leider können wir Ihre Bewerbung nicht berücksichtigen.\r\n",
            ),
        );
        write_eml(
            dir.path(),
            "03_reply_to_person.eml",
            concat!(
                "From: no-reply@greenhouse.io\r\n",
                "Reply-To: alex.muster@alpha-werk.example\r\n",
                "Subject: Einladung zum Vorstellungsgespräch\r\n",
                "Message-ID: <g-3@greenhouse.io>\r\n\r\n",
                "Wir möchten Sie gerne kennenlernen.\r\n",
            ),
        );

        let messages = scan(dir.path(), &BTreeSet::new()).unwrap();
        assert_eq!(messages.len(), 3);
        assert_eq!(messages[0].matched(&w), None);
        assert_eq!(messages[1].matched(&w), None);
        assert_eq!(messages[2].matched(&w).as_deref(), Some(key_a.as_str()));
    }

    #[test]
    fn skips_defective_oversized_attachments_scripts_and_non_eml_files() {
        let dir = tempfile::tempdir().unwrap();

        write_eml(
            dir.path(),
            "01_valid.eml",
            concat!(
                "From: hr@nordlicht.example\r\n",
                "Subject: Einladung zum Vorstellungsgespräch\r\n",
                "Message-ID: <ok-1@nordlicht.example>\r\n",
                "Content-Type: multipart/mixed; boundary=mix\r\n\r\n",
                "--mix\r\n",
                "Content-Type: text/html; charset=utf-8\r\n\r\n",
                "<img src=\"https://remote.invalid/pixel.png\">\r\n",
                "<p>Wir laden Sie herzlich zum Vorstellungsgespräch ein.</p>\r\n",
                "--mix\r\n",
                "Content-Type: text/plain; name=\"absage.txt\"\r\n",
                "Content-Disposition: attachment; filename=\"absage.txt\"\r\n\r\n",
                "Absage: Leider können wir Sie nicht berücksichtigen.\r\n",
                "--mix--\r\n",
            ),
        );
        // Script-only / attachment-only fake invitation must not trigger classification.
        write_eml(
            dir.path(),
            "02_script_and_attachment_only.eml",
            concat!(
                "From: info@sonstige.example\r\n",
                "Subject: Info\r\n",
                "Message-ID: <att-1@sonstige.example>\r\n",
                "Content-Type: multipart/mixed; boundary=att\r\n\r\n",
                "--att\r\n",
                "Content-Type: text/html; charset=utf-8\r\n\r\n",
                "<script>Einladung zum Vorstellungsgespräch</script><p>Hallo Welt</p>\r\n",
                "--att\r\n",
                "Content-Type: text/plain\r\n",
                "Content-Disposition: attachment; filename=\"invite.eml\"\r\n\r\n",
                "Einladung zum Vorstellungsgespräch\r\n",
                "--att--\r\n",
            ),
        );
        // Defective inputs: empty, binary garbage, missing headers, NUL in header.
        write_eml(dir.path(), "03_empty.eml", b"");
        write_eml(dir.path(), "04_binary.eml", [0xff, 0x00, 0xfe, 0x10, 0x20]);
        write_eml(
            dir.path(),
            "05_no_headers.eml",
            "Einladung zum Vorstellungsgespräch ohne Kopfzeilen",
        );
        write_eml(
            dir.path(),
            "06_nul_header.eml",
            b"From: a@b.example\x00\r\nSubject: Absage\r\n\r\nLeider absagen.",
        );
        // Oversized sparse file above MAX_FILE.
        let huge = dir.path().join("07_oversized.eml");
        let file = File::create(&huge).unwrap();
        file.set_len(MAX_FILE + 1).unwrap();
        // Non-EML files must never be read.
        write_eml(
            dir.path(),
            "08_notes.txt",
            "From: hr@nordlicht.example\r\nSubject: Absage\r\n\r\nLeider absagen.",
        );

        let messages = scan(dir.path(), &BTreeSet::new()).unwrap();
        assert_eq!(messages.len(), 1);
        assert_eq!(messages[0].kind, Kind::Invitation);
        assert_eq!(messages[0].subject, "Einladung zum Vorstellungsgespräch");
    }

    #[test]
    fn enforces_bounds_depth_errors_and_skips_symlinks() {
        let dir = tempfile::tempdir().unwrap();
        let outside = tempfile::tempdir().unwrap();

        write_eml(
            dir.path(),
            "a/b/c/d/within_depth.eml",
            concat!(
                "From: hr@nordlicht.example\r\n",
                "Subject: Einladung zum Vorstellungsgespräch\r\n",
                "Message-ID: <depth-ok@nordlicht.example>\r\n\r\n",
                "Wir laden Sie ein.\r\n",
            ),
        );
        write_eml(
            dir.path(),
            "a/b/c/d/e/too_deep.eml",
            concat!(
                "From: hr@nordlicht.example\r\n",
                "Subject: Absage\r\n",
                "Message-ID: <depth-too-far@nordlicht.example>\r\n\r\n",
                "Leider absagen.\r\n",
            ),
        );
        write_eml(
            outside.path(),
            "secret.eml",
            concat!(
                "From: hr@secret.example\r\n",
                "Subject: Absage\r\n",
                "Message-ID: <secret@secret.example>\r\n\r\n",
                "Leider absagen.\r\n",
            ),
        );

        #[cfg(unix)]
        {
            std::os::unix::fs::symlink(
                outside.path().join("secret.eml"),
                dir.path().join("linked.eml"),
            )
            .unwrap();
            std::os::unix::fs::symlink(outside.path(), dir.path().join("linked_dir")).unwrap();
        }

        let messages = scan(dir.path(), &BTreeSet::new()).unwrap();
        assert_eq!(messages.len(), 1);
        assert_eq!(messages[0].subject, "Einladung zum Vorstellungsgespräch");

        // Tight file count and total byte bounds stop safely.
        let tight = tempfile::tempdir().unwrap();
        for i in 0..4 {
            write_eml(
                tight.path(),
                &format!("0{i}.eml"),
                format!(
                    "From: hr@nordlicht.example\r\n\
                     Subject: Absage {i}\r\n\
                     Message-ID: <b-{i}@nordlicht.example>\r\n\r\n\
                     Leider können wir Ihre Bewerbung nicht berücksichtigen.\r\n"
                ),
            );
        }
        let capped_files = scan_bounded(
            tight.path(),
            &BTreeSet::new(),
            Limits {
                max_files: 2,
                ..Limits::default()
            },
        )
        .unwrap();
        assert_eq!(capped_files.len(), 2);

        let capped_bytes = scan_bounded(
            tight.path(),
            &BTreeSet::new(),
            Limits {
                max_total_bytes: 200,
                ..Limits::default()
            },
        )
        .unwrap();
        assert_eq!(capped_bytes.len(), 1);

        // Missing directory and plain file path return errors.
        assert!(scan(&dir.path().join("missing"), &BTreeSet::new()).is_err());
        assert!(scan(&outside.path().join("secret.eml"), &BTreeSet::new()).is_err());
    }

    #[test]
    fn decodes_rfc2047_and_multipart_transfer_encodings() {
        let dir = tempfile::tempdir().unwrap();
        let body = "Vielen Dank für Ihr Interesse. Leider können wir Ihre Bewerbung nicht berücksichtigen.";
        let encoded_body = base64::engine::general_purpose::STANDARD.encode(body);
        write_eml(
            dir.path(),
            "encoded.eml",
            format!(
                "From: =?ISO-8859-1?Q?M=FCller_GmbH?= <hr@mueller.example>\r\n\
                 Subject: =?UTF-8?Q?R=C3=BCckmeldung?= =?UTF-8?Q?_zu_Ihrer_Bewerbung?=\r\n\
                 Message-ID: <enc-1@mueller.example>\r\n\
                 Content-Type: multipart/alternative; boundary=\"alt-1\"\r\n\r\n\
                 --alt-1\r\n\
                 Content-Type: text/plain; charset=utf-8\r\n\
                 Content-Transfer-Encoding: base64\r\n\r\n\
                 {encoded_body}\r\n\
                 --alt-1--\r\n"
            ),
        );

        let (key, entry) = application(
            "Softwareentwickler",
            "Müller GmbH",
            "https://boards.lever.co/mueller/123",
            "",
            "Beworben",
        );
        let w = workspace_with(vec![(key.clone(), entry)]);

        let messages = scan(dir.path(), &BTreeSet::new()).unwrap();
        assert_eq!(messages.len(), 1);
        assert_eq!(messages[0].kind, Kind::Rejection);
        assert_eq!(messages[0].subject, "Rückmeldung zu Ihrer Bewerbung");
        assert_eq!(messages[0].matched(&w).as_deref(), Some(key.as_str()));

        // Malformed encoded-word never panics.
        assert_eq!(
            decode_header_words("Prefix =?UTF-8?X?bad?= Suffix"),
            "Prefix =?UTF-8?X?bad?= Suffix"
        );
    }

    #[test]
    fn disambiguates_shared_holding_address_only_when_employers_do_not_overlap() {
        let (key_a, entry_a) = application(
            "Rust Developer",
            "Nordlicht GmbH",
            "https://holding.example/jobs/1",
            "recruiting@holding.example",
            "Beworben",
        );
        let (key_b, entry_b) = application(
            "Python Developer",
            "Südlicht GmbH",
            "https://holding.example/jobs/2",
            "recruiting@holding.example",
            "Beworben",
        );
        let w = workspace_with(vec![(key_a.clone(), entry_a), (key_b, entry_b)]);

        let dir = tempfile::tempdir().unwrap();
        write_eml(
            dir.path(),
            "01_holding_ambiguous.eml",
            concat!(
                "From: recruiting@holding.example\r\n",
                "Subject: Einladung zum Gespräch\r\n",
                "Message-ID: <h-1@holding.example>\r\n\r\n",
                "Wir möchten Sie gerne zu einem Vorstellungsgespräch einladen.\r\n",
            ),
        );
        write_eml(
            dir.path(),
            "02_holding_named.eml",
            concat!(
                "From: recruiting@holding.example\r\n",
                "Subject: Einladung zum Gespräch bei Nordlicht\r\n",
                "Message-ID: <h-2@holding.example>\r\n\r\n",
                "Wir möchten Sie gerne zu einem Vorstellungsgespräch einladen.\r\n",
            ),
        );

        let messages = scan(dir.path(), &BTreeSet::new()).unwrap();
        assert_eq!(messages.len(), 2);
        assert_eq!(messages[0].matched(&w), None);
        assert_eq!(messages[1].matched(&w).as_deref(), Some(key_a.as_str()));
    }
}
