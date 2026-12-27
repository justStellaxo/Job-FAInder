use super::{Batch, adzuna, feeds, posting as schema, xml};
use crate::Job;
use crate::model::{Metadata, Mode};
use anyhow::{Result, anyhow};
use chrono::{DateTime, Local, NaiveDate};
use regex::Regex;
use scraper::Html;
use serde_json::Value;
use std::sync::LazyLock;
use url::Url;

pub(super) const CHANGED: &str = "Antwort nicht lesbar. Der Anbieter hat eine Störung oder sein Format geändert; später erneut versuchen.";

pub(super) struct Page {
    /// Value of the provider's paging parameter for the next page.
    pub next: Option<String>,
    /// Number of matching jobs according to the provider.
    pub total: Option<i64>,
    /// The page only repeated known jobs.
    pub repeated: bool,
}

/// Adds one response to the batch. A malformed response leaves it unchanged.
pub(super) fn read(source: &str, board: &str, body: &str, batch: &mut Batch) -> Result<Page> {
    let body = body.trim_start_matches('\u{feff}');
    let data: Value = match source {
        "Personio" | "Teamtailor" | "We Work Remotely" => xml::read(source, body)?,
        "softgarden" => schema::feed(body)?,
        "Adzuna" => adzuna::read(board, body)?,
        source if feeds::NAMES.contains(&source) => feeds::read(source, body)?,
        _ => serde_json::from_str(body).map_err(|_| anyhow!(CHANGED))?,
    };
    let entries = match source {
        "Lever" | "Lever EU" | "Remote OK" | "Personio" | "Teamtailor" | "We Work Remotely" => {
            &data
        }
        "SmartRecruiters" => &data["content"],
        "Recruitee" => &data["offers"],
        "Arbeitnow" | "Pinpoint" => &data["data"],
        "SearXNG" => &data["results"],
        _ => &data["jobs"],
    };
    let rows = entries.as_array().ok_or_else(|| anyhow!(CHANGED))?;
    let employer = text(&data, &["name"]);
    let today = Local::now().date_naive().to_string();
    let before = batch.repeated;
    let mut count = 0;
    for (index, row) in rows.iter().enumerate() {
        // Only Remote OK prefixes its feed with a terms notice.
        if source == "Remote OK"
            && index == 0
            && !text(row, &["legal"]).is_empty()
            && external_id(row).is_none()
        {
            continue;
        }
        count += 1;
        let Some(job) = posting(source, board, employer, row) else {
            batch.rejected += 1;
            continue;
        };
        if !batch.seen.insert(job.listing_id().into_owned()) {
            batch.repeated += 1;
            if source == "SearXNG"
                && !career_guide(&job)
                && super::web_jobs::is_listing(&job.url, &job.title, &job.description)
                && active(row, &job.details.expires, &today)
            {
                batch.web_alternatives.push(job);
            }
        } else if source == "SearXNG" && career_guide(&job) {
            batch.guides += 1;
        } else if source == "SearXNG"
            && !super::web_jobs::is_listing(&job.url, &job.title, &job.description)
        {
            batch.directories += 1;
        } else if !active(row, &job.details.expires, &today) {
            batch.inactive += 1;
            if super::BOARDS.contains(&source) {
                batch
                    .closed
                    .insert(job.listing_id().into_owned(), job.details.expires);
            }
        } else {
            batch.jobs.push(job);
        }
    }
    batch.loaded += count;
    if let Some(engines) = data["unresponsive_engines"].as_array() {
        for engine in engines {
            let part = |i: usize| -> String {
                let raw = engine[i].as_str().unwrap_or("ohne Angabe");
                raw.chars().take(60).collect()
            };
            batch.engines.insert(part(0), part(1));
        }
    }
    let total = [
        &data["totalFound"],
        &data["totalCount"],
        &data["total-job-count"],
        &data["meta"]["total"],
    ]
    .into_iter()
    .find_map(number);
    let cursor = |value: &Value| {
        value
            .as_str()
            .filter(|s| !s.is_empty())
            .map(ToOwned::to_owned)
    };
    let next = match source {
        "SmartRecruiters" => (count > 0 && total.is_some_and(|n| n > batch.loaded as i64))
            .then(|| batch.loaded.to_string()),
        // The full feed page holds 100 entries and does not state a total.
        "Teamtailor" => (count >= 100).then(|| batch.loaded.to_string()),
        "Arbeitnow" => cursor(&data["links"]["next"]).map(|_| (batch.pages + 2).to_string()),
        "Jobicy" | "Himalayas" => cursor(&data["nextCursor"]),
        source if feeds::NAMES.contains(&source) => feeds::next(source, count, batch.loaded),
        "SearXNG" => (count > 0).then(|| (batch.pages + 2).to_string()),
        _ => None,
    };
    Ok(Page {
        next,
        total,
        repeated: count > 0 && batch.repeated - before == count,
    })
}

/// Skip reference pages only in web search. A real job can mention pay,
/// training and duties in the snippet, so only inspect the URL and headline.
fn career_guide(job: &Job) -> bool {
    let Ok(url) = Url::parse(&job.url) else {
        return false;
    };
    let host = url.host_str().unwrap_or_default().trim_end_matches('.');
    let domain =
        |name: &str| host == name || host.strip_suffix(name).is_some_and(|s| s.ends_with('.'));
    if domain("wikipedia.org")
        || domain("wiktionary.org")
        || domain("berufenet.arbeitsagentur.de")
        || domain("arbeitsagentur.de")
            && url
                .path()
                .split('/')
                .any(|p| p.eq_ignore_ascii_case("berufenet"))
    {
        return true;
    }

    static VACANCY: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r"\b(?:stellenangebot\w*|stellenausschreibung\w*|jobs?|jetzt bewerben|gesucht|[mwdfx]\s*[/|:]\s*[mwdfx])\b").unwrap()
    });
    static GUIDE: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r"\b(?:was macht (?:ein|eine|man)|was verdient (?:ein|eine|man)|wie wird man|berufsbild|berufslexikon)\b").unwrap()
    });
    let title = job.title.to_lowercase();
    (GUIDE.is_match(&title)
        || title.contains("aufgaben")
            && title.contains("gehalt")
            && (title.contains("ausbildung") || title.contains("bewerbung")))
        && !VACANCY.is_match(&title)
}

fn text<'a>(row: &'a Value, keys: &[&str]) -> &'a str {
    keys.iter()
        .filter_map(|&key| row[key].as_str())
        .map(str::trim)
        .find(|s| !s.is_empty())
        .unwrap_or_default()
}

fn active(row: &Value, expires: &str, today: &str) -> bool {
    row["isListed"] != false
        && !matches!(
            text(row, &["status"]).to_ascii_lowercase().as_str(),
            "draft" | "archived" | "closed" | "expired"
        )
        // The deadline day itself still counts; unknown dates stay open.
        && (expires.is_empty() || expires >= today)
}

fn number(value: &Value) -> Option<i64> {
    value
        .as_i64()
        .or_else(|| value.as_str()?.trim().parse().ok())
}

fn plain(value: &str) -> String {
    fn visible(html: &str) -> String {
        let doc = Html::parse_fragment(html);
        let mut out = String::new();
        for node in doc.root_element().descendants() {
            if node.value().as_element().is_some_and(|e| {
                matches!(
                    e.name(),
                    "li" | "p"
                        | "br"
                        | "div"
                        | "section"
                        | "tr"
                        | "h1"
                        | "h2"
                        | "h3"
                        | "h4"
                        | "h5"
                        | "h6"
                )
            }) {
                out.push('\n');
            }
            if let Some(text) = node.value().as_text()
                && !node.ancestors().any(|p| {
                    p.value()
                        .as_element()
                        .is_some_and(|e| matches!(e.name(), "script" | "style" | "template"))
                })
            {
                out.push(' ');
                out.push_str(&text.text);
            }
        }
        out
    }
    let mut value = value.to_owned();
    if value.contains(['<', '&']) {
        // Greenhouse may send an entire HTML fragment as escaped text.
        let escaped = value.contains("&lt;");
        value = visible(&value);
        if escaped && value.contains('<') {
            value = visible(&value);
        }
    }
    // A refusal in the next paragraph must not cancel an offered benefit.
    value
        .lines()
        .map(|line| line.split_whitespace().collect::<Vec<_>>().join(" "))
        .filter(|line| !line.is_empty())
        .collect::<Vec<_>>()
        .join("\n")
}

fn sections(parts: Vec<&str>) -> Vec<String> {
    parts
        .into_iter()
        .map(plain)
        .filter(|s| !s.is_empty())
        .collect()
}

fn description_sections(source: &str, row: &Value) -> Vec<String> {
    if source == "Personio"
        && let Some(parts) = row["description"].as_array()
    {
        return sections(parts.iter().filter_map(Value::as_str).collect());
    }
    if source == "Pinpoint" {
        let keys = [
            "description",
            "key_responsibilities_header",
            "key_responsibilities",
            "skills_knowledge_expertise_header",
            "skills_knowledge_expertise",
            "benefits_header",
            "benefits",
        ];
        let parts: Vec<_> = keys.iter().filter_map(|&key| row[key].as_str()).collect();
        return sections(parts);
    }
    if source.starts_with("Lever") {
        let mut parts = vec![
            text(row, &["openingPlain", "opening"]),
            text(
                row,
                &["descriptionBodyPlain", "descriptionPlain", "description"],
            ),
        ];
        if let Some(lists) = row["lists"].as_array() {
            for list in lists {
                parts.extend([text(list, &["text"]), text(list, &["content"])]);
            }
        }
        parts.push(text(row, &["additionalPlain", "additional"]));
        return sections(parts);
    }
    if source == "Recruitee" {
        return vec![plain(&format!(
            "{}\n{}",
            text(row, &["description"]),
            text(row, &["requirements"])
        ))];
    }
    vec![plain(text(
        row,
        &[
            "descriptionPlain",
            "jobDescription",
            "description",
            "content",
            "snippet",
            "descriptionHtml",
        ],
    ))]
}

fn primary_location(row: &Value) -> String {
    if let Some(places) = row["locations"].as_array() {
        let names = places
            .iter()
            .filter(|p| p["hidden"] != true)
            .map(|p| {
                let city = text(p, &["city", "name"]);
                let country = text(p, &["country"]);
                match (city, country) {
                    ("", "") => p.as_str().unwrap_or_default().to_owned(),
                    ("", name) | (name, "") => name.to_owned(),
                    _ => format!("{city}, {country}"),
                }
            })
            .filter(|s| !s.is_empty())
            .collect::<Vec<_>>();
        if !names.is_empty() {
            return names.join("; ");
        }
    }
    for place in [
        &row["categories"]["location"],
        &row["location"],
        &row["jobGeo"],
        &row["candidate_required_location"],
        &row["locationRestrictions"],
    ] {
        let name = match place {
            Value::Array(list) => list
                .iter()
                .map(|p| p.as_str().unwrap_or_else(|| text(p, &["name", "city"])))
                .filter(|s| !s.is_empty())
                .collect::<Vec<_>>()
                .join(", "),
            Value::String(name) => name.clone(),
            _ => text(place, &["fullLocation", "name", "city"]).to_owned(),
        };
        if !name.trim().is_empty() {
            return name;
        }
    }
    String::new()
}

fn location(row: &Value) -> String {
    // Lever and Ashby may list further sites even without a primary location.
    let primary = primary_location(row);
    let others = [
        &row["categories"]["allLocations"],
        &row["secondaryLocations"],
    ];
    if !others.iter().any(|value| value.is_array()) {
        return primary;
    }
    let mut names = primary
        .split("; ")
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .collect::<Vec<_>>();
    for other in others.into_iter().filter_map(Value::as_array).flatten() {
        let other = other
            .as_str()
            .unwrap_or_else(|| text(other, &["location"]))
            .trim();
        if !other.is_empty() && !names.contains(&other) {
            names.push(other);
        }
    }
    names.join("; ")
}

// Structured workplace data takes priority over keywords.
fn work_mode(source: &str, row: &Value, title: &str, location: &str, description: &str) -> Mode {
    let mode = text(row, &["workplaceType", "remoteStatus", "workplace_type"]).to_lowercase();
    if row["hybrid"] == true || row["location"]["hybrid"] == true || mode.contains("hybrid") {
        return Mode::Hybrid;
    }
    if matches!(mode.as_str(), "on-site" | "onsite" | "no_remote" | "none") {
        return Mode::Onsite;
    }
    if matches!(
        source,
        "Jobicy" | "Remote OK" | "Remotive" | "We Work Remotely" | "Himalayas"
    ) || row["location"]["remote"] == true
        || mode.contains("remote")
        || ["remote", "isRemote", "telecommuting"]
            .iter()
            .any(|&key| row[key] == true)
    {
        return Mode::Remote;
    }
    // A missing flag is not an explicit office requirement. Always read the
    // description, keeping it separate from the title, place and contract.
    let commitment = text(&row["categories"], &["commitment"]);
    Mode::detect(&format!("{title}\n{location}\n{commitment}\n{description}"))
}

fn external_id(row: &Value) -> Option<String> {
    ["id", "internal_job_id", "guid", "shortcode", "slug"]
        .iter()
        .find_map(|&k| match &row[k] {
            Value::String(id) if !id.trim().is_empty() => Some(id.trim().into()),
            Value::Number(id) if id.is_i64() || id.is_u64() => Some(id.to_string()),
            _ => None,
        })
}

fn date(value: &Value) -> Option<String> {
    if let Some(ts) = number(value) {
        let seconds = if ts > 100_000_000_000 { ts / 1000 } else { ts };
        return (seconds > 0)
            .then(|| DateTime::from_timestamp(seconds, 0))?
            .map(|dt| dt.date_naive().to_string());
    }
    let raw = value.as_str()?.trim();
    if let Ok(dt) = DateTime::parse_from_rfc2822(raw) {
        return Some(dt.date_naive().to_string());
    }
    Some(
        NaiveDate::parse_from_str(raw.get(..10)?, "%Y-%m-%d")
            .ok()?
            .to_string(),
    )
}

/// Greenhouse documents pay_input_ranges for individual postings. Use them
/// when included in the board response, without fetching any detail pages.
fn greenhouse_pay(row: &Value) -> Option<String> {
    fn amount(cents: i64) -> String {
        if cents % 100 == 0 {
            (cents / 100).to_string()
        } else {
            format!("{},{:02}", cents / 100, cents % 100)
        }
    }

    let mut ranges = Vec::new();
    for range in row["pay_input_ranges"].as_array()? {
        let cents = |field: &str| number(&range[field]).filter(|&n| n > 0);
        let value = match (cents("min_cents"), cents("max_cents")) {
            (Some(low), Some(high)) if low > high => continue,
            (Some(low), Some(high)) if low < high => format!("{}–{}", amount(low), amount(high)),
            (Some(fixed), Some(_)) => amount(fixed),
            (Some(low), None) => format!("ab {}", amount(low)),
            (None, Some(high)) => format!("bis {}", amount(high)),
            (None, None) => continue,
        };
        let currency = plain(text(range, &["currency_type"]));
        let currency = if currency.is_empty() {
            "Währung offen"
        } else {
            &currency
        };
        let title = plain(text(range, &["title"]));
        let note = plain(text(range, &["blurb"]));
        // Regions and periods may be explained only in the free text. Never
        // infer a yearly salary from the size of the number.
        let mut line = format!("{value} {currency}");
        if title.is_empty() && note.is_empty() {
            line.push_str(" / Zeitraum offen");
        }
        for detail in [title, note].iter().filter(|s| !s.is_empty()) {
            line.push_str(" · ");
            line.push_str(detail);
        }
        ranges.push(line);
    }
    (!ranges.is_empty()).then(|| ranges.join("\n"))
}

/// Structured pay in the provider's own currency and period. Zero is "not stated".
fn pay(row: &Value) -> Option<String> {
    let [range, salary] = [&row["salaryRange"], &row["salary"]];
    let none = &Value::Null;
    [
        [
            &range["min"],
            &range["max"],
            &range["currency"],
            &range["interval"],
        ],
        [
            &salary["min"],
            &salary["max"],
            &salary["currency"],
            &salary["period"],
        ],
        [
            &row["minSalary"],
            &row["maxSalary"],
            &row["currency"],
            &row["salaryPeriod"],
        ],
        [
            &row["salaryMin"],
            &row["salaryMax"],
            &row["salaryCurrency"],
            &row["salaryPeriod"],
        ],
        [&row["salary_min"], &row["salary_max"], none, none],
    ]
    .into_iter()
    .find_map(|[min, max, currency, period]| {
        let amount = |value: &Value| {
            value
                .as_f64()
                .or_else(|| value.as_str()?.trim().parse().ok())
                .filter(|n| *n > 0. && n.is_finite())
        };
        let amount = match (amount(min), amount(max)) {
            (Some(min), Some(max)) if min != max => format!("{min}–{max}"),
            (Some(both), Some(_)) => both.to_string(),
            (Some(min), None) => format!("ab {min}"),
            (None, Some(max)) => format!("bis {max}"),
            (None, None) => return None,
        };
        let unit = |value: &Value, missing: &str| -> String {
            let name = value.as_str().unwrap_or_default().trim();
            if name.is_empty() { missing } else { name }.into()
        };
        Some(format!(
            "{amount} {} / {}",
            unit(currency, "Währung offen"),
            unit(period, "Zeitraum offen")
        ))
    })
}

/// Experience level in the words of the source.
fn level(row: &Value) -> String {
    let mut names = vec![
        text(&row["experienceLevel"], &["label"]),
        text(
            row,
            &["seniority", "experience", "experience_code", "jobLevel"],
        ),
    ];
    let list = row["seniority"].as_array();
    names.extend(list.into_iter().flatten().filter_map(Value::as_str));
    names.retain(|s| {
        !s.is_empty()
            && !["any", "not applicable", "not_applicable"].contains(&s.to_lowercase().as_str())
    });
    plain(&names.join(", ").replace('_', " "))
}

/// The address from the source, or the only one the text names for applications.
fn email(row: &Value, description: &str) -> String {
    static ADDRESS: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r"(?i)\b[a-z0-9._%+-]+@[a-z0-9-]+(?:\.[a-z0-9-]+)*\.[a-z]{2,}\b").unwrap()
    });
    static PURPOSE: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(concat!(
            r"(?i)\b(?:bewirb dich|bewerben sie sich|bewerbung(?:en|sunterlagen)?|lebenslauf|",
            r"unterlagen|apply|applications?|resum[eé]|cv)\b(?:\s+bitte)?",
            r"(?:\s+(?:per|via|by)\s+e-?mail)?(?:\s+(?:an|to|at)\b\s*:?|\s*:)\s*$"
        ))
        .unwrap()
    });
    static OTHER: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(concat!(
            r"(?i)\b(?:kein(?:e[nrms]?)?|nicht|nie|ohne|nur online|ausschließlich|datenschutz\w*|",
            r"(?:rück)?fragen?|auskunft|widerruf|privacy|no|never|not|don['’]t|questions?|unsubscribe)\b"
        )).unwrap()
    });
    static BOUNDARY: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"[.!?;]\s+|[\r\n]+").unwrap());
    // An address in the structured application contact is stronger than prose.
    let named = text(row, &["mailbox_email", "email"]);
    if ADDRESS.find(named).is_some_and(|m| m.as_str() == named) {
        return named.into();
    }
    // A keyword inside an address is not evidence. Keep it in the same sentence
    // and require an explicit addressee, rather than a nearby mention of applying.
    if !description.contains('@') {
        return String::new();
    }
    let mut found: Option<&str> = None;
    for sentence in BOUNDARY.split(description) {
        let mut addresses = ADDRESS.find_iter(sentence);
        let Some(hit) = addresses.next() else {
            continue;
        };
        if !PURPOSE.is_match(&sentence[..hit.start()]) || OTHER.is_match(sentence) {
            continue;
        }
        let different = |s: &str| !s.eq_ignore_ascii_case(hit.as_str());
        if found.is_some_and(different) || addresses.any(|a| different(a.as_str())) {
            return String::new();
        }
        found = Some(hit.as_str());
    }
    found.unwrap_or_default().into()
}

fn details(source: &str, row: &Value, description: &str) -> Metadata {
    let first_date = |keys: &[&str]| keys.iter().find_map(|k| date(&row[*k])).unwrap_or_default();
    let mut contract = vec![
        text(
            row,
            &[
                "employmentType",
                "job_type",
                "employment_type_text",
                "employment_type",
                "employment_type_code",
            ],
        ),
        text(row, &["schedule"]),
        text(&row["categories"], &["commitment"]),
        text(&row["typeOfEmployment"], &["label"]),
    ];
    for key in ["jobType", "job_types"] {
        contract.extend(
            row[key]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(Value::as_str),
        );
    }
    contract.retain(|v| !v.trim().is_empty());
    let salary = if source == "Greenhouse" {
        greenhouse_pay(row)
    } else {
        None
    }
    .or_else(|| {
        let compensation = &row["compensation"];
        [
            row.get("salary"),
            row.get("salaryRangePlain"),
            row.get("salaryRange"),
            (row["compensation_visible"] == true).then_some(compensation),
            compensation.get("compensationTierSummary"),
            compensation.get("scrapeableCompensationSalarySummary"),
        ]
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .map(plain)
        .find(|s| crate::model::salary::stated(s).is_some())
    })
    .unwrap_or_else(|| plain(&pay(row).unwrap_or_default()));
    let mut language = text(row, &["language", "languageCode"]);
    if language.is_empty() {
        language = text(&row["language"], &["code"]);
    }
    Metadata {
        completed_excerpt: false,
        retained_description: false,
        published: first_date(&[
            "first_published",
            "publishedAt",
            "published_at",
            "published_on",
            "publishedDate",
            "created_at",
            "createdAt",
            "publication_date",
            "pubDate",
            "date",
            "releasedDate",
        ]),
        expires: first_date(&[
            "expiryDate",
            "expires_at",
            "close_at",
            "deadline_at",
            "application_deadline",
        ]),
        language: plain(language),
        contract: plain(&contract.join(", ")),
        salary,
        updated: first_date(&["updated_at", "updatedAt"]),
        level: level(row),
        email: email(row, description),
        inferred_office: false,
    }
}

pub(super) fn posting(source: &str, board: &str, employer: &str, row: &Value) -> Option<Job> {
    let key = external_id(row);
    let url = match source {
        "SmartRecruiters" | "Personio" => {
            let mut url = if source == "Personio" {
                Url::parse(&format!("https://{board}.jobs.personio.de/job/")).ok()?
            } else {
                Url::parse(&format!("https://jobs.smartrecruiters.com/{board}/")).ok()?
            };
            let key = key.as_deref()?;
            if matches!(key, "." | "..") {
                return None;
            }
            url.path_segments_mut().ok()?.pop_if_empty().push(key);
            url.to_string()
        }
        _ => text(
            row,
            &[
                "absolute_url",
                "hostedUrl",
                "jobUrl",
                "careers_url",
                "applicationLink",
                "shortlink",
                "url",
                "applyUrl",
            ],
        )
        .to_owned(),
    };
    // Keep the provider's original spelling for downstream form-URL checks.
    // URL parsing alone can silently remove ambiguous path segments.
    if !url.starts_with("https://") || url.contains('\\') || url.chars().any(char::is_control) {
        return None;
    }
    let parsed = Url::parse(&url).ok()?;
    if !parsed.username().is_empty() || parsed.password().is_some() {
        return None;
    }
    let host = parsed.host_str()?.trim_start_matches("www.");
    let key = if matches!(source, "SearXNG" | "Manuell") {
        parsed.to_string()
    } else {
        key?
    };
    let title = plain(text(
        row,
        &["title", "text", "position", "jobTitle", "name"],
    ));
    let company = [
        text(row, &["company_name", "companyName", "company"]),
        text(&row["company"], &["name"]),
        employer,
        board,
        host,
    ]
    .into_iter()
    .find(|s| !s.is_empty())?;
    let company = plain(company);
    if title.is_empty() || company.is_empty() {
        return None;
    }
    let mut location = plain(&location(row));
    let mut sections = description_sections(source, row);
    // Interpret each field as a separate statement. A restriction on part-time
    // work in one field must not negate home office offered in another.
    let mut description = if sections.len() == 1 {
        sections.pop().unwrap()
    } else {
        sections.join("\n")
    };
    if source == "SearXNG" && location.is_empty() {
        location = super::web_jobs::place(&title, &description).unwrap_or_default();
    }
    let mode = work_mode(source, row, &title, &location, &description);
    let mut details = details(source, row, &description);
    // Keep the compact display for multi-field sources. Unknown modes are
    // evaluated again by Job::settle_mode, which still needs the boundaries.
    if sections.len() > 1 && (mode != Mode::Unknown || source == "Personio") {
        let compact = sections.join(" ");
        // Personio also displays neutral sections compactly. Preserve the
        // boundaries if joining them would turn a conflict into a decision.
        if mode != Mode::Unknown || Mode::from_parts("", &compact) == Mode::Unknown {
            description = compact;
        }
    }
    // Keep Recruitee's default in the raw job, but distinguish it from an explicit
    // onsite requirement. Mode display and filtering only use supported evidence.
    details.inferred_office = source == "Recruitee"
        && row["remote"] == false
        && !description.is_empty()
        && mode == Mode::Unknown;
    let mode = if details.inferred_office {
        Mode::Onsite
    } else {
        mode
    };
    Some(Job {
        details,
        // Neither the source names nor validated board IDs contain ':'.
        id: format!("{source}:{board}:{key}"),
        source: source.to_owned(),
        description: if description.is_empty() {
            title.clone()
        } else {
            description
        },
        title,
        company,
        location,
        url,
        remote: mode == Mode::Remote,
        work_mode: Some(mode),
    })
}
