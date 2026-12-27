//! Version, licence and the check for a newer one, which only runs on a click.

use super::*;
use anyhow::Context;
use serde_json::Value;
use std::{io::Read, path::Path, process::Command};

const VERSION: &str = env!("CARGO_PKG_VERSION");
const REPOSITORY: &str = env!("CARGO_PKG_REPOSITORY");

#[derive(Default)]
pub(super) struct State {
    release: String,
}

fn number(version: &str) -> Option<[u64; 3]> {
    let version = version.trim().trim_start_matches('v');
    let mut parts = version.split(['-', '+']).next()?.split('.');
    let mut next = || parts.next()?.parse().ok();
    Some([next()?, next()?, next()?])
}

/// Highest published version in GitHub's answer and whether it is a preview.
fn newest(releases: &Value) -> Option<(String, bool)> {
    releases
        .as_array()?
        .iter()
        .filter(|r| r["draft"] != true)
        .filter_map(|r| {
            let tag = r["tag_name"].as_str()?;
            Some((number(tag)?, (tag.into(), r["prerelease"] == true)))
        })
        .max_by_key(|(number, _)| *number)
        .map(|(_, release)| release)
}

fn verdict(releases: &Value) -> String {
    match newest(releases) {
        None => "Es gibt noch keine Veröffentlichung.".into(),
        Some((tag, preview)) if number(&tag) > number(VERSION) => format!(
            "Neue Version {}{} ist erschienen. Herunterladen unter „Veröffentlichungen“.",
            tag.trim_start_matches('v'),
            if preview { " (Vorabversion)" } else { "" }
        ),
        Some(_) => format!("Version {VERSION} ist aktuell."),
    }
}

fn check(cancel: &AtomicBool) -> Result<String> {
    let path = REPOSITORY.trim_start_matches("https://github.com/");
    let request = reqwest::blocking::Client::builder()
        .user_agent(concat!("JobFINDER/", env!("CARGO_PKG_VERSION")))
        .timeout(Duration::from_secs(20))
        .redirect(reqwest::redirect::Policy::none())
        .build()?
        .get(format!(
            "https://api.github.com/repos/{path}/releases?per_page=20"
        ))
        .header("Accept", "application/vnd.github+json");
    sources::check(cancel)?;
    let reply = request
        .send()
        .map_err(|_| anyhow!("GitHub nicht erreichbar."))?;
    match reply.status().as_u16() {
        200 => (),
        403 | 429 => anyhow::bail!("GitHub nimmt gerade keine Anfragen an. Später erneut suchen."),
        code => anyhow::bail!("GitHub meldet HTTP {code}. Seite „Veröffentlichungen“ prüfen."),
    }
    let releases: Value = serde_json::from_reader(reply.take(5_000_000))
        .context("Antwort von GitHub nicht lesbar.")?;
    ensure!(
        releases.is_array(),
        "GitHub hat keine Versionsliste geliefert."
    );
    Ok(verdict(&releases))
}

fn open_folder(dir: &Path) -> Result<()> {
    let program = if cfg!(windows) {
        "explorer"
    } else if cfg!(target_os = "macos") {
        "open"
    } else {
        "xdg-open"
    };
    Command::new(program)
        .arg(dir)
        .spawn()
        .map_err(|_| anyhow!("Ordner lässt sich nicht öffnen: {}", dir.display()))?;
    Ok(())
}

impl App {
    pub(super) fn about(&mut self, ui: &mut Ui) -> Result<()> {
        ui.heading("Über JobFINDER");
        ui.label(format!(
            "Version {VERSION} · Lizenz {} · ohne Gewähr",
            env!("CARGO_PKG_LICENSE")
        ));
        ui.horizontal_wrapped(|ui| {
            as_link(ui.hyperlink_to("Quelltext", REPOSITORY));
            as_link(ui.hyperlink_to("Veröffentlichungen", format!("{REPOSITORY}/releases")));
            as_link(ui.hyperlink_to(
                "Lizenztext",
                "https://www.gnu.org/licenses/agpl-3.0.de.html",
            ));
        });
        ui.small("Lizenzen der enthaltenen Bibliotheken liegen im Programmordner unter „licenses“. Ortsdaten: GeoNames (CC BY 4.0).");
        let mut result = Ok(());
        ui.horizontal_wrapped(|ui| {
            if ui.button("Datenordner öffnen").clicked()
                && let Some(dir) = self.db.backups().parent()
            {
                result = open_folder(dir);
            }
            if ui.button("Nach neuer Version suchen").clicked() {
                self.about.release.clear();
                self.launch_cancellable("Suche nach neuer Version …", |cancel| {
                    let found = check(cancel);
                    Event::Done(Box::new(move |app| {
                        app.about.release = found?;
                        Ok(())
                    }))
                });
            }
        });
        ui.small("Die Versionssuche fragt nur auf Klick bei api.github.com nach und lädt nichts herunter.");
        if !self.about.release.is_empty() {
            let label = ui.strong(&self.about.release);
            announce(&label, accesskit::Live::Polite);
        }
        result
    }
}

#[test]
#[ignore = "one anonymous request to the repository's public GitHub releases"]
fn live_version_check() -> Result<()> {
    println!("{}", check(&AtomicBool::new(false))?);
    Ok(())
}

#[test]
fn newer_versions_are_compared_by_number() {
    use serde_json::json;
    assert_eq!(number("v0.10.2"), Some([0, 10, 2]));
    assert_eq!(number("1.2.3-beta.1"), Some([1, 2, 3]));
    assert_eq!(number("nightly"), None);
    assert!(number(VERSION).is_some(), "{VERSION}");
    let list = json!([
        {"tag_name": "v99.9.0"},
        {"tag_name": "v99.10.0", "prerelease": true},
        {"tag_name": "v100.0.0", "draft": true},
        {"tag_name": "test"},
    ]);
    assert_eq!(newest(&list), Some(("v99.10.0".into(), true)));
    assert!(verdict(&list).starts_with("Neue Version 99.10.0 (Vorabversion)"));
    assert!(verdict(&json!([{"tag_name": "v0.0.1"}])).ends_with("aktuell."));
    assert!(verdict(&json!([])).contains("noch keine"));
}
