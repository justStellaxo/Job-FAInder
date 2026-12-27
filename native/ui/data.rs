//! Backup, restore, CSV export and import, import from the previous version.

use super::details::{capture::outside, log};
use super::*;
use crate::store::{Candidate, Count, FIELDS, Sheet, csv};
use anyhow::Context;
use std::path::Path;

#[derive(Default)]
pub(super) struct Data {
    report: Vec<Count>,
    backup: Option<Candidate>,
    confirmed: bool,
    sheet: Option<Sheet>,
}

/// Rows of a table that are not in the profile yet, and the number of skipped ones.
fn fresh(w: &Workspace, sheet: &Sheet) -> (Vec<(String, Entry)>, usize) {
    // Without a link the same application is recognised by its details.
    let identity = |e: &Entry| {
        let job = &e.job;
        [&job.title, &job.company, &job.location, &e.applied_on].map(|s| s.trim().to_lowercase())
    };
    let mut seen: BTreeSet<_> = w.entries.values().map(identity).collect();
    let mut keys = BTreeSet::new();
    let mut added = Vec::new();
    for mut e in sheet.rows.iter().filter_map(|row| sheet.entry(row)) {
        if web_url(&e.job.url).is_none() && !seen.insert(identity(&e)) {
            continue;
        }
        log(&mut e, "Aus einer Tabelle übernommen".into());
        let known = |k: &str| w.entries.contains_key(k) || keys.contains(k);
        if let Some((key, e)) = outside(&w.profile, known, e) {
            keys.insert(key.clone());
            added.push((key, e));
        }
    }
    let skipped = sheet.rows.len() - added.len();
    (added, skipped)
}

pub(super) fn write_csv(path: &Path, text: &str) -> Result<()> {
    documents::write(path, text.as_bytes()).context(
        "CSV konnte nicht gespeichert werden. Datei in Excel schließen oder einen anderen Ordner mit Schreibzugriff wählen."
    )
}

impl App {
    pub(super) fn export_csv(&mut self, path: &Path, all: bool) -> Result<()> {
        let entries = self
            .w
            .entries
            .values()
            .filter(|e| all || !matches!(e.status.as_str(), "Neu" | "Ignoriert"));
        write_csv(path, &csv(entries))?;
        self.saved("CSV exportiert · enthält Notizen und Bewerbungsstatus");
        Ok(())
    }

    pub(super) fn read_table(&mut self, path: &Path) -> Result<()> {
        self.data.sheet = None;
        let bytes = std::fs::read(path).context(
            "CSV konnte nicht gelesen werden. Bitte prüfen, ob die Datei noch vorhanden ist und geöffnet werden darf, oder eine andere Datei wählen.",
        )?;
        self.data.sheet = Some(Sheet::read(&bytes)?);
        self.saved("Tabelle gelesen · Spalten und Vorschau prüfen");
        Ok(())
    }

    fn import_table(&mut self) -> Result<()> {
        let Some(sheet) = &self.data.sheet else {
            return Ok(());
        };
        let (added, skipped) = fresh(&self.w, sheet);
        self.db.add_entries(self.id, &added)?;
        self.saved(&format!(
            "{} übernommen · {} ausgelassen",
            counted(added.len(), "Stelle", "Stellen"),
            counted(skipped, "Zeile", "Zeilen"),
        ));
        self.w.entries.extend(added);
        self.view = Default::default();
        self.data.sheet = None;
        Ok(())
    }

    /// Preview of a foreign table. Nothing is stored before the click.
    fn table_import(&mut self, ui: &mut Ui) -> Result<()> {
        let Some(sheet) = &mut self.data.sheet else {
            return Ok(());
        };
        let (mut run, mut cancel) = (false, false);
        ui.group(|ui| {
            ui.strong(format!("Tabelle mit {}", counted(sheet.rows.len(), "Zeile", "Zeilen")));
            ui.label("Spalten zuordnen. Titel oder Arbeitgeber ist nötig, der Rest ist freiwillig.");
            for ((name, _), column) in FIELDS.iter().zip(&mut sheet.map) {
                ui.horizontal_wrapped(|ui| {
                    ui.label(*name);
                    let columns = sheet.header.iter().map(String::as_str);
                    results::choice(ui, name, "Nicht übernehmen", column, columns);
                });
            }
            let preview = sheet.rows.iter().filter_map(|row| sheet.entry(row));
            let preview: Vec<_> = preview.take(3).collect();
            ui.strong("Vorschau");
            for e in &preview {
                let parts = [
                    &e.job.title,
                    &e.job.company,
                    &e.job.location,
                    &e.status,
                    &e.applied_on,
                    &e.channel,
                    &e.origin,
                ];
                let parts: Vec<_> = parts.into_iter().filter(|s| !s.is_empty()).collect();
                ui.label(parts.iter().map(|s| s.as_str()).collect::<Vec<_>>().join(" · "));
            }
            ui.small("Bereits vorhandene Stellen werden ausgelassen und nicht verändert. Angaben, die nicht in ihr Feld passen, stehen danach in den Notizen.");
            ui.horizontal_wrapped(|ui| {
                run = ui
                    .add_enabled(!preview.is_empty(), egui::Button::new("Zeilen übernehmen"))
                    .clicked();
                cancel = ui.button("Tabelle verwerfen").clicked();
            });
        });
        if run {
            self.import_table()?;
        }
        if cancel {
            self.data.sheet = None;
        }
        Ok(())
    }

    pub(super) fn import_file(&mut self, path: &Path) -> Result<()> {
        self.settled()?;
        let current = (self.id != 0).then_some(self.id);
        let (id, report) = self.db.import(path, current)?;
        self.switch(id)?;
        self.page = Page::Settings;
        self.status = "Import abgeschlossen · Bericht prüfen".into();
        self.data.report = report;
        Ok(())
    }

    pub(super) fn check_backup(&mut self, path: &Path) -> Result<()> {
        self.data.backup = None;
        self.data.confirmed = false;
        self.data.backup = Some(Candidate::open(path)?);
        Ok(())
    }

    pub(super) fn restore_backup(&mut self) -> Result<()> {
        self.settled()?;
        let Some(backup) = self.data.backup.take() else {
            return Ok(());
        };
        // Otherwise switch() would write pending edits over the restored entries.
        if let Err(err) = self.save_all() {
            self.data.backup = Some(backup);
            return Err(err);
        }
        let saved = self.db.restore(&backup)?;
        self.data = Data::default();
        self.switch(self.db.profiles()?.first().map_or(0, |p| p.0))?;
        self.page = Page::Settings;
        self.status = format!(
            "Sicherung wiederhergestellt · Vorheriger Stand: {}",
            saved.display()
        );
        Ok(())
    }

    /// True after the workspace was replaced or extended: the caller must not go on drawing.
    pub(super) fn data(&mut self, ui: &mut Ui) -> Result<bool> {
        ui.horizontal_wrapped(|ui| -> Result<()> {
            if ui.button("Sicherung aller Profile erstellen").clicked()
                && let Some(path) = self
                    .dialog
                    .clone()
                    .set_file_name("JobFINDER-Backup.sqlite3")
                    .save_file()
            {
                self.db.backup(&path)?;
                self.saved("SQLite-Sicherung erstellt · enthält persönliche Daten");
            }
            if ui.button("Sicherung wiederherstellen").clicked()
                && let Some(path) = self
                    .dialog
                    .clone()
                    .add_filter("Sicherung", &["sqlite3"])
                    .add_filter("Alle Dateien", &["*"])
                    .pick_file()
            {
                self.check_backup(&path)?;
            }
            Ok(())
        })
        .inner?;
        if let Some(backup) = &self.data.backup {
            let mut restore = false;
            let mut cancel = false;
            ui.group(|ui| {
                ui.strong("Geprüfte Sicherung");
                ui.label(backup.file.display().to_string());
                for p in &backup.profiles {
                    ui.label(format!(
                        "{}: {}, {}, {}, {}",
                        p.name,
                        counted(p.jobs, "Stelle", "Stellen"),
                        counted(p.runs, "Suchlauf", "Suchläufe"),
                        if p.cv { "mit Lebenslauf" } else { "ohne Lebenslauf" },
                        counted(p.files, "Datei", "Dateien")
                    ));
                }
                ui.label(format!(
                    "{}, {}",
                    counted(backup.profiles.len(), "Profil", "Profile"),
                    counted(backup.attempts, "Versandsperre", "Versandsperren")
                ));
                ui.label("Ersetzt alle aktuellen Profile, Stellen und Lebensläufe. Vorher wird der aktuelle Stand automatisch gesichert. Bestehende Versandsperren bleiben erhalten.");
                ui.checkbox(
                    &mut self.data.confirmed,
                    "Aktuelle Daten durch diese Sicherung ersetzen",
                );
                ui.horizontal(|ui| {
                    restore = ui
                        .add_enabled(
                            self.data.confirmed,
                            egui::Button::new("Jetzt wiederherstellen"),
                        )
                        .clicked();
                    cancel = ui.button("Verwerfen").clicked();
                });
            });
            if restore {
                self.restore_backup()?;
                return Ok(true);
            }
            if cancel {
                self.data = Data::default();
            }
        }
        let folder = self.db.backups();
        if folder.is_dir() {
            ui.small(format!(
                "Automatische Sicherungen enthalten auch später gelöschte Daten. Ordner: {}",
                folder.display()
            ));
        }
        if self.id != 0 {
            ui.horizontal_wrapped(|ui| -> Result<()> {
                for (label, file, all) in [
                    ("Stellen als CSV exportieren", "Stellen.csv", true),
                    ("Bewerbungen als CSV exportieren", "Bewerbungen.csv", false),
                ] {
                    if ui.button(label).clicked()
                        && let Some(path) = self.dialog.clone().set_file_name(file).save_file()
                    {
                        self.export_csv(&path, all)?;
                    }
                }
                if ui.button("Tabelle (CSV) importieren").clicked()
                    && let Some(path) = self
                        .dialog
                        .clone()
                        .add_filter("CSV-Tabelle", &["csv", "txt", "tsv"])
                        .pick_file()
                {
                    self.read_table(&path)?;
                }
                Ok(())
            })
            .inner?;
            self.table_import(ui)?;
        }
        ui.add_space(8.);
        ui.label("Daten der bisherigen Version: Programm beenden, die SQLite-Datenbank (Stand 0008) kopieren und die Kopie auswählen. Sie wird nur gelesen.");
        if ui.button("Alte Datenbank importieren").clicked()
            && let Some(path) = self.dialog.clone().pick_file()
        {
            self.import_file(&path)?;
            return Ok(true);
        }
        for c in &self.data.report {
            ui.label(format!(
                "{}: {} gelesen · {} übernommen · {} ausgelassen",
                c.name,
                c.read,
                c.imported,
                c.read.saturating_sub(c.imported)
            ));
            if !c.note.is_empty() {
                ui.small(c.note);
            }
        }
        Ok(false)
    }
}
