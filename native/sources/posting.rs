//! schema.org `JobPosting`, as published by softgarden and on many career pages. Emits
//! the same row fields as the other sources, so filtering and URL checks stay shared.

use super::listings::CHANGED;
use anyhow::{Result, anyhow};
use serde_json::{Value, json};
use std::collections::HashMap;

#[derive(Default)]
struct Graph<'a> {
    jobs: Vec<&'a Value>,
    organizations: HashMap<&'a str, &'a Value>,
}

/// Every posting in a document, whether single, in a list, a graph or a feed.
fn find<'a>(data: &'a Value, depth: usize, out: &mut Graph<'a>) {
    if depth > 8 || out.jobs.len() >= 1000 {
        return;
    }
    if let Some(list) = data.as_array() {
        list.iter().for_each(|item| find(item, depth + 1, out));
        return;
    }
    if !data.is_object() {
        return;
    }
    let kind = &data["@type"];
    let is = |name: &str| {
        kind == name
            || kind
                .as_array()
                .is_some_and(|list| list.iter().any(|k| k == name))
    };
    if is("JobPosting") || is("https://schema.org/JobPosting") {
        out.jobs.push(data);
        return;
    }
    if (is("Organization") || is("https://schema.org/Organization"))
        && let Some(id) = data["@id"].as_str().filter(|id| !id.is_empty())
    {
        out.organizations.insert(id, data);
    }
    for key in ["@graph", "mainEntity", "itemListElement", "item"] {
        find(&data[key], depth + 1, out);
    }
}

pub(super) fn rows(data: &Value) -> Vec<Value> {
    let mut graph = Graph::default();
    find(data, 0, &mut graph);
    graph
        .jobs
        .into_iter()
        .map(|job| {
            // A JSON-LD @id can refer to another node in the same graph.
            // Never follow it as a URL.
            let employer = &job["hiringOrganization"];
            let mut company = name(employer);
            if company.is_empty()
                && let Some(id) = employer["@id"].as_str()
                && let Some(org) = graph.organizations.get(id)
            {
                company = name(org);
            }
            row(job, company)
        })
        .collect()
}

/// A softgarden feed. Entries without a posting become `null` and count as rejected.
pub(super) fn feed(body: &str) -> Result<Value> {
    let data: Value = serde_json::from_str(body).map_err(|_| anyhow!(CHANGED))?;
    let entries = data["dataFeedElement"]
        .as_array()
        .ok_or_else(|| anyhow!(CHANGED))?;
    let first = |entry: &Value| {
        let Some(mut job) = rows(entry).into_iter().next() else {
            return Value::Null;
        };
        // softgarden puts the timestamp on the DataFeedItem envelope.
        if job["updated_at"].is_null() {
            job["updated_at"] = entry["dateModified"].clone();
        }
        job
    };
    let mut feed = json!({"totalCount": data["numberOfItems"]});
    feed["jobs"] = entries.iter().map(first).collect();
    Ok(feed)
}

/// Text of a property that may be a string, a number, a named object or a list.
fn names(value: &Value) -> Vec<String> {
    match value {
        Value::String(s) if !s.trim().is_empty() => vec![s.trim().into()],
        Value::Number(n) => vec![n.to_string()],
        Value::Array(list) => list.iter().flat_map(names).collect(),
        Value::Object(map) => ["name", "value"]
            .iter()
            .filter_map(|key| map.get(*key))
            .map(names)
            .find(|found| !found.is_empty())
            .unwrap_or_default(),
        _ => vec![],
    }
}

fn name(value: &Value) -> String {
    names(value).into_iter().next().unwrap_or_default()
}

fn place(value: &Value) -> String {
    let address = &value["address"];
    if let Some(address) = address.as_str() {
        return address.trim().into();
    }
    let city = [
        &address["addressLocality"],
        &address["addressRegion"],
        &value["name"],
    ]
    .into_iter()
    .map(name)
    .find(|s| !s.is_empty())
    .unwrap_or_default();
    let postal = name(&address["postalCode"]);
    let locality = if postal.is_empty() || city.split_whitespace().next() == Some(postal.as_str()) {
        city
    } else if city.is_empty() {
        postal
    } else {
        format!("{postal} {city}")
    };
    [locality, name(&address["addressCountry"])]
        .into_iter()
        .filter(|s| !s.is_empty())
        .collect::<Vec<_>>()
        .join(", ")
}

fn places(value: &Value) -> Vec<String> {
    let mut found: Vec<String> = match value {
        Value::Array(list) => list.iter().map(place).collect(),
        value => vec![place(value)],
    };
    found.retain(|s| !s.is_empty());
    found.dedup();
    found
}

fn contract(kind: &str) -> &str {
    match kind.trim_start_matches("https://schema.org/") {
        "FULL_TIME" => "Vollzeit",
        "PART_TIME" => "Teilzeit",
        "CONTRACTOR" => "Freie Mitarbeit",
        "TEMPORARY" => "Befristet",
        "INTERN" => "Praktikum",
        "OTHER" => "",
        kind => kind,
    }
}

fn row(job: &Value, company: String) -> Value {
    let salary = &job["baseSalary"];
    let amount = &salary["value"];
    let amount = if amount.is_object() { amount } else { salary };
    let single = &amount["value"];
    let bound = |key: &str| {
        if amount[key].is_null() {
            single.clone()
        } else {
            amount[key].clone()
        }
    };
    let remote = names(&job["jobLocationType"])
        .iter()
        .any(|kind| kind == "TELECOMMUTE");
    let mut location = places(&job["jobLocation"]);
    if location.is_empty() {
        location = names(&job["applicantLocationRequirements"]);
    }
    let kinds = names(&job["employmentType"]);
    let kinds: Vec<_> = kinds
        .iter()
        .flat_map(|kind| kind.split(','))
        .map(|kind| contract(kind.trim()))
        .filter(|kind| !kind.is_empty())
        .collect();
    let id = name(&job["identifier"]["value"]);
    // A public page can contain several postings with no individual URL.
    // Keep an explicit identifier separate from the feed's URL fallback.
    let page_id = if !id.is_empty() {
        id.clone()
    } else {
        job["identifier"]
            .as_str()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_owned)
            .unwrap_or_else(|| name(&job["@id"]))
    };
    json!({
        "id": if id.is_empty() { name(&job["url"]) } else { id },
        "page_id": page_id,
        "title": name(&job["title"]),
        "company": company,
        "url": name(&job["url"]),
        "description": name(&job["description"]),
        "location": location.join("; "),
        "remoteStatus": if remote { "remote" } else { "" },
        "publishedAt": job["datePosted"],
        "updated_at": job["dateModified"],
        "expires_at": job["validThrough"],
        "employmentType": kinds.join(", "),
        "language": name(&job["inLanguage"]),
        "email": name(&job["applicationContact"]["email"]),
        "salary": {
            "min": bound("minValue"),
            "max": bound("maxValue"),
            "currency": if salary["currency"].is_null() { &job["salaryCurrency"] } else { &salary["currency"] },
            "period": amount["unitText"],
        },
    })
}
