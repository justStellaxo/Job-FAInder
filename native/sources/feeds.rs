//! Public listing feeds. Keep the provider's listing URL and never fetch a detail page.
//! Usage terms, attribution and sample sizes are documented in docs/feeds.md.

use super::listings::CHANGED;
use anyhow::{Result, anyhow};
use serde_json::{Value, json};
use url::Url;

pub(super) const NAMES: &[&str] = &[
    "Nomado24",
    "Euro Remote Talent",
    "Remote Backend Jobs",
    "Karriere.NRW",
];

/// Neither paged feed returns a total. A full final page triggers the ordinary cap notice.
pub(super) fn next(source: &str, count: usize, loaded: usize) -> Option<String> {
    match source {
        "Nomado24" if count == 100 => Some((loaded / 100 + 1).to_string()),
        "Remote Backend Jobs" if count == 50 => Some(loaded.to_string()),
        _ => None,
    }
}

fn listing(row: &Value, domain: &str) -> Option<String> {
    let link = row["url"].as_str()?;
    let parsed = Url::parse(link).ok()?;
    let host = parsed.host_str()?;
    (host.strip_prefix("www.").unwrap_or(host) == domain).then(|| link.to_owned())
}

fn nomado(row: &Value) -> Value {
    // v1 provides tags and a source credit, but no text of the advert.
    let mut parts = Vec::new();
    if let Some(tags) = row["tags"].as_array() {
        let tags = tags
            .iter()
            .filter_map(Value::as_str)
            .collect::<Vec<_>>()
            .join(", ");
        if !tags.is_empty() {
            parts.push(tags);
        }
    }
    if let Some(origin) = row["source"].as_str().filter(|s| !s.is_empty()) {
        parts.push(format!("Quelle laut Nomado24: {origin}"));
    }
    json!({
        "id": row["slug"],
        "url": listing(row, "nomado24.de"),
        "title": row["title"],
        "company": row["companyName"],
        "location": row["location"],
        "workplaceType": row["workArrangement"],
        "remote": row["remote"].as_bool().filter(|v| *v),
        "language": row["language"],
        "publishedAt": row["publishedAt"],
        "description": parts.join(" · "),
    })
}

fn euro(row: &Value) -> Value {
    let location = row["location"].as_str().unwrap_or_default();
    json!({
        "id": row["id"],
        "url": listing(row, "euroremotetalent.com"),
        "title": row["title"],
        "company": row["company"],
        "location": location,
        "hybrid": location.to_lowercase().contains("hybrid"),
        "remote": true,
        "salary": row["salary"],
        "publishedAt": row["posted_at"],
        // The API permits the excerpt only. Do not copy full text or HTML.
        "description": row["excerpt"],
    })
}

fn backend(row: &Value) -> Value {
    // The API's "link" field goes to the employer. The provider specifies /<id> for attribution.
    let url = row["id"]
        .as_str()
        .filter(|id| {
            !id.is_empty()
                && id
                    .bytes()
                    .all(|c| c.is_ascii_alphanumeric() || matches!(c, b'_' | b'-'))
        })
        .map(|id| format!("https://www.remotebackendjobs.com/{id}"));
    let company = row["company"]["name"]
        .as_str()
        .or_else(|| row["author"].as_str());
    let place = row["location"]
        .as_str()
        .filter(|s| !s.trim().is_empty())
        .or_else(|| row["geoLabel"].as_str());
    json!({
        "id": row["id"],
        "url": url,
        "title": row["title"],
        "company": company,
        "location": place,
        "remote": true,
        "salary": row["salary"],
        "seniority": row["seniority"],
        "publishedAt": row["isoDate"],
        "updatedAt": row["updatedAt"],
        "description": row["contentSnippet"],
    })
}

fn nrw(row: &Value) -> Value {
    static UUID: std::sync::LazyLock<regex::Regex> = std::sync::LazyLock::new(|| {
        regex::Regex::new(r"(?i)^[0-9a-f]{8}(-[0-9a-f]{4}){3}-[0-9a-f]{12}$").unwrap()
    });
    let url = row["uuid"]
        .as_str()
        .filter(|id| UUID.is_match(id))
        .map(|id| format!("https://karriere.nrw/stellenausschreibung/{id}"));
    // A department may publish on behalf of another office.
    let Some(company) = ["contracting_authority", "authority"]
        .iter()
        .filter_map(|&key| row[key].as_str())
        .find(|name| !name.trim().is_empty())
    else {
        return Value::Null;
    };
    json!({
        "id": row["uuid"],
        "url": url,
        "title": row["title"],
        "company": company,
        "location": row["location"],
        "publishedAt": row["published"],
        "expiryDate": row["deadline"],
        "employmentType": (row["jobtype"] == "apprenticeship").then_some("Ausbildung / Studium"),
    })
}

pub(super) fn read(source: &str, body: &str) -> Result<Value> {
    let data: Value = serde_json::from_str(body).map_err(|_| anyhow!(CHANGED))?;
    let (items, convert): (_, fn(&Value) -> Value) = match source {
        "Nomado24" => (&data["data"], nomado),
        "Euro Remote Talent" => (&data["jobs"], euro),
        "Remote Backend Jobs" => (&data, backend),
        "Karriere.NRW" => (&data["items"], nrw),
        _ => return Err(anyhow!(CHANGED)),
    };
    let rows = items.as_array().ok_or_else(|| anyhow!(CHANGED))?;
    let mut page = json!({"jobs": rows.iter().map(convert).collect::<Vec<_>>() });
    if source == "Karriere.NRW" {
        // The API now returns a subset. Preserve the total so collect() marks it incomplete.
        let total = data["count"].as_i64().filter(|&n| n >= rows.len() as i64);
        page["totalCount"] = Value::from(total.ok_or_else(|| anyhow!(CHANGED))?);
    }
    Ok(page)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{Job, Mode};
    use crate::sources::{Batch, FEEDS, listings, policy};

    fn single(source: &str, body: &str) -> Job {
        let mut batch = Batch::default();
        let page = listings::read(source, "latest", body, &mut batch).unwrap();
        assert!(page.next.is_none());
        assert_eq!(batch.jobs.len(), 1);
        batch.jobs.pop().unwrap()
    }

    #[test]
    fn nomado_keeps_the_original_source_and_distinguishes_hybrid() {
        let job = single(
            "Nomado24",
            r#"{"data":[
            {"slug":"test-01","title":"Support","companyName":"Muster","location":"Köln",
             "remote":false,"workArrangement":"hybrid","language":"de","tags":["Service"],
             "source":"Beispielportal","publishedAt":"2026-12-01T10:00:00Z",
             "url":"https://www.nomado24.de/de/remote-jobs/job/test-01"}
        ]}"#,
        );
        assert_eq!(job.company, "Muster");
        assert_eq!(job.location, "Köln");
        assert_eq!(job.mode(), Mode::Hybrid);
        assert_eq!(job.details.published, "2026-12-01");
        assert_eq!(job.details.language, "de");
        assert_eq!(
            job.description,
            "Service · Quelle laut Nomado24: Beispielportal"
        );
    }

    #[test]
    fn euro_keeps_the_provider_url_and_only_the_excerpt() {
        let job = single(
            "Euro Remote Talent",
            r#"{"jobs":[
            {"id":"a","url":"https://euroremotetalent.com/remote-jobs/a?ref=api",
             "title":"Test","location":"Remote (Deutschland)","salary":"50000 EUR",
             "posted_at":"2026-12-20","excerpt":"Kurztext","description_html":"ignorieren"},
            {"id":"b","url":"https://euroremotetalent.com.example.org/b","title":"fremd"}
        ]}"#,
        );
        assert_eq!(
            job.url,
            "https://euroremotetalent.com/remote-jobs/a?ref=api"
        );
        assert_eq!(job.mode(), Mode::Remote);
        assert_eq!(job.details.salary, "50000 EUR");
        assert_eq!(job.details.published, "2026-12-20");
        assert_eq!(job.description, "Kurztext");
    }

    #[test]
    fn backend_links_to_the_provider_and_keeps_country_restrictions() {
        let job = single(
            "Remote Backend Jobs",
            r#"[
            {"id":"xyz","title":"Test","company":{"name":"Beispiel"},"author":"Portal",
             "location":"Germany","geoLabel":"Europe","contentSnippet":"<p>Rust</p>",
             "link":"https://example.org/apply","isoDate":"2026-12-12","updatedAt":"2026-12-20"},
            {"id":"../x","title":"bad id"}
        ]"#,
        );
        assert_eq!(job.url, "https://www.remotebackendjobs.com/xyz");
        assert_eq!(job.company, "Beispiel");
        assert_eq!(job.description, "Rust");
        assert_eq!(job.location, "Germany");
        assert_eq!(job.details.published, "2026-12-12");
        assert_eq!(job.details.updated, "2026-12-20");
    }

    #[test]
    fn feeds_are_cached_and_reject_unexpected_responses() {
        for name in NAMES {
            assert!(FEEDS.contains(name));
            assert!(policy(name).unwrap().minutes >= 60);
            assert!(read(name, r#"{"error":"unavailable"}"#).is_err());
        }
    }
}
