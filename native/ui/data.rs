//! Backup, restore, CSV export and import from the previous version.

use super::*;
use crate::store::{Candidate, Count, csv};
use std::path::Path;

#[derive(Default)]
pub(super) struct Data {
    report: Vec<Count>,
    backup: Option<Candidate>,
    confirmed: bool,
}

impl App {
    pub(super) fn import_file(&mut self, path: &Path) -> Result<()> {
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
                && let Some(path) = rfd::FileDialog::new()
                    .set_file_name("JobFINDER-Backup.sqlite3")
                    .save_file()
            {
                self.db.backup(&path)?;
                self.status = "SQLite-Sicherung erstellt · enthält persönliche Daten".into();
            }
            if ui.button("Sicherung wiederherstellen").clicked()
                && let Some(path) = rfd::FileDialog::new()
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
                        "{}: {} Stellen, {} Suchläufe, {}",
                        p.name,
                        p.jobs,
                        p.runs,
                        if p.cv { "mit Lebenslauf" } else { "ohne Lebenslauf" }
                    ));
                }
                ui.label(format!(
                    "{} Profile, {} Versandsperren",
                    backup.profiles.len(),
                    backup.attempts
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
                        && let Some(path) =
                            rfd::FileDialog::new().set_file_name(file).save_file()
                    {
                        let entries = self.w.entries.values().filter(|e| {
                            all || !matches!(e.status.as_str(), "Neu" | "Ignoriert")
                        });
                        std::fs::write(&path, csv(entries)).map_err(|_| {
                            anyhow::anyhow!("CSV konnte nicht gespeichert werden. Datei in Excel schließen oder anderen Ordner wählen.")
                        })?;
                        self.status = "CSV exportiert · enthält Notizen und Bewerbungsstatus".into();
                    }
                }
                Ok(())
            })
            .inner?;
        }
        ui.add_space(8.);
        ui.label("Daten der bisherigen Version: Programm beenden, die SQLite-Datenbank (Stand 0008) kopieren und die Kopie auswählen. Sie wird nur gelesen.");
        if ui.button("Alte Datenbank importieren").clicked()
            && let Some(path) = rfd::FileDialog::new().pick_file()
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
