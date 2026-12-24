use super::xml;
use crate::Job;
use crate::model::{Metadata, Mode};
use anyhow::{Result, anyhow};
use chrono::{DateTime, NaiveDate, Utc};
use scraper::Html;
use serde_json::Value;
use std::collections::HashSet;
use url::Url;

pub(super) fn parse(source: &str, board: &str, body: &str) -> Result<Vec<Job>> {
    let body = body.trim_start_matches('\u{feff}');
    let data: Value = match source {
        "Personio" | "Teamtailor" | "We Work Remotely" => xml::read(source, body)?,
        _ => serde_json::from_str(body).map_err(|_| anyhow!("Ungültige JSON-Antwort."))?,
    };
    let entries = match source {
        "Lever" | "Remote OK" | "Personio" | "Teamtailor" | "We Work Remotely" => &data,
        "SmartRecruiters" => &data["content"],
        "Recruitee" => &data["offers"],
        "Arbeitnow" => &data["data"],
        "SearXNG" => &data["results"],
        _ => &data["jobs"],
    };
    let rows = entries
        .as_array()
        .ok_or_else(|| anyhow!("Stellenliste fehlt in der Antwort."))?;
    let employer = text(&data, &["name"]);
    let now = Utc::now().timestamp();
    let mut seen = HashSet::new();
    Ok(rows
        .iter()
        .filter(|row| row.is_object() && active(row, now))
        .filter_map(|row| posting(source, board, employer, row))
        .filter(|job| seen.insert(job.id.clone()))
        .collect())
}

fn text<'a>(row: &'a Value, keys: &[&str]) -> &'a str {
    keys.iter()
        .filter_map(|&key| row[key].as_str())
        .map(str::trim)
        .find(|s| !s.is_empty())
        .unwrap_or_default()
}

fn active(row: &Value, now: i64) -> bool {
    if row.get("legal").is_some()
        || row["isListed"] == false
        || matches!(
            text(row, &["status"]).to_ascii_lowercase().as_str(),
            "draft" | "archived" | "closed"
        )
    {
        return false;
    }
    let expiry = &row["expiryDate"];
    if expiry.is_null() || expiry == "" {
        return true;
    }
    let raw = expiry.as_str().unwrap_or_default();
    expiry
        .as_i64()
        .or_else(|| raw.parse::<i64>().ok())
        .map(|stamp| {
            if stamp > 100_000_000_000 {
                stamp / 1000
            } else {
                stamp
            }
        })
        .or_else(|| {
            DateTime::parse_from_rfc3339(raw)
                .ok()
                .map(|dt| dt.timestamp())
        })
        .or_else(|| {
            NaiveDate::parse_from_str(raw, "%Y-%m-%d")
                .ok()?
                .and_hms_opt(0, 0, 0)
                .map(|dt| dt.and_utc().timestamp())
        })
        .is_some_and(|stamp| stamp > now)
}

fn plain(value: &str) -> String {
    fn visible(html: &str) -> String {
        let doc = Html::parse_fragment(html);
        doc.root_element()
            .descendants()
            .filter_map(|node| {
                let text = node.value().as_text()?;
                let hidden = node.ancestors().any(|p| {
                    p.value()
                        .as_element()
                        .is_some_and(|e| matches!(e.name(), "script" | "style" | "template"))
                });
                (!hidden).then_some(text.text.as_ref())
            })
            .collect::<Vec<&str>>()
            .join(" ")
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
    value.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn description(source: &str, row: &Value) -> String {
    if source == "Lever" {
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
        return plain(&parts.join("\n"));
    }
    plain(text(
        row,
        &[
            "descriptionPlain",
            "jobDescription",
            "description",
            "content",
            "snippet",
            "descriptionHtml",
        ],
    ))
}

fn location(row: &Value) -> String {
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

// Structured workplace data takes priority over keywords.
fn work_mode(source: &str, row: &Value, title: &str, location: &str, description: &str) -> Mode {
    let mode = text(row, &["workplaceType", "remoteStatus"]).to_lowercase();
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
    if row["isRemote"] == false || row["remote"] == false || row["location"]["remote"] == false {
        return Mode::Onsite;
    }
    let mut clues = format!("{title} {location}");
    if matches!(source, "Greenhouse" | "Lever" | "SearXNG") {
        clues.push_str(&format!(
            " {} {description}",
            text(&row["categories"], &["commitment"])
        ));
    }
    Mode::detect(&clues)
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
    if let Some(ts) = value.as_i64() {
        let seconds = if ts > 100_000_000_000 { ts / 1000 } else { ts };
        return Some(
            DateTime::from_timestamp(seconds, 0)?
                .date_naive()
                .to_string(),
        );
    }
    let raw = value.as_str()?;
    if let Ok(dt) = DateTime::parse_from_rfc2822(raw) {
        return Some(dt.date_naive().to_string());
    }
    Some(
        NaiveDate::parse_from_str(raw.get(..10)?, "%Y-%m-%d")
            .ok()?
            .to_string(),
    )
}

fn details(row: &Value) -> Metadata {
    let first_date = |keys: &[&str]| keys.iter().find_map(|k| date(&row[*k])).unwrap_or_default();
    let contract = [
        text(row, &["employmentType", "job_type", "employment_type"]),
        text(row, &["schedule"]),
        text(&row["categories"], &["commitment"]),
        text(&row["typeOfEmployment"], &["label"]),
    ]
    .into_iter()
    .filter(|v| !v.is_empty())
    .collect::<Vec<_>>()
    .join(", ");
    let mut salary = plain(text(row, &["salary", "salaryRangePlain", "salaryRange"]));
    if salary.is_empty() {
        salary = plain(text(
            &row["compensation"],
            &[
                "compensationTierSummary",
                "scrapeableCompensationSalarySummary",
            ],
        ));
    }
    if salary.is_empty() {
        let range = &row["salaryRange"];
        if let (Some(min), Some(max), Some(currency), Some(interval)) = (
            range["min"].as_f64(),
            range["max"].as_f64(),
            range["currency"].as_str(),
            range["interval"].as_str(),
        ) {
            salary = format!("{min}–{max} {currency} / {interval}");
        }
    }
    Metadata {
        published: first_date(&[
            "first_published",
            "publishedAt",
            "created_at",
            "createdAt",
            "publication_date",
            "pubDate",
            "date",
            "releasedDate",
            "pubDateTime",
        ]),
        expires: first_date(&[
            "expiryDate",
            "expires_at",
            "deadline",
            "validThrough",
            "application_deadline",
        ]),
        language: plain(text(row, &["language", "languageCode"])),
        contract: plain(&contract),
        salary,
    }
}

fn posting(source: &str, board: &str, employer: &str, row: &Value) -> Option<Job> {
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
    let key = if source == "SearXNG" {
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
    let location = plain(&location(row));
    let description = description(source, row);
    let mode = work_mode(source, row, &title, &location, &description);
    Some(Job {
        details: details(row),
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
