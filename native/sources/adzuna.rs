//! Adzuna search with the user's own access. The key is stored only in the Windows
//! credential store and never appears in messages: `Key` has no `Debug`, and request
//! addresses are not part of any error.

use super::listings::CHANGED;
use anyhow::{Result, anyhow, ensure};
use serde_json::{Value, json};
use std::path::Path;
use std::sync::Mutex;
use url::Url;

pub const COUNTRIES: &[(&str, &str)] = &[
    ("de", "Deutschland"),
    ("at", "Österreich"),
    ("ch", "Schweiz"),
];
const MINUTE: usize = 25;
const DAY: usize = 250;
// This prefix also identifies estimates in existing profiles and application snapshots.
pub const ESTIMATE: &str = "geschätzt von Adzuna Jobsworth: ";

#[derive(Clone)]
pub struct Key {
    id: String,
    key: String,
}

impl Key {
    pub fn new(id: &str, key: &str) -> Result<Self> {
        let [id, key] = [id.trim(), key.trim()];
        ensure!(
            [id, key]
                .iter()
                .all(|s| (1..=100).contains(&s.len())
                    && s.bytes().all(|b| b.is_ascii_alphanumeric())),
            tr!(
                "Enter your Adzuna app ID and key exactly as shown, using letters and digits only.",
                "App-ID und Schlüssel so eintragen, wie Adzuna sie anzeigt: nur Buchstaben und Ziffern."
            )
        );
        Ok(Self {
            id: id.into(),
            key: key.into(),
        })
    }
}

#[cfg(all(windows, not(test)))]
mod vault {
    use super::Key;
    use anyhow::{Result, anyhow};

    fn entry() -> Result<keyring::Entry> {
        keyring::Entry::new("JobFINDER", "Adzuna").map_err(|_| {
            anyhow!(tr!(
                "Cannot access Windows Credential Manager.",
                "Windows-Anmeldeinformationsverwaltung nicht erreichbar."
            ))
        })
    }
    pub fn load() -> Option<Key> {
        let stored = entry().ok()?.get_password().ok()?;
        let (id, key) = stored.split_once(' ')?;
        Key::new(id, key).ok()
    }
    /// Whether the key survives the session.
    pub fn save(key: &Key) -> Result<bool> {
        entry()?
            .set_password(&format!("{} {}", key.id, key.key))
            .map_err(|_| {
                anyhow!(tr!(
                    "Could not save key in Windows.",
                    "Schlüssel konnte nicht in Windows gespeichert werden."
                ))
            })?;
        Ok(true)
    }
    pub fn delete() -> Result<()> {
        match entry()?.delete_credential() {
            Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
            Err(_) => Err(anyhow!(tr!(
                "Could not remove key from Windows.",
                "Schlüssel konnte nicht aus Windows gelöscht werden."
            ))),
        }
    }
}

/// Elsewhere, and in tests, the key lasts for the session only.
#[cfg(not(all(windows, not(test))))]
mod vault {
    use super::{Key, Result};

    pub fn load() -> Option<Key> {
        None
    }
    pub fn save(_: &Key) -> Result<bool> {
        Ok(false)
    }
    pub fn delete() -> Result<()> {
        Ok(())
    }
}
pub use vault::{delete, load, save};

pub(super) fn url(country: &str, key: &Key, title: &str, place: &str) -> Result<Url> {
    ensure!(
        COUNTRIES.iter().any(|(code, _)| *code == country),
        tr!(
            "Unsupported Adzuna country.",
            "Adzuna: Land nicht unterstützt."
        )
    );
    let mut url = Url::parse(&format!(
        "https://api.adzuna.com/v1/api/jobs/{country}/search/1"
    ))?;
    url.query_pairs_mut()
        .append_pair("app_id", &key.id)
        .append_pair("app_key", &key.key)
        .append_pair("results_per_page", "50")
        .append_pair("content-type", "application/json")
        .append_pair("what", title);
    if !place.is_empty() && !place.eq_ignore_ascii_case("remote") {
        url.query_pairs_mut().append_pair("where", place);
    }
    Ok(url)
}

/// Unix times of the requests of the last 24 hours.
static USED: Mutex<Vec<i64>> = Mutex::new(Vec::new());

fn admit(used: &mut Vec<i64>, now: i64) -> Result<()> {
    used.retain(|t| (now - 86_400 + 1..=now).contains(t));
    ensure!(
        used.len() < DAY,
        "{}",
        tr_format!(
            "Adzuna daily limit of {DAY} requests reached. Try again tomorrow.",
            "Tagesgrenze von {DAY} Adzuna-Anfragen erreicht. Morgen erneut versuchen."
        )
    );
    ensure!(
        used.iter().filter(|t| **t > now - 60).count() < MINUTE,
        "{}",
        tr_format!(
            "Adzuna limit of {MINUTE} requests per minute reached. Retry in a minute.",
            "Grenze von {MINUTE} Adzuna-Anfragen pro Minute erreicht. In einer Minute erneut versuchen."
        )
    );
    used.push(now);
    Ok(())
}

/// Counts a request against our local limits, also across restarts.
pub(super) fn spend(dir: Option<&Path>, now: i64) -> Result<()> {
    let mut used = USED
        .lock()
        .map_err(|_| anyhow!(tr!("Request counter locked.", "Anfragezähler gesperrt.")))?;
    reserve(&mut used, dir, now)
}

fn reserve(used: &mut Vec<i64>, dir: Option<&Path>, now: i64) -> Result<()> {
    let Some(dir) = dir else {
        return admit(used, now);
    };
    const UNREADABLE: &str = "Adzuna-Anfragezähler nicht lesbar. Dateizugriff prüfen. Kein Abruf.";
    const DAMAGED: &str =
        "Adzuna-Anfragezähler beschädigt. Eine intakte Sicherung wiederherstellen. Kein Abruf.";
    let file = dir.join("adzuna-requests.json");
    // Only a missing file is a first run. Check even a warm counter before
    // overwriting it. The writer emits one to DAY ordered Unix timestamps.
    let mut next = match std::fs::symlink_metadata(&file) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => used.clone(),
        Err(_) => return Err(anyhow!(crate::language::label(UNREADABLE))),
        Ok(meta) => {
            ensure!(meta.is_file(), crate::language::label(UNREADABLE));
            ensure!(meta.len() <= (DAY * 22 + 1) as u64, DAMAGED);
            let data =
                std::fs::read(&file).map_err(|_| anyhow!(crate::language::label(UNREADABLE)))?;
            let times: Vec<i64> = serde_json::from_slice(&data).map_err(|_| anyhow!(DAMAGED))?;
            ensure!(
                (1..=DAY).contains(&times.len()) && times.is_sorted() && times[0] > 0,
                DAMAGED
            );
            ensure!(
                times.last().is_some_and(|t| *t <= now),
                tr!(
                    "Adzuna counter time is in the future. Check system clock. No request sent.",
                    "Adzuna-Anfragezähler enthält eine Zeit in der Zukunft. Systemzeit prüfen. Kein Abruf."
                )
            );
            ensure!(
                used.is_empty() || *used == times,
                tr!(
                    "Adzuna counter changed during search. No request sent.",
                    "Adzuna-Anfragezähler wurde während der Suche geändert. Kein Abruf."
                )
            );
            times
        }
    };
    admit(&mut next, now)?;
    super::cache::save_bytes(dir, &file, json!(next).to_string().as_bytes()).map_err(|_| {
        anyhow!(tr!(
            "Could not save counter. Check free space. No request sent.",
            "Anfragezähler nicht speicherbar, deshalb kein Abruf. Freien Speicherplatz prüfen."
        ))
    })?;
    *used = next;
    Ok(())
}

/// Maps the answer to the row fields shared by all sources.
pub(super) fn read(country: &str, body: &str) -> Result<Value> {
    let data: Value = serde_json::from_str(body).map_err(|_| anyhow!(CHANGED))?;
    if data["results"].as_array().is_none_or(Vec::is_empty)
        && let Some(reason) = [&data["error_code"], &data["error"]["code"], &data["error"]]
            .into_iter()
            .find_map(|value| match value {
                Value::Number(n) => super::json_refusal(&n.to_string(), super::ADZUNA_DENIED),
                Value::String(code) => super::json_refusal(code, super::ADZUNA_DENIED),
                _ => None,
            })
    {
        return Err(anyhow!(super::SourceStop(format!("{reason}."))));
    }
    let rows = data["results"].as_array().ok_or_else(|| anyhow!(CHANGED))?;
    let currency = if country == "ch" { "CHF" } else { "EUR" };
    let row = |job: &Value| {
        let contract: Vec<_> = ["contract_time", "contract_type"]
            .iter()
            .filter_map(|key| job[*key].as_str())
            .map(|kind| match kind {
                "full_time" => "Vollzeit",
                "part_time" => "Teilzeit",
                "permanent" => "Unbefristet",
                "contract" => "Befristet",
                other => other,
            })
            .collect();
        let flag = &job["salary_is_predicted"];
        let predicted = *flag == 1 || *flag == "1" || flag.as_bool() == Some(true);
        let bounds = ["salary_min", "salary_max"].map(|key| job[key].as_f64().filter(|n| *n > 0.));
        let salary = match bounds {
            [Some(min), Some(max)] if min < max => format!("{min:.0}–{max:.0}"),
            [Some(one), _] | [_, Some(one)] => format!("{one:.0}"),
            _ => String::new(),
        };
        let salary = match (salary.is_empty(), predicted) {
            (true, _) => salary,
            (_, true) => format!("{ESTIMATE}{salary} {currency} / Jahr"),
            _ => format!("{salary} {currency} / Jahr"),
        };
        let link = job["redirect_url"].as_str().unwrap_or_default();
        json!({
            "id": job["id"],
            "title": job["title"],
            "company": job["company"]["display_name"].as_str().unwrap_or("Siehe Anzeige"),
            "location": job["location"]["display_name"],
            "url": link.replacen("http://", "https://", 1),
            "description": job["description"],
            "created_at": job["created"],
            "employmentType": contract.join(", "),
            "salary": salary,
        })
    };
    Ok(json!({
        "jobs": rows.iter().map(row).collect::<Vec<_>>(),
        "totalCount": data["count"],
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn documented_search_without_count_imports_a_german_excerpt() -> Result<()> {
        use crate::sources::{Batch, listings};

        // Synthetic fields based on example 1 at https://developer.adzuna.com/docs/search.
        // The example omits count and contract_time, but includes a location hierarchy.
        let body = r#"{
            "__CLASS__": "Adzuna::API::Response::JobSearchResults",
            "results": [{
                "id": "0007",
                "title": "Softwareentwicklung",
                "company": {"display_name": "Beispielbetrieb"},
                "location": {
                    "area": ["Deutschland", "Bayern", "München"],
                    "display_name": "M\u00fcnchen, Bayern"
                },
                "category": {"label": "Technik", "tag": "technik"},
                "description": "Entwicklung und Prüfung …",
                "created": "2026-10-12T10:00:00Z",
                "redirect_url": "http://example.org/jobs/land/ad/0007",
                "contract_type": "permanent",
                "salary_min": 48000, "salary_max": 52000, "salary_is_predicted": 0
            }]
        }"#;
        let mut batch = Batch::default();
        let page = listings::read("Adzuna", "de", body, &mut batch)?;
        assert_eq!(page.total, None);
        assert_eq!(batch.jobs.len(), 1);
        let job = &batch.jobs[0];
        assert!(job.excerpt());
        assert_eq!(job.id, "Adzuna:de:0007");
        assert_eq!(job.location, "München, Bayern");
        assert_eq!(job.description, "Entwicklung und Prüfung …");
        assert_eq!(job.details.contract, "Unbefristet");
        assert_eq!(job.details.salary, "48000–52000 EUR / Jahr");
        Ok(())
    }

    #[test]
    fn empty_results_are_distinct_from_an_invalid_response() {
        let empty = read("de", r#"{"count":0,"results":[]}"#).unwrap();
        assert_eq!(empty, json!({"totalCount": 0, "jobs": []}));
        for body in [r#"{"error":"unavailable"}"#, r#"{"results":{}}"#, "{"] {
            assert_eq!(read("de", body).unwrap_err().to_string(), CHANGED);
        }
    }

    #[test]
    fn only_estimates_with_an_amount_get_the_jobsworth_label() {
        let data = read(
            "ch",
            r#"{"results":[
            {"salary_min":65000,"salary_is_predicted":1},
            {"salary_max":67000,"salary_is_predicted":true},
            {"salary_min":68000,"salary_is_predicted":"0"},
            {"salary_is_predicted":"1"}
        ]}"#,
        )
        .unwrap();
        let rows = &data["jobs"];
        assert_eq!(rows[0]["salary"], format!("{ESTIMATE}65000 CHF / Jahr"));
        assert_eq!(rows[1]["salary"], format!("{ESTIMATE}67000 CHF / Jahr"));
        assert_eq!(rows[2]["salary"], "68000 CHF / Jahr");
        assert_eq!(rows[3]["salary"], "");
    }

    #[test]
    fn requests_stay_within_the_local_limits() {
        let mut used = Vec::new();
        for _ in 0..MINUTE {
            admit(&mut used, 1000).unwrap();
        }
        assert!(
            admit(&mut used, 1059)
                .unwrap_err()
                .to_string()
                .contains("Minute")
        );
        for minute in 1..10 {
            for _ in 0..MINUTE {
                admit(&mut used, 1000 + 60 * minute).unwrap();
            }
        }
        assert_eq!(used.len(), DAY);
        let err = admit(&mut used, 5000).unwrap_err().to_string();
        assert!(err.contains("Tagesgrenze"), "{err}");
        // A day later, and after the clock was set back, old requests no longer count.
        admit(&mut used.clone(), 1000 + 86_400 + 600).unwrap();
        admit(&mut used, 1).unwrap();
    }

    #[test]
    fn damaged_counter_never_grants_a_fresh_quota() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let file = dir.path().join("adzuna-requests.json");
        let now = 5_000_000;
        let mut used = Vec::new();
        for damaged in [
            "",
            "[",
            "[]",
            "null",
            r#"["synthetisch"]"#,
            "[-1]",
            "[5000001]",
            "[5000000,4999999]",
            "[9223372036854775807]",
        ] {
            std::fs::write(&file, damaged)?;
            let err = reserve(&mut used, Some(dir.path()), now).unwrap_err();
            assert!(err.to_string().contains("Anfragezähler"));
            assert!(!format!("{err:?}").contains("synthetisch"));
            assert_eq!(std::fs::read_to_string(&file)?, damaged);
            assert!(used.is_empty());
        }
        std::fs::write(&file, json!(vec![now; DAY + 1]).to_string())?;
        assert!(reserve(&mut used, Some(dir.path()), now + 86_400).is_err());
        std::fs::write(&file, "[1]")?;
        reserve(&mut used, Some(dir.path()), now)?;
        assert_eq!(used, [now]);
        std::fs::write(&file, "{")?;
        assert!(reserve(&mut used, Some(dir.path()), now + 1).is_err());
        assert_eq!(std::fs::read_to_string(&file)?, "{");
        assert_eq!(used, [now]);
        Ok(())
    }

    #[test]
    fn unreadable_counter_is_not_a_first_run() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let file = dir.path().join("adzuna-requests.json");
        std::fs::create_dir(&file)?;
        let mut used = Vec::new();
        let err = reserve(&mut used, Some(dir.path()), 1000).unwrap_err();
        assert!(err.to_string().contains("nicht lesbar"));
        assert!(file.is_dir() && used.is_empty());
        std::fs::remove_dir(&file)?;
        reserve(&mut used, Some(dir.path()), 1000)?;
        assert_eq!(std::fs::read_to_string(file)?, "[1000]");
        Ok(())
    }

    #[test]
    fn counter_survives_a_restart() {
        let dir = tempfile::tempdir().unwrap();
        let now = 5_000_000;
        spend(Some(dir.path()), now).unwrap();
        let data = std::fs::read_to_string(dir.path().join("adzuna-requests.json")).unwrap();
        assert_eq!(data, format!("[{now}]"));
        std::fs::write(
            dir.path().join("adzuna-requests.json"),
            json!(vec![now; DAY]).to_string(),
        )
        .unwrap();
        USED.lock().unwrap().clear();
        assert!(spend(Some(dir.path()), now + 100).is_err());
        USED.lock().unwrap().clear();
    }

    #[test]
    fn address_and_key() {
        let key = Key::new(" 12ab ", "34cd").unwrap();
        let url = url("at", &key, "C++ & Rust", "Wien").unwrap();
        assert_eq!(url.path(), "/v1/api/jobs/at/search/1");
        assert!(
            url.query()
                .unwrap()
                .ends_with("&what=C%2B%2B+%26+Rust&where=Wien")
        );
        assert!(super::url("gb", &key, "Rust", "").is_err());
        let err = Key::new("12ab", "geheim&x=1").err().unwrap().to_string();
        assert!(!err.contains("geheim"));
    }
}
