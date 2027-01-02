//! Version, licence and the check for a newer one, which only runs on a click.

use super::*;
use std::{path::Path, process::Command};

mod releases;
use releases::check;
#[cfg(test)]
use releases::{newest, number, verdict};

const VERSION: &str = env!("CARGO_PKG_VERSION");
const REPOSITORY: &str = env!("CARGO_PKG_REPOSITORY");

#[derive(Default)]
pub(super) struct State {
    release: String,
}

fn open_folder(dir: &Path) -> Result<()> {
    let program = if cfg!(windows) {
        "explorer"
    } else if cfg!(target_os = "macos") {
        "open"
    } else {
        "xdg-open"
    };
    Command::new(program).arg(dir).spawn().map_err(|_| {
        anyhow!(tr!(
            "Cannot open the data folder. Check access permissions.",
            "Der Datenordner lässt sich nicht öffnen. Bitte die Zugriffsrechte prüfen."
        ))
    })?;
    Ok(())
}

impl App {
    fn versions(&mut self, ui: &mut Ui) {
        ui.set_width(ui.available_width());
        ui.label(design::bold(
            ui,
            tr_format!(
                "Installed version {VERSION}",
                "Installierte Version {VERSION}"
            ),
            19.,
        ));
        design::hint(
            ui,
            tr!(
                "JobFINDER checks api.github.com for updates only when you click. You start the download and installation.",
                "Erst auf Klick fragt JobFINDER bei api.github.com nach neuen Versionen. Download und Installation startest du selbst."
            ),
        );
        let check_now = ui
            .horizontal_wrapped(|ui| {
                let clicked = ui
                    .add_enabled_ui(self.pending.is_none(), |ui| {
                        design::primary(ui, tr!("Check for updates", "Nach neuer Version suchen"))
                    })
                    .inner;
                design::external(
                    ui,
                    tr!("Releases", "Veröffentlichungen"),
                    format!("{REPOSITORY}/releases"),
                );
                clicked
            })
            .inner;
        if check_now {
            self.about.release.clear();
            self.launch_cancellable(
                tr!("Checking for updates…", "Suche nach neuer Version …"),
                |cancel| {
                    let found = check(cancel);
                    Event::Done(Box::new(move |app| {
                        app.about.release = found?;
                        Ok(())
                    }))
                },
            );
        }
        if !self.about.release.is_empty() {
            let label = ui.label(design::bold(ui, &self.about.release, 17.));
            announce(&label, accesskit::Live::Polite);
        }
    }

    pub(super) fn about(&mut self, ui: &mut Ui) -> Result<()> {
        design::section(ui, tr!("About JobFINDER", "Über JobFINDER"));
        self.versions(ui);
        ui.horizontal_wrapped(|ui| {
            design::external(ui, tr!("Source code", "Quelltext"), REPOSITORY);
            design::external(
                ui,
                tr!("License", "Lizenztext"),
                "https://www.gnu.org/licenses/agpl-3.0.de.html",
            );
            if ui
                .button(tr!("Open data folder", "Datenordner öffnen"))
                .clicked()
                && let Some(dir) = self.db.backups().parent()
            {
                return open_folder(dir);
            }
            Ok(())
        })
        .inner?;
        design::hint(
            ui,
            tr_format!(
                "License {} · No warranty. Library licenses are in the “licenses” folder in the app directory. Location data by GeoNames (CC BY 4.0).",
                "Lizenz {} · ohne Gewähr. Die Bibliothekslizenzen liegen im Programmordner unter „licenses“. Ortsdaten von GeoNames (CC BY 4.0).",
                env!("CARGO_PKG_LICENSE")
            ),
        );
        Ok(())
    }
}

#[test]
#[ignore = "anonymous check of the public GitHub releases, at most three pages"]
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

#[test]
fn about_panel_shows_the_installed_version_and_never_checks_on_render() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let mut app = App::new(Store::open(dir.path())?, false)?;
    let ctx = egui::Context::default();
    style(&ctx);
    ctx.enable_accesskit();
    for width in [360., 900.] {
        app.about.release = "Neue Version 10.2.0-beta.12 (Vorabversion) ist erschienen. Auch die reguläre Version 10.1.0 ist verfügbar.".into();
        let input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(width, 900.),
            )),
            ..Default::default()
        };
        let out = ctx.run(input, |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| app.about(ui).unwrap());
        });
        assert!(app.pending.is_none());
        assert!(out.platform_output.commands.is_empty());
        let nodes = out.platform_output.accesskit_update.unwrap().nodes;
        let installed = format!("Installierte Version {VERSION}");
        assert!(
            nodes
                .iter()
                .any(|(_, node)| node.value() == Some(installed.as_str()))
        );
        assert!(nodes.iter().any(
            |(_, node)| node.label() == Some("Nach neuer Version suchen")
                && node.role() == accesskit::Role::Button
        ));
        assert!(
            nodes
                .iter()
                .any(|(_, node)| node.value() == Some(app.about.release.as_str())
                    && node.live() == Some(accesskit::Live::Polite))
        );
        for (_, node) in nodes {
            if matches!(node.role(), accesskit::Role::Link | accesskit::Role::Button) {
                let bounds = node.bounds().unwrap();
                assert!(bounds.x0 >= 0. && bounds.x1 <= width as f64, "{node:?}");
            }
        }
    }
    Ok(())
}

#[test]
fn release_order_is_independent_of_api_order_and_incomplete_data() {
    use serde_json::json;
    let a = json!({"tag_name":"v3.0.0"});
    let b = json!({"tag_name":"v3.0.0-rc.1"});
    for rows in [json!([a, b]), json!([b, a])] {
        assert_eq!(newest(&rows), Some(("v3.0.0".into(), false)));
    }
    assert!(verdict(&json!([{"tag_name":"vnightly"}])).contains("nicht vollständig"));
    assert!(number("1.2.3.4").is_none());
}
