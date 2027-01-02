//! Personio XML and RSS 2.0. quick-xml maps namespaced fields (e.g. tt:city)
//! by local name. Emit the same row fields as the JSON sources so filtering,
//! URL validation and ID generation stay consistent.

use anyhow::{Result, anyhow, bail, ensure};
use serde::Deserialize;
use serde_json::{Value, json};

#[derive(Deserialize)]
enum Feed {
    #[serde(rename = "workzag-jobs")]
    Personio {
        #[serde(default)]
        position: Vec<Position>,
    },
    #[serde(rename = "rss")]
    Rss { channel: Channel },
}

#[derive(Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct Position {
    id: String,
    name: String,
    subcompany: String,
    created_at: String,
    employment_type: String,
    seniority: String,
    schedule: String,
    office: Vec<String>,
    additional_offices: Offices,
    job_descriptions: Descriptions,
    value: Vec<String>,
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct Offices {
    office: Vec<String>,
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct Descriptions {
    #[serde(rename = "jobDescription")]
    entries: Vec<Description>,
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct Description {
    value: String,
}

impl Position {
    fn row(mut self) -> Value {
        self.office.extend(self.additional_offices.office);
        self.value
            .extend(self.job_descriptions.entries.into_iter().map(|d| d.value));
        json!({
            "id": self.id,
            "title": self.name,
            "company": self.subcompany,
            "created_at":self.created_at,
            "employmentType":self.employment_type,
            "schedule":self.schedule,
            "seniority":self.seniority,
            "location": self.office,
            "description": self.value,
        })
    }
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct Channel {
    title: String,
    item: Vec<Item>,
}

#[derive(Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct Item {
    title: String,
    guid: String,
    link: String,
    description: String,
    region: String,
    remote_status: String,
    pub_date: String,
    #[serde(rename = "expires_at")]
    expires: String,
    #[serde(rename = "type")]
    contract: String,
    location: Vec<Location>,
    locations: Locations,
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct Locations {
    location: Vec<Location>,
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct Location {
    name: String,
    city: String,
    #[serde(rename = "$text")]
    text: String,
}

impl Item {
    fn row(self, source: &str, channel: &str) -> Value {
        let (company, title) = if source == "We Work Remotely" {
            self.title
                .split_once(": ")
                .unwrap_or(("Siehe Anzeige", &self.title))
        } else {
            (channel, self.title.as_str())
        };
        let location = if self.region.trim().is_empty() {
            self.location
                .into_iter()
                .chain(self.locations.location)
                .filter_map(|p| {
                    [p.city, p.name, p.text]
                        .into_iter()
                        .find(|s| !s.trim().is_empty())
                })
                .collect::<Vec<_>>()
                .join(", ")
        } else {
            self.region
        };
        json!({
            "id": if self.guid.trim().is_empty() { &self.link } else { &self.guid },
            "title": title,
            "company": company,
            "url": self.link,
            "description": self.description,
            "location": location,
            "remoteStatus": self.remote_status,
            "publishedAt":self.pub_date,
            "expires_at":self.expires,
            "employmentType":self.contract,
        })
    }
}

pub(super) fn read(source: &str, body: &str) -> Result<Value> {
    ensure!(
        !body.contains("<!DOCTYPE"),
        "XML mit DTD wird nicht unterstützt."
    );
    let feed: Feed = quick_xml::de::from_str(body)
        .map_err(|_| anyhow!(tr!("Invalid XML feed.", "Ungültiger XML-Feed.")))?;
    let rows = match feed {
        Feed::Personio { position } if source == "Personio" => {
            position.into_iter().map(Position::row).collect()
        }
        Feed::Rss { channel } if source != "Personio" => channel
            .item
            .into_iter()
            .map(|item| item.row(source, &channel.title))
            .collect(),
        _ => bail!(tr!("Unexpected XML format.", "Unerwartetes XML-Format.")),
    };
    Ok(Value::Array(rows))
}
