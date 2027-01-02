//! Pasted visible text only. Keep the applicant's words for CV evidence, including
//! denials across line breaks. Never follow links or look up missing fields.

use super::{MAX_TEXT, bullet, heading, normalize};
use crate::model::Contact;
use anyhow::{Result, bail};
use regex::Regex;
use std::sync::LazyLock;

#[derive(Debug)]
pub struct Preview {
    pub source: &'static str,
    pub text: String,
    pub contact: Contact,
    pub headline: String,
    pub location: String,
    /// Non-empty lines discarded from the supplied page.
    pub excluded: usize,
}

fn source(text: &str) -> &'static str {
    // Branding beats a personal link to a different network in the contact card.
    let mut hint = "Text";
    for line in text.lines().map(str::trim).filter(|s| s.len() <= 180) {
        let lower = line.to_lowercase();
        let s = lower.as_str();
        if matches!(
            s,
            "greenhouse" | "mygreenhouse" | "my greenhouse" | "greenhouse recruiting"
        ) || s.ends_with("| mygreenhouse")
            || s.starts_with("mygreenhouse ")
        {
            return "Greenhouse";
        }
        if s == "linkedin" || s.ends_with("| linkedin") || s.starts_with("linkedin corporation") {
            return "LinkedIn";
        }
        if s == "xing" || s.ends_with("| xing") || s.starts_with("xing gmbh") {
            return "XING";
        }
        if s.contains("linkedin.com/in/")
            || s.ends_with("notifications total")
            || s.ends_with("mitteilungen insgesamt")
            || s.ends_with("benachrichtigungen insgesamt")
        {
            hint = "LinkedIn";
        } else if s.contains("xing.com/profile/") || s.starts_with("berufserfahrung von ") {
            hint = "XING";
        } else if s.contains("my.greenhouse.io/") {
            hint = "Greenhouse";
        }
    }
    hint
}

// End-of-page cards can contain complete *other* CVs, including headings, and
// must never contribute to skill evidence, even if they look like a profile.
static END: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(concat!(
        r"^(?:people (?:also viewed|you may know)|more profiles for you|other similar profiles|",
        r"you (?:might|may) like|pages for you|similar profiles|who your viewers also viewed|",
        r"(?:weitere|mehr) profile für (?:sie|dich)|weitere interessante profile|",
        r"ebenfalls angesehen|auch angesehen|ähnliche profile|",
        r"personen, die sich (?:dieses|ihr|dein) profil|vorgeschlagene kontakte|",
        r"personen, die (?:sie|du) (?:vielleicht|eventuell) kenn|diese profile|",
        r"(?:das|dies) könnte (?:sie|dich) auch interessieren|",
        r"recommended jobs|suggested jobs|jobs (?:for you|you may)|similar jobs|job recommendations|",
        r"(?:empfohlene|ähnliche|passende|vorgeschlagene) (?:jobs|stellen)|jobs für (?:sie|dich)|",
        r"jobempfehlungen|linkedin corporation|xing gmbh|privacy & terms|impressum|©)"
    )).unwrap()
});

// Embedded activity, promotional and statistics cards precede the real CV.
// Resume only at an actual profile section, never at an arbitrary text line.
fn skip_card(key: &str) -> bool {
    matches!(
        key,
        "aktivitäten"
            | "aktivität"
            | "activity"
            | "posts"
            | "beiträge"
            | "featured"
            | "im fokus"
            | "analysen"
            | "analyse"
            | "analytics"
            | "ressourcen"
            | "resources"
            | "suggested for you"
            | "vorschläge für sie"
            | "vorschläge für dich"
            | "empfehlungen"
            | "recommendations"
            | "job preferences"
            | "jobwünsche"
            | "ich suche"
            | "offen für jobangebote"
            | "open to work"
    )
}

static MENU: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(concat!(
        r"^(?:linkedin|xing|my ?greenhouse|greenhouse(?: recruiting)?|zum hauptinhalt(?: springen)?|",
        r"zur suche(?: springen)?|skip to (?:search|main content)|tastaturkurzbefehle|keyboard shortcuts|",
        r"navigationsmenü schließen|close jump menu|start(?:seite)?|home|feed|news|suchen?|search|",
        r"(?:[0-9]+ )?(?:neue beiträge im feed|new feed updates)|",
        r"(?:mein |ihr |my )?(?:netzwerk|network|jobs|profil|profile|bewerbungen|applications)|",
        r"job[- ]?suche|job alerts|jobbenachrichtigungen|kontakte|nachrichten|messaging|messages|benachrichtigungen|mitteilungen|",
        r"(?:start(?:seite)? (?:ihr|mein) netzwerk jobs|home my network jobs).*|",
        r"notifications|ich|me|für unternehmen|for business|produkte|premium|post a job|stelle posten|",
        r"profil(?: ergänzen| hinzufügen| bearbeiten| anzeigen| verbessern| teilen| vervollständigen)|",
        r"(?:view|edit|enhance|share) profile|add profile section|profilbereich hinzufügen|bereich hinzufügen|",
        r"open to|offen für|weitere|mehr|more|… ?(?:mehr|more)|show more|mehr anzeigen|alle anzeigen|",
        r"follow|folgen|vernetzen|connect|nachricht(?: senden)?|message|kontaktinfo|kontakt hinzufügen|kontaktinformationen anzeigen|",
        r"contact info|bearbeiten|edit|save|speichern|cancel|abbrechen|download|hochladen|upload|",
        r"(?:add|edit) (?:your )?(?:education|experience|work experience|employment|skills?|school|another job)|",
        r"(?:ausbildung|berufserfahrung|kenntnis(?:se)?) (?:hinzufügen|bearbeiten)|",
        r"(?:upload|attach|choose|select) (?:your )?(?:resume|résumé|cv|file)|",
        r"no file (?:selected|chosen)|keine datei ausgewählt|required|pflichtfeld|",
        r"einstellungen|settings|account|konto|help|hilfe|log ?out|sign out|abmelden|ausloggen|",
        r"login|log in|sign in|sign up|join now|einloggen|anmelden|registrieren|jetzt anmelden|",
        r"privacy policy|terms of use|agb|cookies|nur für sie sichtbar|private to you|",
        r"he/him|she/her|they/them|er/ihm|sie/ihr|1\.|2\.|3\.\+?|",
        r"[0-9., +]+(?:neue? |new )?(?:benachrichtigungen|mitteilungen|notifications|kontakte?\b|",
        r"connections?\b|follower|abonnent|bestätigung|endorsement|profilaufruf|profile view|impression).*|",
        r"(?:show all|alle [0-9]+|logo von|logo of|profilbild von|try premium|premium für|",
        r"mit premium|skip to|weiter zum|premium erneut|sie haben [0-9]+|you have [0-9]+) .+|",
        r"verify now|add verification badge|jetzt verifizieren|verifizierungsabzeichen hinzufügen)$"
    )).unwrap()
});

// Check field labels before converting tabs to spaces. A password may be
// in the next column or row, including after a required-field marker.
static PASSWORD: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(concat!(
        r"(?i)(?:^|[\t|•·])\s*#*\s*(?:(?:new|current|confirm|neues|aktuelles)\s+)?",
        r"(?:password|passwort|kennwort)(?:\s+(?:bestätigen|wiederholen|confirmation|repeat))?(?:\s*(?:$|[:*=]|\((?:required|pflichtfeld)\))|\t)"
    ))
    .unwrap()
});

// The full CV can later be exported or sent to a model. Keep credentials
// and private URL parameters out of the text as well as the contact fields.
fn public_links(line: &str) -> std::borrow::Cow<'_, str> {
    static PRIVATE_URL: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(concat!(
            r"(?i)\b(?:(?:https?://|www\.)[^\s<>]*[@?#]|",
            r"(?:[a-z0-9][a-z0-9-]*\.)+[a-z]{2,}(?:/[^\s<>]*)?[?#])[^\s<>]*"
        ))
        .unwrap()
    });
    PRIVATE_URL.replace_all(line, "")
}

#[derive(Clone, Copy, PartialEq)]
enum Section {
    Header,
    Body,
    Skip,
}

fn section(key: &str) -> Option<Section> {
    match key {
        "lebenslauf"
        | "curriculum vitae"
        | "résumé"
        | "resume"
        | "cv"
        | "kontakt"
        | "contact"
        | "kontaktdaten"
        | "persönliche daten"
        | "persönliche angaben"
        | "personal information"
        | "basic information"
        | "contact information"
        | "personal details"
        | "contact details"
        | "kontaktinformationen"
        | "personal info" => Some(Section::Header),
        "info"
        | "about"
        | "werdegang"
        | "ausbildung und studium"
        | "ich biete"
        | "fähigkeiten und kenntnisse"
        | "kenntnisse und fähigkeiten"
        | "top-kenntnisse"
        | "bescheinigungen und zertifikate"
        | "lizenzen und zertifikate"
        | "ehrenamtliche tätigkeiten"
        | "ehrenamtliches engagement"
        | "kurse"
        | "publikationen"
        | "auszeichnungen"
        | "qualifikationen"
        | "berufliche erfahrung"
        | "berufliche stationen"
        | "berufspraxis"
        | "erfahrung"
        | "work history"
        | "employment"
        | "employment history"
        | "employment information"
        | "employer"
        | "arbeitgeber"
        | "company"
        | "firma"
        | "work"
        | "job history"
        | "top skills"
        | "skills & endorsements"
        | "licenses & certifications"
        | "licenses and certifications"
        | "volunteer experience"
        | "honors & awards"
        | "courses"
        | "publications"
        | "professional summary"
        | "references"
        | "referenzen" => Some(Section::Body),
        _ if key.starts_with("berufserfahrung von ")
            || key.starts_with("ausbildung von ")
            || heading(key).is_some() =>
        {
            Some(Section::Body)
        }
        _ => None,
    }
}

fn clean(line: &str) -> String {
    // A copied row may contain more than one label/value pair. Keep the
    // boundaries between fields instead of joining another label to a name.
    if line.matches('\t').count() >= 3 {
        let columns: Vec<_> = line.split('\t').map(str::trim).collect();
        let (pairs, rest) = columns.as_chunks::<2>();
        if rest.is_empty()
            && pairs.iter().all(|pair| {
                !pair[1].is_empty()
                    && field(&pair[0].trim_end_matches(':').to_lowercase()).is_some()
            })
        {
            return pairs
                .iter()
                .map(|pair| format!("{}: {}", pair[0].trim_end_matches(':'), pair[1]))
                .collect::<Vec<_>>()
                .join(" | ");
        }
    }
    let mut result = String::new();
    let mut space = false;
    for c in line.chars() {
        match c {
            '\t' if !result.is_empty() && result.len() < 60 && !result.ends_with(':') => {
                let key = result.to_lowercase();
                if field(&key).is_some() || skip_card(&key) || section(&key).is_some() {
                    result.push(':');
                }
                space = true;
            }
            _ if c.is_whitespace() => space = !result.is_empty(),
            _ => {
                if space {
                    result.push(' ');
                    space = false;
                }
                result.push(c);
            }
        }
    }
    result
}

fn visible(line: &str) -> &str {
    // A duplicated accessible label may directly follow the visible text.
    if let Some((a, b)) = line.split_at_checked(line.len() / 2)
        && a == b
        && (section(&a.to_lowercase()).is_some() || a.contains(' '))
    {
        return a;
    }
    for suffix in [
        " · Kontaktinfo",
        " · Contact info",
        " Kontaktinfo",
        " Contact info",
        " | LinkedIn",
        " | XING",
        " • You",
        " • Sie",
        " • Du",
        " · You",
        " · Sie",
        " · Du",
        " …mehr",
        " …see more",
        " …more",
    ] {
        if let Some(text) = line.strip_suffix(suffix) {
            return text.trim_end();
        }
    }
    line
}

static EMAIL: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?i)^[\w.%+\-]+@(?:[\w-]+\.)+[a-z]{2,}$").unwrap());

fn phone(value: &str, labeled: bool) -> bool {
    let count = value.bytes().filter(u8::is_ascii_digit).count();
    (8..=15).contains(&count)
        && (labeled || value.starts_with('+') || value.starts_with('0') && value.contains(' '))
        && value
            .strip_prefix('+')
            .unwrap_or(value)
            .chars()
            .all(|c| c.is_ascii_digit() || " ()/-".contains(c))
        && !value.contains(" - ")
}

fn website(value: &str, labeled: bool) -> bool {
    let Ok(url) = url::Url::parse(value) else {
        return false;
    };
    let host = url
        .host_str()
        .unwrap_or_default()
        .trim_start_matches("www.");
    matches!(url.scheme(), "http" | "https")
        && !host.is_empty()
        && url.username().is_empty()
        && url.password().is_none()
        && url.query().is_none()
        && url.fragment().is_none()
        && (labeled
            || (host == "linkedin.com" && url.path().starts_with("/in/"))
            || (host == "xing.com" && url.path().starts_with("/profile/")))
}

fn name_word(word: &str) -> bool {
    (word.starts_with(char::is_uppercase)
        || matches!(word, "van" | "von" | "de" | "der" | "del" | "zu"))
        && word.chars().all(|c| c.is_alphabetic() || "-'’".contains(c))
}

fn name(value: &str) -> Option<(&str, &str)> {
    static NOT_NAME: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(concat!(
            r"(?i)\b(?:gmbh|ag|inc|ltd|kg|team|group|software|senior|junior|manager|engineer|",
            r"developer|designer|data|lead|premium|linkedin|xing|greenhouse|profil|profile|jobs?|",
            r"meine?|my|your|ihr|keine?|no|ich|wir|willkommen|welcome|contact|kontakt|",
            r"bewerbung|application|sign|log|login|search|open|edit|add|privacy|marketing|",
            r"öffentlicher?|berufliche|persönliche|personal|company)\b"
        ))
        .unwrap()
    });
    let (first, last) = value.split_once(' ')?;
    let mut words = value.split_whitespace();
    if words.clone().count() > 5 || !words.all(name_word) || NOT_NAME.is_match(value) {
        return None;
    }
    Some((first, last))
}

#[derive(Clone, Copy)]
enum Field {
    First,
    Last,
    Name,
    Email,
    Phone,
    Street,
    City,
    Website,
    Location,
    Headline,
}

fn field(key: &str) -> Option<Field> {
    Some(match key.trim_end_matches([' ', '*']) {
        "vorname" | "first name" | "given name" => Field::First,
        "nachname" | "last name" | "family name" | "surname" => Field::Last,
        "name" | "full name" | "vollständiger name" => Field::Name,
        "email" | "e-mail" | "e-mail-adresse" | "email address" | "mail" => Field::Email,
        "telefon" | "telefonnummer" | "tel." | "mobil" | "mobiltelefon" | "mobile" | "phone"
        | "phone number" | "mobile phone" => Field::Phone,
        "straße" | "straße und hausnummer" | "street" | "street address" => Field::Street,
        "stadt" | "plz ort" | "plz und ort" | "city" => Field::City,
        "website" | "webseite" | "homepage" | "portfolio" | "personal website" => Field::Website,
        "standort" | "ort" | "wohnort" | "location" | "current location" | "location (city)" => {
            Field::Location
        }
        "headline" | "job title" | "current title" | "current job title" | "position" | "beruf"
        | "profilslogan" | "berufsbezeichnung" => Field::Headline,
        _ => return None,
    })
}

fn labeled(text: &str) -> Option<(Field, &str)> {
    let (label, value) = text.split_once(':')?;
    let kind = field(&label.trim().to_lowercase())?;
    let value = value.trim();
    (!value.is_empty()).then_some((kind, value))
}

fn place(value: &str) -> bool {
    value.len() <= 120
        && value.chars().any(char::is_alphabetic)
        && value
            .chars()
            .all(|c| c.is_alphabetic() || " ,.-'’()/".contains(c))
}

fn location_line(value: &str) -> bool {
    place(value)
        && value.rsplit_once(", ").is_some_and(|(_, country)| {
            matches!(
                country.to_lowercase().as_str(),
                "deutschland"
                    | "germany"
                    | "schweiz"
                    | "switzerland"
                    | "österreich"
                    | "austria"
                    | "united states"
                    | "united kingdom"
                    | "canada"
                    | "france"
            )
        })
}

impl Preview {
    fn capture(&mut self, label: Option<Field>, value: &str) {
        if value.len() > 256 || !value.chars().any(char::is_alphanumeric) {
            return;
        }
        let c = &mut self.contact;
        let target = match label {
            Some(Field::First) if value.split_whitespace().all(name_word) => &mut c.first,
            Some(Field::Last) if value.split_whitespace().all(name_word) => &mut c.last,
            Some(Field::Name) if c.first.is_empty() && c.last.is_empty() => {
                if let Some((first, last)) = name(value) {
                    c.first = first.into();
                    c.last = last.into();
                }
                return;
            }
            Some(Field::Email) | None if EMAIL.is_match(value) => &mut c.email,
            Some(Field::Phone) | None if phone(value, label.is_some()) => &mut c.phone,
            Some(Field::Street) if value.chars().any(char::is_alphabetic) => &mut c.street,
            Some(Field::City) if value.chars().any(char::is_alphabetic) => &mut c.city,
            Some(Field::Website) | None if website(value, label.is_some()) => &mut c.website,
            Some(Field::Location) if place(value) => &mut self.location,
            None if location_line(value) => &mut self.location,
            Some(Field::Headline) if value.chars().any(char::is_alphabetic) => &mut self.headline,
            _ => return,
        };
        if target.is_empty() {
            *target = value.into();
        }
    }
}

static ROLE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(concat!(
        r"(?i)(?: bei | at | \| |^(?:angestellt|selbstständig|freiberuflich|employed), |",
        r"(?:entwickler|ingenieur|programmierer|kaufmann|kauffrau|fachkraft|pfleger|mechaniker|",
        r"techniker|elektriker|designer|berater|manager|leitung|leiter|assistent|fachinformatiker|",
        r"verkäufer|buchhalter|sachbearbeiter|koch|köchin|erzieher|lehrer|arzt|ärztin|architekt|",
        r"developer|engineer|scientist|analyst|architect|consultant|specialist|student|freelancer)(?:in)?\b)"
    )).unwrap()
});

#[derive(Default)]
struct Header {
    pending: Option<(String, Field)>,
    started: bool,
    expect_title: bool,
}

impl Header {
    /// Called only before the first CV section. A location, e-mail or
    /// telephone under a job may belong to the employer or to a reference.
    fn read(&mut self, out: &mut Preview, line: &str, next: Option<&str>) -> String {
        let first = !std::mem::replace(&mut self.started, true);
        let title = std::mem::take(&mut self.expect_title);
        if let Some((kind, value)) = labeled(line)
            && (!value.contains(['|', '·', '•'])
                || matches!(kind, Field::Headline)
                    && !value
                        .split(['|', '·', '•'])
                        .skip(1)
                        .any(|s| labeled(s).is_some()))
        {
            self.pending = None;
            out.capture(Some(kind), value);
            return line.into();
        }
        if let Some((label, kind)) = self.pending.take() {
            out.excluded -= 1; // The label on the previous line was kept.
            out.capture(Some(kind), line);
            return format!("{label}: {line}");
        }
        // A new toolbar item shouldn't cost the applicant their name.
        // Beyond the first row require a job title immediately below it.
        if line.len() <= 100
            && out.contact.first.is_empty()
            && out.contact.last.is_empty()
            && (first
                || !ROLE.is_match(line) && next.is_some_and(|s| s.len() <= 180 && ROLE.is_match(s)))
            && let Some((given, family)) = name(line)
        {
            out.contact.first = given.into();
            out.contact.last = family.into();
            self.expect_title = true;
            return format!("# {given} {family}");
        }
        for part in line.split(['|', '·', '•']).map(str::trim) {
            if let Some((kind, value)) = labeled(part) {
                out.capture(Some(kind), value);
            } else {
                out.capture(None, part);
            }
        }
        if title
            && line.len() <= 180
            && !line.contains(['@', ':'])
            && !location_line(line)
            && ROLE.is_match(line)
        {
            out.capture(Some(Field::Headline), line);
        }
        line.into()
    }
}

fn append(text: &mut String, line: &str, gap: bool) {
    if !text.is_empty() {
        text.push_str(if gap { "\n\n" } else { "\n" });
    }
    text.push_str(line);
}

/// Corrections in the preview are the applicant's own words. Never rewrite
/// them on acceptance, including when a pasted text introduces private fields.
pub fn validate(text: &str) -> Result<()> {
    if text.len() > MAX_TEXT {
        bail!(tr!(
            "Resume too long. Use up to 2 MB.",
            "Der Lebenslauf ist zu lang. Bitte höchstens 2 MB übernehmen."
        ));
    }
    if !text.chars().any(char::is_alphabetic) {
        bail!(tr!(
            "Your resume needs readable text.",
            "Der Lebenslauf braucht lesbaren Text."
        ));
    }
    for line in text.lines() {
        if PASSWORD.is_match(line) || public_links(line).len() != line.len() {
            bail!(tr!(
                "Remove sign-in fields and links with private parameters before importing.",
                "Entferne vor der Übernahme Anmeldefelder und Links mit privaten Zusätzen."
            ));
        }
    }
    // Check the final text too. A corrected preview may have been
    // replaced with a link, a navigation menu or an empty form.
    parse(text).map(|_| ())
}

pub fn parse(raw: &str) -> Result<Preview> {
    if raw.len() > MAX_TEXT {
        bail!(tr!(
            "Text too long. Paste up to 2 MB.",
            "Der eingefügte Text ist zu lang. Bitte höchstens 2 MB einfügen."
        ));
    }
    let mut input = normalize(raw);
    input.retain(|c| !matches!(c, '\u{200c}'..='\u{200f}' | '\u{202a}'..='\u{202e}' | '\u{2060}'..='\u{206f}'));
    let mut out = Preview {
        source: source(&input),
        text: String::new(),
        contact: Contact::default(),
        headline: String::new(),
        location: String::new(),
        excluded: 0,
    };
    let mut header = Header::default();
    let mut previous = String::new();
    let mut gap = false;
    let mut list_marker = false;
    let mut area = Section::Header;
    let mut career = false;
    let mut evidence = false;
    let mut lines = input.lines();
    while let Some(raw_line) = lines.next() {
        if raw_line.is_empty() {
            gap = true;
            continue;
        }
        out.excluded += 1;
        if PASSWORD.is_match(raw_line) {
            bail!(tr!(
                "Paste only the visible profile text without sign-in fields.",
                "Bitte nur den sichtbaren Profiltext ohne Anmeldefelder einfügen."
            ));
        }
        let safe = public_links(raw_line);
        if safe.len() != raw_line.len()
            && (safe.trim().is_empty()
                || field(&safe.trim().trim_end_matches(':').to_lowercase()).is_some())
        {
            header.pending = None;
            continue;
        }
        let row = clean(&safe);
        let line = visible(&row);
        let plain = line.trim_start_matches('#').trim();
        let key = plain.trim_end_matches(':').trim_end().to_lowercase();
        let item = std::mem::take(&mut list_marker);
        if area == Section::Body && bullet(line).is_some_and(str::is_empty) {
            list_marker = true;
            continue;
        }
        if END.is_match(&key) {
            out.excluded += lines.filter(|s| !s.is_empty()).count();
            break;
        }
        let (label, rest) = plain.split_once(':').unwrap_or((plain, ""));
        let title = label.trim();
        let title_key = title.to_lowercase();
        if skip_card(&title_key) {
            area = Section::Skip;
            header.pending = None;
            continue;
        }
        if !plain.chars().any(char::is_alphanumeric)
            || MENU.is_match(&key)
            || line == previous
            || (area == Section::Header
                && plain.len() < 8
                && plain.bytes().all(|c| c.is_ascii_digit()))
            || (key == "datenschutz" && area != Section::Body)
        {
            continue;
        }
        let mut content = line;
        if title.len() <= 120
            && let Some(found) = section(&title_key)
        {
            // Inside posts and job preferences, inline fields such as
            // “Skills: Docker” and “Company” describe the card, not the CV.
            if area == Section::Skip
                && (found != Section::Body
                    || !rest.trim().is_empty()
                        && !matches!(
                            title_key.as_str(),
                            "ich biete"
                                | "berufserfahrung"
                                | "werdegang"
                                | "ausbildung"
                                | "experience"
                                | "work experience"
                                | "employment history"
                                | "about"
                                | "info"
                        )
                    || matches!(
                        title_key.as_str(),
                        "employer" | "arbeitgeber" | "company" | "firma"
                    ))
            {
                continue;
            }
            area = found;
            career |= area == Section::Body;
            header.pending = None;
            append(&mut out.text, &format!("## {title}"), true);
            previous = line.into();
            gap = false;
            if rest.trim().is_empty() {
                out.excluded -= 1;
                continue;
            }
            content = rest.trim();
        } else if area == Section::Skip {
            continue;
        }
        if area == Section::Header && !career {
            if let Some(kind) = field(&key) {
                header.pending = Some((plain.trim_end_matches([':', '*', ' ']).into(), kind));
                continue;
            }
            let formatted = header.read(
                &mut out,
                content.trim_start_matches("# "),
                lines.clone().next(),
            );
            append(&mut out.text, &formatted, gap);
        } else {
            if area == Section::Body
                && content.chars().any(char::is_alphabetic)
                && !super::LINKS.is_match(content)
            {
                evidence = true;
            }
            if item || bullet(content).is_some() {
                let body = bullet(content).unwrap_or(content);
                // A bullet between “Keine Erfahrung mit” and the wrapped
                // skill would turn a denial into positive skill evidence.
                let before = format!("{previous}\n");
                if super::denied(&before, before.len(), before.len()) {
                    append(&mut out.text, body, gap);
                } else {
                    append(&mut out.text, &format!("• {body}"), gap);
                }
                if item {
                    out.excluded -= 1;
                }
            } else {
                append(&mut out.text, content, gap);
            }
        }
        previous = line.into();
        gap = false;
        out.excluded -= 1;
    }
    let c = &out.contact;
    if !evidence
        && (c.first.is_empty()
            || c.last.is_empty()
            || (out.headline.is_empty()
                && c.email.is_empty()
                && c.phone.is_empty()
                && out.location.is_empty()))
    {
        bail!(tr!(
            "No profile detected. Paste the visible profile text with experience or skills. A link alone is insufficient.",
            "Kein Profil erkannt. Bitte den sichtbaren Profiltext mit Berufserfahrung oder Kenntnissen einfügen. Ein Link allein reicht nicht."
        ));
    }
    if out.text.len() > MAX_TEXT {
        bail!(tr!(
            "Processed text too long. Paste up to 2 MB.",
            "Der aufbereitete Text ist zu lang. Bitte höchstens 2 MB einfügen."
        ));
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cv::{self, Style};

    #[test]
    fn required_password_fields_are_rejected_before_combining_form_columns() {
        for field in [
            "Password *\nPrivateValue",
            "Passwort bestätigen: PrivateValue",
            "Password confirmation: PrivateValue",
            "Passwort : PrivateValue",
            "Kennwort\tPrivateValue",
            "Confirm Password (required)\nPrivateValue",
            "Email\tuser@example.invalid\tPassword\tPrivateValue",
        ] {
            let raw = format!(
                "MyGreenhouse\nFirst name: Ina\nLast name: Probe\nEmail: user@example.invalid\n{field}\nSkills: Rust"
            );
            let error = parse(&raw).unwrap_err().to_string();
            assert!(error.contains("Anmeldefelder"), "{field}");
            assert!(!error.contains("PrivateValue"));
        }
    }

    #[test]
    fn a_private_link_without_a_scheme_is_excluded_and_refused_at_review() {
        for link in [
            "my.greenhouse.io/profile?token=PrivateValue",
            "example.invalid?value=PrivateValue",
            "jobs.example.invalid/page#PrivateValue",
        ] {
            let raw = format!("MyGreenhouse\nWebsite: {link}\nExperience\nPython");
            assert!(!parse(&raw).unwrap().text.contains("PrivateValue"));
            let error = validate(&raw).unwrap_err();
            assert!(!error.to_string().contains("PrivateValue"));
        }
    }

    #[test]
    fn private_links_never_survive_in_the_cv_text_or_consume_the_next_row() {
        let p = parse("MyGreenhouse\nWebsite\nhttps://user:PrivateValue@example.invalid\nIna Probe\nSoftwareentwicklerin\nWebsite: https://example.invalid/?access=PrivateValue\nSkills: Rust\nProjekt https://example.invalid/#PrivateValue\nwww.example.invalid/?value=PrivateValue").unwrap();
        assert!(p.contact.website.is_empty());
        assert!(!p.text.contains("PrivateValue"));
        assert_eq!(p.contact.first, "Ina");
        assert!(p.text.contains("Projekt") && p.text.contains("Rust"));
    }

    #[test]
    fn linkedin_title_still_identifies_the_name_after_feed_and_toolbar_labels() {
        let p = parse("LinkedIn\nNeue Beiträge im Feed\nZur mobilen Version wechseln\nIna Probe • Sie\nSoftwareentwicklerin\nKöln, Deutschland\nBerufserfahrung\nRust").unwrap();
        assert_eq!(p.contact.first, "Ina");
        assert_eq!(p.contact.last, "Probe");
        assert_eq!(p.headline, "Softwareentwicklerin");
        assert!(!p.text.contains("Beiträge im Feed") && !p.text.contains("• Sie"));
    }

    #[test]
    fn an_empty_greenhouse_form_is_not_a_cv() {
        for fields in [
            "Education\nAdd education",
            "Work experience\nAdd your work experience\nSkills\nAdd skill",
            "Ausbildung\nAusbildung hinzufügen\nBerufserfahrung\nBerufserfahrung bearbeiten",
        ] {
            let raw = format!(
                "MyGreenhouse\nPersonal information\nFirst name\nLast name\nResume\nUpload resume\nNo file chosen\n{fields}"
            );
            assert!(parse(&raw).is_err(), "{fields}");
        }
    }

    #[test]
    fn greenhouse_table_columns_keep_each_value_with_its_label() {
        let p = parse("MyGreenhouse\nFirst name *\tIna\tLast name\tProbe\nJob title\tSoftware Engineer\tLocation\tVienna\nEmail\tina@example.invalid\tPhone\t+1 202 555 0100\nExperience\nDevelopment").unwrap();
        assert_eq!(p.contact.first, "Ina");
        assert_eq!(p.contact.last, "Probe");
        assert_eq!(p.headline, "Software Engineer");
        assert_eq!(p.location, "Vienna");
        assert_eq!(p.contact.email, "ina@example.invalid");
        assert_eq!(p.contact.phone, "+1 202 555 0100");
    }

    #[test]
    fn inline_job_wishes_activity_and_card_fields_are_not_cv_evidence() {
        for card in [
            "Ich suche: Docker",
            "Ich suche\tDocker",
            "Aktivitäten: Docker",
            "Job preferences: Docker",
            "Ich suche\nKenntnisse: Docker",
            "Activity\nCompany: Test\nSkills: Docker",
        ] {
            let p = parse(&format!(
                "XING\nIch biete: Rust\n{card}\nWerdegang\nEntwicklerin"
            ))
            .unwrap();
            assert_eq!(cv::skills(&p.text), ["Rust"], "{card}");
            assert!(p.text.contains("Entwicklerin"));
        }
        let inline = parse("XING\nIch suche: Docker\nIch biete: Rust").unwrap();
        assert_eq!(cv::skills(&inline.text), ["Rust"]);
        let tabbed = parse("XING\nIch biete\tRust\nKenntnisse:\tSQL\nIch suche\tDocker").unwrap();
        assert_eq!(cv::skills(&tabbed.text), ["Rust", "SQL"]);
        assert!(tabbed.text.contains("## Kenntnisse\nSQL"));
    }

    #[test]
    fn xing_suggested_profiles_cannot_reopen_a_skill_section() {
        let p = parse(
            "XING\nIch biete\nRust\nWeitere interessante Profile\nAndere Person\nKenntnisse\nJava",
        )
        .unwrap();
        assert_eq!(cv::skills(&p.text), ["Rust"]);
        assert!(!p.text.contains("Andere Person"));
    }

    #[test]
    fn a_wrapped_denial_applies_across_a_copied_bullet() {
        for item in ["•\nDocker", "• Docker", "- Docker"] {
            let p = parse(&format!(
                "LinkedIn\nInfo\nKeine Erfahrung mit\n{item}\nKenntnisse\nRust"
            ))
            .unwrap();
            assert!(p.text.contains("Keine Erfahrung mit\nDocker"));
            assert_eq!(cv::skills(&p.text), ["Rust"]);
        }
    }

    #[test]
    fn linkedin_whole_page_keeps_denials_and_discards_other_peoples_work() {
        let p = parse(
            "0 Benachrichtigungen insgesamt
Zur Suche
Zum Hauptinhalt
Tastaturkurzbefehle
Navigationsmenü schließen
Start
Ihr Netzwerk
Jobs
Nachrichten
Mitteilungen
Ich
Für Unternehmen
Lina\u{a0}Pru\u{308}fstein
Lina Prüfstein
Sie/Ihr
Softwareentwicklerin bei Testlabor
Köln, Nordrhein-Westfalen, Deutschland · Kontaktinfo
500+ Kontakte
Profil ergänzen
Vorschläge für Sie
Nur für Sie sichtbar
Lernen Sie SQL
Analysen
99 Profilaufrufe
InfoInfo
Keine Erfahrung mit
Docker, Kubernetes oder Terraform
Aktivitäten
Gefällt mir: Java
Berufserfahrung
Berufserfahrung
Logo von Testlabor
Softwareentwicklerin
Softwareentwicklerin
Testlabor
Juni 2020 – heute
- Entwicklung mit Ru\u{200b}st
Kenntnisse
PostgreSQL
Alle 12 Kenntnisse anzeigen
Weitere Profile für Sie
Carl Probe
Python
Berufserfahrung
Go
LinkedIn Corporation © 2026",
        )
        .unwrap();
        assert_eq!(p.source, "LinkedIn");
        assert_eq!(p.contact.first, "Lina");
        assert_eq!(p.contact.last, "Prüfstein");
        assert_eq!(p.headline, "Softwareentwicklerin bei Testlabor");
        assert_eq!(p.location, "Köln, Nordrhein-Westfalen, Deutschland");
        assert!(p.contact.city.is_empty() && p.contact.phone.is_empty());
        assert_eq!(p.text.matches("Berufserfahrung").count(), 1);
        assert!(p.text.contains("## Info\nKeine Erfahrung mit\nDocker"));
        assert!(p.text.contains("Softwareentwicklerin\nTestlabor"));
        assert!(!p.text.contains("Carl") && !p.text.contains("Netzwerk"));
        assert!(p.excluded > 20);
        assert_eq!(cv::skills(&p.text), ["Rust", "PostgreSQL"]);
        let blocks = cv::blocks(&p.text);
        assert!(matches!(blocks[0].style, Style::Heading(1)));
        assert!(blocks.iter().any(|b| matches!(b.style, Style::Bullet)));
    }

    #[test]
    fn english_linkedin_skips_the_feed_and_ends_before_recommendations() {
        let p = parse(
            "LinkedIn
Skip to search
Skip to main content
Home
My Network
Jobs
Messaging
Notifications
Me
For Business
Toni Example
They/Them
Senior Software Engineer
Vienna, Austria · Contact info
1,345 followers
500+ connections
Add profile section
https://www.linkedin.com/in/example-fictitious
About
No experience with Python
Activity
Java
Experience
Engineer
Location: Berlin
Contact
Phone: +1 202 555 0100
Email: hr@example.invalid
Skills
Rust
People you may know
Skills
Docker",
        )
        .unwrap();
        assert_eq!(p.headline, "Senior Software Engineer");
        assert_eq!(
            p.contact.website,
            "https://www.linkedin.com/in/example-fictitious"
        );
        assert_eq!(p.location, "Vienna, Austria");
        assert!(p.contact.phone.is_empty() && p.contact.email.is_empty());
        assert_eq!(cv::skills(&p.text), ["Rust"]);
    }

    #[test]
    fn xing_skips_wishes_but_keeps_skills_and_work_history() {
        let p = parse(
            "XING
Startseite
Mein Netzwerk
Jobs
Nachrichten
Mein Profil
Mia von Prüfland
Angestellt, Entwicklerin, Beispiel GmbH
Zürich, Schweiz
Kontakt hinzufügen
Ich biete
Python
Ich suche
Docker
Werdegang
Berufserfahrung von Mia von Prüfland
Entwicklerin
2020 – heute
Ausbildung
Beispielschule
Sprachen
Deutsch
Ähnliche Profile
Nora Muster
SQL",
        )
        .unwrap();
        assert_eq!(p.source, "XING");
        assert_eq!(p.contact.last, "von Prüfland");
        assert_eq!(p.location, "Zürich, Schweiz");
        assert!(p.text.contains("## Werdegang"));
        assert!(p.text.contains("## Sprachen\nDeutsch"));
        assert!(!p.text.contains("Docker") && !p.text.contains("Nora"));
    }

    #[test]
    fn greenhouse_labels_across_rows_and_tabs_only_suggest_applicant_fields() {
        let p = parse(
            "MyGreenhouse
My applications
My profile
Personal information
First name *
Zoe
Last name\tO’Example
Email address:
zoe+test@example.invalid
Phone number
+1 (202) 555-0101
Location: Example City
Current job title: Systems Engineer
Website: https://example.invalid/zoe
Save
Employment history
Location: Someplace else
Phone: +1 (202) 555-0100
Email: hr@example.invalid
Company: Test Inc.
Education
Test Academy
Skills: Rust, SQL
Recommended jobs
Java Developer",
        )
        .unwrap();
        assert_eq!(p.source, "Greenhouse");
        assert_eq!(p.contact.first, "Zoe");
        assert_eq!(p.contact.last, "O’Example");
        assert_eq!(p.contact.email, "zoe+test@example.invalid");
        assert_eq!(p.contact.phone, "+1 (202) 555-0101");
        assert_eq!(p.contact.website, "https://example.invalid/zoe");
        assert_eq!(p.headline, "Systems Engineer");
        assert_eq!(p.location, "Example City");
        assert!(p.text.contains("First name: Zoe\nLast name: O’Example"));
        assert!(p.text.contains("## Skills\nRust, SQL"));
        assert!(!p.text.contains("Java"));
    }

    #[test]
    fn plain_cv_preserves_repeated_employers_and_explicit_address() {
        let p = parse("\u{feff}Lebenslauf\r\n# Pia Übung\r\nStraße: Beispielweg 0\r\nPLZ Ort: 00000 Musterort\r\n\r\n## Berufserfahrung\rWerk A\r2024\rWerk B\r2021\rWerk A\r2019\r\nKenntnisse: Rust").unwrap();
        assert_eq!(p.source, "Text");
        assert_eq!(p.contact.first, "Pia");
        assert_eq!(p.contact.street, "Beispielweg 0");
        assert_eq!(p.contact.city, "00000 Musterort");
        assert_eq!(p.text.matches("Werk A").count(), 2);
        assert!(p.text.contains("\n\n## Berufserfahrung\nWerk A"));
        assert_eq!(p.excluded, 0);
    }

    #[test]
    fn adjacent_contact_fields_and_wrapped_list_items_survive() {
        let p = parse("LinkedIn\n0\nMark Übung\nE-Mail: post@example.invalid | Mobil: +1 202 555 0100\nKenntnisse\n•\nDatenschutz\n•\nKeine Erfahrung mit Python").unwrap();
        assert_eq!(p.contact.first, "Mark");
        assert_eq!(p.contact.email, "post@example.invalid");
        assert_eq!(p.contact.phone, "+1 202 555 0100");
        assert!(
            p.text
                .contains("• Datenschutz\n• Keine Erfahrung mit Python")
        );
        assert_eq!(cv::skills(&p.text), ["Datenschutz"]);
        assert_eq!(p.excluded, 2);
    }

    #[test]
    fn counters_dates_links_and_employer_contacts_are_not_personal_details() {
        let p = parse("Greenhouse\n123456789 followers\n01/2020-03/2022\nWebsite: https://user@example.invalid\nWork experience\nTest Ltd\nLocation: Vienna\nTel.: +1 202 555 0102\nhr@example.invalid").unwrap();
        assert_eq!(p.contact, Contact::default());
        assert!(p.location.is_empty() && p.headline.is_empty());
        assert!(!p.text.contains("followers"));
    }

    #[test]
    fn rejects_menu_login_links_and_oversized_input_without_echoing_private_text() {
        for text in [
            "",
            "\u{2060} • …",
            "https://www.linkedin.com/in/example-fictitious",
            "XING\nhttps://www.xing.com/profile/example-fictitious",
            "LinkedIn\nHome\nMy Network\nJobs\nMessaging\nNotifications\nMe\nProfile",
            "XING\nAnmelden\nRegistrieren\nPasswort vergessen?",
            "MyGreenhouse\nEmail\nprivate@example.invalid\nPassword\nSign in",
            "Profil\nKenntnisse\nBerufserfahrung\nMehr anzeigen",
            "About\nhttps://example.invalid",
            "About\nlinkedin.com/in/example-fictitious",
        ] {
            assert!(
                !parse(text)
                    .unwrap_err()
                    .to_string()
                    .contains("private@example.invalid")
            );
        }
        let limit = "x".repeat(MAX_TEXT);
        assert!(
            parse(&format!("Info\n{limit}"))
                .unwrap_err()
                .to_string()
                .contains("2 MB")
        );
        let long = parse(&format!("Info\n{}\nSkills: Rust", &limit[..100_000])).unwrap();
        assert!(long.text.ends_with("## Skills\nRust"));
    }

    #[test]
    fn copied_lists_keep_the_denial_until_a_new_section() {
        for heading in [
            "Keine Erfahrung mit:",
            "Keine Erfahrung mit",
            "No experience with:",
        ] {
            for items in ["• Docker\n• SQL", "•\nDocker\n•\nSQL", "- Docker\n- SQL"] {
                let p = parse(&format!(
                    "LinkedIn\nInfo\n{heading}\n{items}\nKenntnisse\nRust"
                ))
                .unwrap();
                assert!(p.text.contains("Docker") && p.text.contains("SQL"));
                assert_eq!(cv::skills(&p.text), ["Rust"], "{}", p.text);
                assert!(cv::skill_source(&p.text, "SQL").is_none());
            }
        }
    }
}
