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
    table: Option<Table>,
}

struct Table {
    sheet: Sheet,
    preview: Preview,
    page: usize,
    last_pass: u64,
    // Returning from another page, switching profiles, or finishing a search
    // can change which jobs are already saved.
    basis: Option<(i64, usize, usize, [String; FIELDS.len()])>,
}

#[derive(Default, PartialEq)]
struct Preview {
    /// Only keep row indices here. Scoring and snapshots wait for the click.
    accepted: Vec<usize>,
    samples: Vec<String>,
    issues: Vec<(usize, Problem)>,
    mapped: bool,
}

#[derive(Clone, Copy, PartialEq)]
enum Problem {
    Empty,
    Missing,
    Existing,
    Duplicate(usize),
    Invalid,
}

fn summary(e: &Entry) -> String {
    [
        &e.job.title,
        &e.job.company,
        &e.job.location,
        &e.status,
        &e.applied_on,
        &e.channel,
        &e.origin,
        &e.follow_up,
        &e.job.url,
    ]
    .into_iter()
    .filter(|s| !s.is_empty())
    .map(String::as_str)
    .collect::<Vec<_>>()
    .join(" · ")
}

impl Preview {
    fn new(w: &Workspace, sheet: &Sheet) -> Self {
        use std::collections::HashMap;
        // Without a link the same application is recognised by its details.
        let identity = |e: &Entry| {
            let job = &e.job;
            [&job.title, &job.company, &job.location, &e.applied_on]
                .map(|s| s.trim().to_lowercase())
        };
        let mut seen: HashMap<_, _> = w
            .entries
            .values()
            .map(|e| (identity(e), Problem::Existing))
            .collect();
        let mut links = HashMap::new();
        let mut preview = Self::default();
        for (record, &(line, index)) in sheet.records.iter().enumerate() {
            let Some(index) = index else {
                preview.issues.push((record, Problem::Empty));
                continue;
            };
            let Some((e, warnings)) = sheet.checked_entry(&sheet.rows[index]) else {
                preview.issues.push((record, Problem::Missing));
                continue;
            };
            preview.mapped = true;
            let previous = if e.job.url.is_empty() {
                let key = identity(&e);
                let found = seen.get(&key).copied();
                if found.is_none() {
                    seen.insert(key, Problem::Duplicate(line));
                }
                found
            } else {
                let key = e.job.key();
                if w.entries.contains_key(&key) {
                    Some(Problem::Existing)
                } else {
                    let first = *links.entry(key).or_insert(line);
                    (first != line).then_some(Problem::Duplicate(first))
                }
            };
            if let Some(reason) = previous {
                preview.issues.push((record, reason));
                continue;
            }
            if !warnings.is_empty() {
                preview.issues.push((record, Problem::Invalid));
            }
            if preview.samples.len() < 3 {
                preview
                    .samples
                    .push(format!("Zeile {line} · {}", summary(&e)));
            }
            preview.accepted.push(index);
        }
        preview
    }

    fn counts(&self, sheet: &Sheet) -> String {
        let added = self.accepted.len();
        format!(
            "{} übernommen · {} ausgelassen",
            counted(added, "Stelle", "Stellen"),
            counted(sheet.records.len() - added, "Zeile", "Zeilen")
        )
    }

    fn issue(sheet: &Sheet, (record, problem): (usize, Problem)) -> String {
        let (line, index) = sheet.records[record];
        let Some((e, warnings)) = index.and_then(|i| sheet.checked_entry(&sheet.rows[i])) else {
            let why = if problem == Problem::Empty {
                "leere Zeile"
            } else {
                "Titel und Arbeitgeber fehlen"
            };
            return format!("Zeile {line} · ausgelassen · {why}");
        };
        let mut text = match problem {
            Problem::Existing => format!(
                "Zeile {line} · ausgelassen · bereits im Profil · {}",
                summary(&e)
            ),
            Problem::Duplicate(first) => {
                format!("Zeile {line} · ausgelassen · doppelt mit Zeile {first}")
            }
            _ => format!("Zeile {line} · übernommen als „{}“", e.status),
        };
        if !warnings.is_empty() {
            text.push_str(" · Ungültig: ");
            text.push_str(&warnings.join(", "));
            if problem == Problem::Invalid {
                text.push_str(" · nur in den Notizen");
            }
        }
        text
    }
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
        self.data.table = None;
        let bytes = std::fs::read(path).context(
            "CSV konnte nicht gelesen werden. Bitte prüfen, ob die Datei noch vorhanden ist und geöffnet werden darf, oder eine andere Datei wählen.",
        )?;
        self.data.table = Some(Table {
            sheet: Sheet::read(&bytes)?,
            preview: Preview::default(),
            page: 0,
            last_pass: 0,
            basis: None,
        });
        self.saved("Tabelle gelesen · Spalten und Vorschau prüfen");
        Ok(())
    }

    fn import_table(&mut self) -> Result<()> {
        let Some(table) = &mut self.data.table else {
            return Ok(());
        };
        let sheet = &table.sheet;
        // A change in the profile must never silently alter the previewed list.
        let checked = Preview::new(&self.w, sheet);
        if checked != table.preview {
            table.preview = checked;
            table.page = 0;
            self.status = "Profil geändert · Vorschau bitte erneut prüfen".into();
            return Ok(());
        }
        let mut keys = BTreeSet::new();
        let mut added = Vec::with_capacity(checked.accepted.len());
        for &index in &checked.accepted {
            let Some(mut e) = sheet.entry(&sheet.rows[index]) else {
                return Err(anyhow!("Spaltenzuordnung bitte erneut prüfen."));
            };
            log(&mut e, "Aus einer Tabelle übernommen".into());
            let known = |k: &str| self.w.entries.contains_key(k) || keys.contains(k);
            let Some((key, e)) = outside(&self.w.profile, known, e) else {
                return Err(anyhow!(
                    "Stelle bereits vorhanden. Vorschau bitte erneut prüfen."
                ));
            };
            keys.insert(key.clone());
            added.push((key, e));
        }
        self.db.add_entries(self.id, &added)?;
        let message = checked.counts(sheet);
        self.saved(&message);
        self.w.entries.extend(added);
        self.view = Default::default();
        self.data.table = None;
        Ok(())
    }

    /// Preview of a foreign table. Nothing is stored before the click.
    fn table_import(&mut self, ui: &mut Ui) -> Result<()> {
        let Some(table) = &mut self.data.table else {
            return Ok(());
        };
        let sheet = &mut table.sheet;
        let (mut run, mut cancel) = (false, false);
        ui.group(|ui| {
            ui.strong(format!("Tabelle mit {}", counted(sheet.records.len(), "Datenzeile", "Datenzeilen")));
            ui.label("Spalten zuordnen. Titel oder Arbeitgeber ist nötig, der Rest ist freiwillig.");
            for ((name, _), column) in FIELDS.iter().zip(&mut sheet.map) {
                ui.horizontal_wrapped(|ui| {
                    ui.label(*name);
                    let columns = sheet.header.iter().map(String::as_str);
                    results::choice(ui, name, "Nicht übernehmen", column, columns);
                });
            }
            let pass = ui.ctx().cumulative_pass_nr();
            let basis = (self.id, self.w.entries.len(), self.w.runs.len(), sheet.map.clone());
            if table.last_pass + 1 < pass || table.basis.as_ref() != Some(&basis) {
                table.preview = Preview::new(&self.w, sheet);
                table.basis = Some(basis);
                table.page = 0;
            }
            table.last_pass = pass;
            let preview = &table.preview;
            ui.strong(format!("Vorschau · {}", preview.counts(sheet)));
            for sample in &preview.samples {
                ui.label(sample);
            }
            let issues = &preview.issues;
            if !issues.is_empty() {
                const PAGE: usize = 10;
                let pages = issues.len().div_ceil(PAGE);
                ui.horizontal_wrapped(|ui| {
                    ui.strong(counted(issues.len(), "Zeile mit Hinweisen", "Zeilen mit Hinweisen"));
                    if pages > 1 {
                        ui.label(format!("Seite {} von {pages}", table.page + 1));
                        if table.page > 0 && ui.button("Vorherige Hinweise").clicked() {
                            table.page -= 1;
                        }
                        if table.page + 1 < pages && ui.button("Weitere Hinweise").clicked() {
                            table.page += 1;
                        }
                    }
                });
                for &issue in issues.iter().skip(table.page * PAGE).take(PAGE) {
                    ui.label(Preview::issue(sheet, issue));
                }
                ui.small("Vorhandene Stellen bleiben unverändert. Spalten oben neu zuordnen oder die Tabelle korrigieren und erneut öffnen.");
            }
            ui.horizontal_wrapped(|ui| {
                run = ui
                    .add_enabled(preview.mapped, egui::Button::new("Zeilen übernehmen"))
                    .clicked();
                cancel = ui.button("Tabelle verwerfen").clicked();
            });
        });
        if run {
            self.import_table()?;
        }
        if cancel {
            self.data.table = None;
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
                    (
                        "Bewerbungen, Merkliste und „In Arbeit“ als CSV exportieren",
                        "Bewerbungen.csv",
                        false,
                    ),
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

#[cfg(test)]
mod tests {
    use super::*;

    fn screen(app: &mut App, ctx: &egui::Context) -> String {
        let input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                [1180., 1600.].into(),
            )),
            ..Default::default()
        };
        let out = ctx.run(input, |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| app.table_import(ui).unwrap());
        });
        out.shapes
            .into_iter()
            .filter_map(|s| match s.shape {
                egui::Shape::Text(t) => Some(t.galley.text().to_string()),
                _ => None,
            })
            .collect::<Vec<_>>()
            .join("\n")
    }

    #[test]
    fn csv_preview_explains_every_problem_before_import() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let mut app = App::new(Store::open(dir.path())?, false)?;
        app.new_name = "Test".into();
        app.create()?;
        let path = dir.path().join("Liste.csv");
        std::fs::write(
            &path,
            "Stelle;Firma;Datum;Status;Link;Wiedervorlage;Notizen\r\n\
            Maler;Weiss;01.12.2026;;;;\"Text\r\nmit Umbruch\"\r\n\
            MALER;Weiss;2026-12-01;;;;\r\n\
            \r\n\
            ;;01.01.2026;;;;\r\n\
            Koch;Meier;Dez 2026;Offen;www.example.org;morgen;Original\r\n\
            Lackierer;Meyer;;;https://example.org/1?utm_source=a;;\r\n\
            Andere Stelle;Meyer;;;https://example.org/1;;\r\n",
        )?;
        app.read_table(&path)?;
        let ctx = egui::Context::default();
        let preview = screen(&mut app, &ctx);
        for expected in [
            "Vorschau · 3 Stellen übernommen · 4 Zeilen ausgelassen",
            "Zeile 4 · ausgelassen · doppelt mit Zeile 2",
            "Zeile 5 · ausgelassen · leere Zeile",
            "Zeile 6 · ausgelassen · Titel und Arbeitgeber fehlen",
            "Zeile 7 · übernommen als „Merkliste“ · Ungültig: Beworben am „Dez 2026“, Wiedervorlage „morgen“, Link „www.example.org“, Status „Offen“ · nur in den Notizen",
            "Zeile 9 · ausgelassen · doppelt mit Zeile 8",
        ] {
            assert!(preview.contains(expected), "{expected} in {preview}");
        }
        assert!(app.db.load(app.id)?.entries.is_empty());
        app.import_table()?;
        assert_eq!(app.status, "3 Stellen übernommen · 4 Zeilen ausgelassen");
        let w = app.db.load(app.id)?;
        assert_eq!(w.entries.len(), 3);
        let cook = w.entries.values().find(|e| e.job.title == "Koch").unwrap();
        assert_eq!(cook.status, "Merkliste");
        assert!(cook.applied_on.is_empty() && cook.follow_up.is_empty() && cook.job.url.is_empty());
        assert_eq!(
            cook.notes,
            "Original\nBeworben am laut Import: Dez 2026\nWiedervorlage laut Import: morgen\nLink laut Import: www.example.org\nStatus laut Import: Offen"
        );
        app.read_table(&path)?;
        let again = screen(&mut app, &ctx);
        assert!(again.contains("Zeile 2 · ausgelassen · bereits im Profil"));
        assert!(again.contains("Zeile 8 · ausgelassen · bereits im Profil"));
        assert!(again.contains("0 Stellen übernommen · 7 Zeilen ausgelassen"));
        Ok(())
    }

    #[test]
    fn large_csv_preview_pages_all_hints_and_resets_after_remapping() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let mut app = App::new(Store::open(dir.path())?, false)?;
        let path = dir.path().join("Liste.csv");
        std::fs::write(
            &path,
            format!("Stelle;Firma\n{}", "Koch;Meyer\n".repeat(5_002)),
        )?;
        app.read_table(&path)?;
        let ctx = egui::Context::default();
        let first = screen(&mut app, &ctx);
        assert!(first.contains("Seite 1 von 501"));
        assert!(first.contains("Zeile 12 · ausgelassen"));
        assert!(!first.contains("Zeile 13 · ausgelassen"));
        app.data.table.as_mut().unwrap().page = 500;
        assert!(screen(&mut app, &ctx).contains("Zeile 5003 · ausgelassen · doppelt mit Zeile 2"));
        app.data.table.as_mut().unwrap().sheet.map[1].clear();
        assert!(screen(&mut app, &ctx).contains("Seite 1 von 501"));
        Ok(())
    }

    #[test]
    fn csv_preview_rechecks_mapping_and_existing_jobs() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let mut app = App::new(Store::open(dir.path())?, false)?;
        app.new_name = "Test".into();
        app.create()?;
        let path = dir.path().join("Liste.csv");
        std::fs::write(
            &path,
            "Stelle;Firma;Datum;Korrektur\nKoch;Meier;Dez 2026;07.12.2026\n",
        )?;
        app.read_table(&path)?;
        let ctx = egui::Context::default();
        assert!(screen(&mut app, &ctx).contains("Ungültig: Beworben am „Dez 2026“"));
        app.data.table.as_mut().unwrap().sheet.map[5] = "Korrektur".into();
        let preview = screen(&mut app, &ctx);
        assert!(preview.contains("Koch · Meier · Beworben · 2026-12-07"));
        assert!(!preview.contains("Ungültig"));
        app.import_table()?;
        let w = app.db.load(app.id)?;
        let saved = w.entries.values().next().unwrap();
        assert!(saved.notes.is_empty());
        assert_eq!(saved.applied_on, "2026-12-07");
        assert_eq!(saved.status, "Beworben");

        app.read_table(&path)?;
        assert!(screen(&mut app, &ctx).contains("1 Stelle übernommen"));
        app.w
            .entries
            .values_mut()
            .next()
            .unwrap()
            .applied_on
            .clear();
        app.import_table()?;
        assert!(app.status.contains("erneut prüfen"));
        assert!(screen(&mut app, &ctx).contains("Zeile 2 · ausgelassen · bereits im Profil"));
        assert_eq!(app.db.load(app.id)?.entries.len(), 1);
        Ok(())
    }
}
