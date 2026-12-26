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
            "App-ID und Schlüssel so eintragen, wie Adzuna sie anzeigt: nur Buchstaben und Ziffern."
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
        keyring::Entry::new("JobFINDER", "Adzuna")
            .map_err(|_| anyhow!("Windows-Anmeldeinformationsverwaltung nicht erreichbar."))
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
            .map_err(|_| anyhow!("Schlüssel konnte nicht in Windows gespeichert werden."))?;
        Ok(true)
    }
    pub fn delete() -> Result<()> {
        match entry()?.delete_credential() {
            Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
            Err(_) => Err(anyhow!(
                "Schlüssel konnte nicht aus Windows gelöscht werden."
            )),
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
        "Adzuna: Land nicht unterstützt."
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
        "Tagesgrenze von {DAY} Adzuna-Anfragen erreicht. Morgen erneut versuchen."
    );
    ensure!(
        used.iter().filter(|t| **t > now - 60).count() < MINUTE,
        "Grenze von {MINUTE} Adzuna-Anfragen pro Minute erreicht. In einer Minute erneut versuchen."
    );
    used.push(now);
    Ok(())
}

/// Counts a request against the free limits, also across restarts.
pub(super) fn spend(dir: Option<&Path>, now: i64) -> Result<()> {
    let mut used = USED
        .lock()
        .map_err(|_| anyhow!("Anfragezähler gesperrt."))?;
    let file = dir.map(|dir| dir.join("adzuna-requests.json"));
    if used.is_empty()
        && let Some(data) = file.as_ref().and_then(|file| std::fs::read(file).ok())
    {
        *used = serde_json::from_slice(&data).unwrap_or_default();
    }
    admit(&mut used, now)?;
    if let (Some(dir), Some(file)) = (dir, file) {
        std::fs::create_dir_all(dir)
            .and_then(|()| std::fs::write(file, json!(*used).to_string()))
            .map_err(|_| {
                anyhow!("Anfragezähler nicht speicherbar, deshalb kein Abruf. Freien Speicherplatz prüfen.")
            })?;
    }
    Ok(())
}

/// Maps the answer to the row fields shared by all sources.
pub(super) fn read(country: &str, body: &str) -> Result<Value> {
    let data: Value = serde_json::from_str(body).map_err(|_| anyhow!(CHANGED))?;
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
    fn requests_stay_within_the_free_limits() {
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
