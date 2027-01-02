//! Backup, restore, CSV export and import, import from the previous version.

use super::details::{capture::outside, log};
use super::*;
use crate::store::{Candidate, Count, FIELDS, Sheet, Transfer, csv};

mod transfer;
use anyhow::Context;
use std::path::Path;

/// The progress panel can outlive its initiating control. Return to a
/// logical destination even if the table, comparison or profile changed.
#[derive(Clone, Copy, PartialEq)]
pub(super) enum Anchor {
    Backup,
    Restore,
    Comparison,
    Paused,
    Export(bool),
    Table,
    Column(usize),
    Legacy,
    Report,
}

impl Anchor {
    fn visit(self, focus: &mut Option<PageFocus>, response: egui::Response) -> egui::Response {
        if matches!(focus, Some(PageFocus::Data(at)) if *at == self) && response.enabled() {
            *focus = None;
            response.request_focus();
            response.scroll_to_me(Some(egui::Align::Center));
        }
        response
    }

    /// The first stop of a review must not activate a confirmation.
    fn notice(self, focus: &mut Option<PageFocus>, ui: &mut Ui, text: impl Into<egui::WidgetText>) {
        let label = egui::Label::new(text).sense(egui::Sense::focusable_noninteractive());
        self.visit(focus, ui.add(label));
    }
}

#[derive(Default)]
pub(super) struct Data {
    report: Vec<Count>,
    backup: Option<Candidate>,
    pub(super) confirmed: bool,
    revision: ((u64, Option<i64>), bool),
    pub(super) table: Option<Table>,
    pub(super) transfer: Option<Transfer>,
}

pub(super) struct Table {
    sheet: Sheet,
    preview: Preview,
    page: usize,
    // If a remap is cancelled, keep the chosen columns but never apply the
    // obsolete preview or restart the cancelled work on the next frame.
    paused: bool,
    basis: Basis,
}

type Basis = (i64, usize, usize, [String; FIELDS.len()]);

fn basis(id: i64, w: &Workspace, sheet: &Sheet) -> Basis {
    (id, w.entries.len(), w.runs.len(), sheet.map.clone())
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
    Extra,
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
    fn new(w: &Workspace, sheet: &Sheet, transfer: &Transfer) -> Result<Self> {
        use std::collections::HashMap;
        // Without a link the same application is recognised by its details.
        let identity = |job: &Job, applied_on: &str| {
            [
                job.title.as_str(),
                job.company.as_str(),
                job.location.as_str(),
                applied_on,
            ]
            .map(|s| s.trim().to_lowercase())
        };
        fn previous<K: Eq + std::hash::Hash>(
            seen: &mut HashMap<K, Problem>,
            key: K,
            line: usize,
        ) -> Option<Problem> {
            use std::collections::hash_map::Entry;
            match seen.entry(key) {
                Entry::Occupied(value) => Some(*value.get()),
                Entry::Vacant(slot) => {
                    slot.insert(Problem::Duplicate(line));
                    None
                }
            }
        }
        let mut seen = HashMap::with_capacity(w.entries.len());
        let mut links = HashMap::new();
        for (key, entry) in &w.entries {
            transfer.check()?;
            // A provider can move a posting while its storage key stays
            // fixed. Both exports must be recognised when read back.
            let mut remember = |job: &Job| {
                seen.insert(identity(job, &entry.applied_on), Problem::Existing);
                if !job.url.is_empty() && job.url != *key {
                    links.insert(job.key(), Problem::Existing);
                }
            };
            remember(&entry.job);
            if application_status(&entry.status)
                && let Some(job) = &entry.applied_job
                && job != &entry.job
            {
                remember(job);
            }
        }
        let mut preview = Self::default();
        for (record, &(line, index)) in sheet.records.iter().enumerate() {
            transfer.check()?;
            let Some(index) = index else {
                preview.issues.push((record, Problem::Empty));
                continue;
            };
            let Some((e, warnings)) = sheet.checked_entry(&sheet.rows[index]) else {
                let why = if sheet.extra_values(&sheet.rows[index]) {
                    Problem::Extra
                } else {
                    Problem::Missing
                };
                preview.issues.push((record, why));
                continue;
            };
            preview.mapped = true;
            let duplicate = if e.job.url.is_empty() {
                previous(&mut seen, identity(&e.job, &e.applied_on), line)
            } else {
                let key = e.job.key();
                if w.entries.contains_key(&key) {
                    Some(Problem::Existing)
                } else {
                    previous(&mut links, key, line)
                }
            };
            if let Some(reason) = duplicate {
                preview.issues.push((record, reason));
                continue;
            }
            if !warnings.is_empty() {
                preview.issues.push((record, Problem::Invalid));
            }
            if preview.samples.len() < 3 {
                preview.samples.push(tr_format!(
                    "Row {line} · {}",
                    "Zeile {line} · {}",
                    summary(&e)
                ));
            }
            preview.accepted.push(index);
        }
        Ok(preview)
    }

    fn counts(&self, sheet: &Sheet) -> String {
        let added = self.accepted.len();
        tr_format!(
            "{} imported · {} skipped",
            "{} übernommen · {} ausgelassen",
            counted(added, tr!("Job", "Stelle"), tr!("Jobs", "Stellen")),
            counted(
                sheet.records.len() - added,
                tr!("Row", "Zeile"),
                tr!("Rows", "Zeilen")
            )
        )
    }

    fn issue(sheet: &Sheet, (record, problem): (usize, Problem)) -> String {
        let (line, index) = sheet.records[record];
        let Some((e, warnings)) = index.and_then(|i| sheet.checked_entry(&sheet.rows[i])) else {
            let why = match problem {
                Problem::Empty => tr!("empty row", "leere Zeile"),
                Problem::Extra => tr!(
                    "more values than columns · check delimiter and headers",
                    "mehr Werte als Spalten · Trennzeichen und Überschriften prüfen"
                ),
                _ => tr!("Missing title and employer", "Titel und Arbeitgeber fehlen"),
            };
            return tr_format!(
                "Row {line} · skipped · {why}",
                "Zeile {line} · ausgelassen · {why}"
            );
        };
        let mut text = match problem {
            Problem::Existing => tr_format!(
                "Row {line} · skipped · already in profile · {}",
                "Zeile {line} · ausgelassen · bereits im Profil · {}",
                summary(&e)
            ),
            Problem::Duplicate(first) => {
                tr_format!(
                    "Row {line} · skipped · duplicate of row {first}",
                    "Zeile {line} · ausgelassen · doppelt mit Zeile {first}"
                )
            }
            _ => tr_format!(
                "Row {line} · imported as “{}”",
                "Zeile {line} · übernommen als „{}“",
                e.status
            ),
        };
        if !warnings.is_empty() {
            text.push_str(tr!(" · Invalid: ", " · Ungültig: "));
            text.push_str(&warnings.join(", "));
            if problem == Problem::Invalid {
                text.push_str(tr!(" · in notes only", " · nur in den Notizen"));
            }
        }
        text
    }
}

fn publish_csv(path: &Path, text: &str, transfer: &Transfer) -> Result<()> {
    let output = documents::Output::for_format(path, "csv")?;
    write_table(&output, text, transfer)
}

fn write_table(output: &documents::Output, text: &str, transfer: &Transfer) -> Result<()> {
    transfer.check()?;
    output.write_when(text.as_bytes(), || transfer.commit()).context(
        tr!("Could not save CSV. Close the file in Excel or choose another writable folder.", "CSV konnte nicht gespeichert werden. Datei in Excel schließen oder einen anderen Ordner mit Schreibzugriff wählen.")
    )
}

pub(super) fn write_csv(path: &Path, text: &str) -> Result<()> {
    publish_csv(path, text, &Transfer::default())
}

impl App {
    fn return_to_data(&mut self, target: Anchor) {
        if self.page == Page::Settings || self.choosing_profile() {
            self.focus_content = Some(PageFocus::Data(target));
        }
    }

    pub(super) fn export_csv(&mut self, path: &Path, all: bool) -> Result<()> {
        let output = documents::Output::for_format(path, "csv")?;
        self.run_transfer(
            tr!("Saving CSV…", "CSV-Tabelle wird gespeichert …"),
            Anchor::Export(all),
            move |_, transfer, w, _| {
                let entries = w.entries.values().take_while(|_| !transfer.cancelled());
                // A direct jump from Search to Settings bypasses the results
                // view. Rate just the exported jobs here, on the CSV worker.
                let profile = &w.profile;
                let table = if !all {
                    w.application_csv(transfer)
                } else if profile.ranked == rules(profile) {
                    csv(entries)
                } else {
                    crate::store::csv_with_scores(entries, |e| {
                        profile.judge(&e.job).map_or(0, |(score, _)| score)
                    })
                };
                write_table(&output, &table, transfer)?;
                Ok(Box::new(|app| {
                    app.saved(tr!(
                        "CSV exported · Includes notes and application status",
                        "CSV exportiert · enthält Notizen und Bewerbungsstatus"
                    ));
                    Ok(())
                }))
            },
        )
    }

    pub(super) fn read_table(&mut self, path: &Path) -> Result<()> {
        let path = path.to_owned();
        let id = self.id;
        self.run_transfer(
            tr!(
                "Reading CSV and preparing preview…",
                "CSV lesen und Vorschau vorbereiten …"
            ),
            Anchor::Table,
            move |_, transfer, w, _| {
                let sheet = Sheet::open(&path, transfer)?;
                let table = Table {
                    preview: Preview::new(w, &sheet, transfer)?,
                    page: 0,
                    paused: false,
                    basis: basis(id, w, &sheet),
                    sheet,
                };
                Ok(Box::new(move |app| {
                    app.data.table = Some(table);
                    app.saved(tr!(
                        "Table loaded · Check columns and preview",
                        "Tabelle gelesen · Spalten und Vorschau prüfen"
                    ));
                    Ok(())
                }))
            },
        )
    }

    fn refresh_table(&mut self) -> Result<()> {
        let id = self.id;
        let table = self
            .data
            .table
            .as_mut()
            .context(tr!("Select a table.", "Bitte Tabelle auswählen."))?;
        table.paused = true;
        let target = table
            .sheet
            .map
            .iter()
            .zip(&table.basis.3)
            .position(|(now, old)| now != old)
            .map_or(Anchor::Table, Anchor::Column);
        self.run_transfer(
            tr!("Review column mapping…", "Spaltenzuordnung prüfen …"),
            target,
            move |_, transfer, w, data| {
                let table = data
                    .table
                    .as_ref()
                    .context(tr!("Select a table.", "Bitte Tabelle auswählen."))?;
                let preview = Preview::new(w, &table.sheet, transfer)?;
                let basis = basis(id, w, &table.sheet);
                Ok(Box::new(move |app| {
                    if let Some(table) = &mut app.data.table {
                        table.preview = preview;
                        table.page = 0;
                        table.basis = basis;
                        table.paused = false;
                    }
                    app.saved(tr!("Preview updated", "Vorschau aktualisiert"));
                    Ok(())
                }))
            },
        )
    }

    fn import_table(&mut self) -> Result<()> {
        let id = self.id;
        self.run_transfer(tr!("Checking table and importing jobs…", "Tabelle prüfen und Stellen übernehmen …"), Anchor::Table, move |db, transfer, w, data| {
            let table = data.table.as_ref().context(tr!("Select a table.", "Bitte Tabelle auswählen."))?;
            let sheet = &table.sheet;
            // A change in the profile must never silently alter the previewed list.
            let checked = Preview::new(w, sheet, transfer)?;
            let basis = basis(id, w, sheet);
            if checked != table.preview || basis != table.basis {
                return Ok(Box::new(move |app| {
                    if let Some(table) = &mut app.data.table {
                        table.preview = checked;
                        table.basis = basis;
                        table.page = 0;
                        table.paused = false;
                    }
                    app.status = tr!("Profile changed · Review the preview again", "Profil geändert · Vorschau bitte erneut prüfen").into();
                    Ok(())
                }));
            }
            let mut keys = BTreeSet::new();
            let mut added = Vec::with_capacity(checked.accepted.len());
            for &index in &checked.accepted {
                transfer.check()?;
                let Some(mut e) = sheet.entry(&sheet.rows[index]) else {
                    return Err(anyhow!(tr!("Check the column mapping again.", "Spaltenzuordnung bitte erneut prüfen.")));
                };
                log(&mut e, tr!("Imported from a table", "Aus einer Tabelle übernommen").into());
                let known = |k: &str| w.entries.contains_key(k) || keys.contains(k);
                let Some((key, e)) = outside(&w.profile, known, e) else {
                    return Err(anyhow!(tr!("Job already exists. Review the preview again.", "Stelle bereits vorhanden. Vorschau bitte erneut prüfen.")));
                };
                keys.insert(key.clone());
                added.push((key, e));
            }
            db.add_entries(id, &added).context(tr!("Could not import table. Check free space and write permissions, then try again.", "Tabelle konnte nicht übernommen werden. Bitte freien Speicher und Schreibrechte prüfen und erneut versuchen."))?;
            let message = checked.counts(sheet);
            w.entries.extend(added);
            data.table = None;
            Ok(Box::new(move |app| {
                app.saved(&message);
                app.view = Default::default();
                Ok(())
            }))
        })
    }

    /// Preview of a foreign table. Nothing is stored before the click.
    fn table_import(&mut self, ui: &mut Ui) -> Result<()> {
        let Some(table) = &mut self.data.table else {
            return Ok(());
        };
        let sheet = &mut table.sheet;
        let (mut run, mut cancel, mut refresh) = (false, false, false);
        ui.group(|ui| {
            ui.strong(tr_format!("Table with {}", "Tabelle mit {}", counted(sheet.records.len(), tr!("Data row", "Datenzeile"), tr!("Data rows", "Datenzeilen"))));
            ui.label(tr!("Match columns. Title or employer is required. Other fields are optional.", "Spalten zuordnen. Titel oder Arbeitgeber ist nötig, der Rest ist freiwillig."));
            for (i, ((name, _), column)) in FIELDS.iter().zip(&mut sheet.map).enumerate() {
                ui.horizontal_wrapped(|ui| {
                    ui.label(crate::language::label(name));
                    let columns = sheet.header.iter().map(String::as_str);
                    let choice = results::choice_with(ui, crate::language::label(name), tr!("Skip", "Nicht übernehmen"), column, columns, |text| text);
                    Anchor::Column(i).visit(&mut self.focus_content, choice);
                });
            }
            if basis(self.id, &self.w, sheet) != table.basis {
                ui.label(tr!("Preview does not match the selected columns or profile yet.", "Die Vorschau passt noch nicht zu den gewählten Spalten oder zum Profil."));
                refresh = !table.paused || ui.button(tr!("Refresh preview", "Vorschau aktualisieren")).clicked();
                cancel = ui.button(tr!("Discard table", "Tabelle verwerfen")).clicked();
                return;
            }
            let preview = &table.preview;
            ui.strong(tr_format!("Preview · {}", "Vorschau · {}", preview.counts(sheet)));
            for sample in &preview.samples {
                ui.label(sample);
            }
            let issues = &preview.issues;
            if !issues.is_empty() {
                const PAGE: usize = 10;
                let pages = issues.len().div_ceil(PAGE);
                let focus_first = ui.horizontal_wrapped(|ui| {
                    ui.strong(counted(issues.len(), tr!("row with warnings", "Zeile mit Hinweisen"), tr!("rows with warnings", "Zeilen mit Hinweisen")));
                    page_controls(ui, &mut table.page, pages, tr!("Previous notices", "Vorherige Hinweise"), tr!("More notices", "Weitere Hinweise"))
                }).inner;
                for (i, &issue) in issues.iter().skip(table.page * PAGE).take(PAGE).enumerate() {
                    let text = Preview::issue(sheet, issue);
                    if i == 0 && pages > 1 {
                        // A further Enter must not apply or discard a preview.
                        let first = ui.add(egui::Label::new(text)
                            .sense(egui::Sense::focusable_noninteractive()));
                        if focus_first {
                            first.request_focus();
                            first.scroll_to_me(None);
                        }
                    } else {
                        ui.label(text);
                    }
                }
                ui.small(tr!("Existing jobs remain unchanged. Remap columns above or fix and reopen the table.", "Vorhandene Stellen bleiben unverändert. Spalten oben neu zuordnen oder die Tabelle korrigieren und erneut öffnen."));
            }
            ui.horizontal_wrapped(|ui| {
                run = ui
                    .add_enabled(preview.mapped, egui::Button::new(tr!("Import rows", "Zeilen übernehmen")))
                    .clicked();
                cancel = ui.button(tr!("Discard table", "Tabelle verwerfen")).clicked();
            });
        });
        if refresh && !cancel && !self.busy() {
            self.refresh_table()?;
        } else if run {
            self.import_table()?;
        }
        if cancel {
            self.data.table = None;
            self.status = tr!(
                "Preview discarded · No jobs imported",
                "Vorschau verworfen · keine Stellen übernommen"
            )
            .into();
            self.return_to_data(Anchor::Table);
        }
        Ok(())
    }

    pub(super) fn choose_backup(&mut self, ui: &mut Ui) -> Result<()> {
        if Anchor::Restore
            .visit(
                &mut self.focus_content,
                ui.button(tr!("Restore backup", "Sicherung wiederherstellen")),
            )
            .clicked()
            && let Some(path) = self
                .dialog
                .clone()
                .set_title(tr!(
                    "Choose a JobFINDER backup to verify",
                    "JobFINDER-Sicherung zur Prüfung auswählen"
                ))
                .add_filter(tr!("Backup", "Sicherung"), &["sqlite3"])
                .add_filter(tr!("All files", "Alle Dateien"), &["*"])
                .pick_file()
        {
            self.check_backup(&path)?;
            self.open_page(Page::Settings);
        }
        Ok(())
    }

    pub(super) fn choose_legacy(&mut self, ui: &mut Ui) -> Result<bool> {
        if Anchor::Legacy
            .visit(
                &mut self.focus_content,
                ui.button(tr!(
                    "Import previous database",
                    "Alte Datenbank importieren"
                )),
            )
            .clicked()
            && let Some(path) = self
                .dialog
                .clone()
                .set_title(tr!(
                    "Choose a copy of the SQLite database (version 0008)",
                    "Kopie der SQLite-Datenbank (Stand 0008) auswählen"
                ))
                .pick_file()
        {
            self.import_file(&path)?;
            self.open_page(Page::Settings);
            return Ok(true);
        }
        Ok(false)
    }

    pub(super) fn recovery(&mut self, ui: &mut Ui) -> Result<()> {
        design::title(ui, tr!("Open profile", "Profil öffnen"));
        Anchor::Paused.notice(&mut self.focus_content, ui, tr!("Scheduled searches stay off until you open a profile. Due searches can then start online immediately.", "Geplante Suchen bleiben aus, bis du ein Profil öffnest. Dann können fällige Suchen sofort online starten."));
        ui.add_space(8.);
        if design::surface(ui, |ui| self.backup_options(ui))? {
            return Ok(());
        }
        design::surface(ui, |ui| self.existing_profiles(ui))
    }

    fn existing_profiles(&mut self, ui: &mut Ui) -> Result<()> {
        design::section(ui, tr!("Existing profiles", "Vorhandene Profile"));
        design::hint(
            ui,
            tr!(
                "Opening a profile leaves all other profiles unchanged.",
                "Beim Öffnen eines Profils bleiben alle anderen Profile unverändert."
            ),
        );
        for (id, name) in &self.profiles {
            let button = egui::Button::new(tr_format!(
                "Open profile · {name}",
                "Profil öffnen · {name}"
            ))
            .wrap();
            if ui.add(button).clicked() {
                return self.switch(*id);
            }
        }
        Ok(())
    }

    fn backup_options(&mut self, ui: &mut Ui) -> Result<bool> {
        let recovery = self.choosing_profile();
        if self.data.backup.is_none() {
            let compact = self.settings_in_bar(ui.ctx());
            if !compact {
                design::section(
                    ui,
                    tr!("Backup and restore", "Sicherung und Wiederherstellung"),
                );
            }
            if !recovery {
                let details = if compact {
                    tr!("Notes and documents", "Notizen und Unterlagen")
                } else {
                    tr!(
                        "notes, search runs, resumes, attachments and submission blocks",
                        "Notizen, Suchläufen, Lebensläufen, Anlagen und Versandsperren"
                    )
                };
                let scope = RichText::new(tr_format!(
                    "JobFINDER backs up all profiles with jobs, applications, drafts, {details}. Excludes API keys and unfinished import data.",
                    "JobFINDER sichert alle Profile mit Stellen, Bewerbungen, Entwürfen, {details}. API-Schlüssel und unfertige Eingaben beim Import sind ausgenommen."
                ));
                ui.label(if compact { scope.small() } else { scope });
                ui.label(
                    design::bold(
                        ui,
                        tr!(
                            "This file is unencrypted. Store it securely.",
                            "Die Datei ist unverschlüsselt. Speichere sie geschützt."
                        ),
                        17.,
                    )
                    .color(ui.visuals().warn_fg_color),
                );
            }
            design::hint(
                ui,
                tr!(
                    "Local profiles will be replaced only after you review and confirm.",
                    "Erst nach Prüfung und Bestätigung werden alle lokalen Profile ersetzt."
                ),
            );
        }
        ui.horizontal_wrapped(|ui| -> Result<()> {
            design::quiet_actions(ui);
            if !recovery
                && Anchor::Backup
                    .visit(
                        &mut self.focus_content,
                        design::primary_response(
                            ui,
                            tr!("Back up all profiles", "Sicherung aller Profile erstellen"),
                        ),
                    )
                    .clicked()
                && let Some(path) = self
                    .dialog
                    .clone()
                    .set_title(tr!(
                        "Save an unencrypted backup of all profiles",
                        "Unverschlüsselte Sicherung aller Profile speichern"
                    ))
                    .add_filter(tr!("JobFINDER backup", "JobFINDER-Sicherung"), &["sqlite3"])
                    .set_file_name("JobFINDER-Backup.sqlite3")
                    .save_file()
            {
                self.create_backup(&path)?;
            }
            self.choose_backup(ui)?;
            Ok(())
        })
        .inner?;
        if self.data.transfer.is_some() {
            return Ok(true);
        }
        if let Some(backup) = &self.data.backup {
            let pending = self.unfinished_input();
            let mut restore = false;
            let mut cancel = false;
            ui.add_space(8.);
            Anchor::Comparison.notice(
                &mut self.focus_content,
                ui,
                RichText::new(tr!(
                    "Review before restoring",
                    "Vor dem Wiederherstellen prüfen"
                ))
                .heading(),
            );
            design::hint(
                ui,
                tr_format!(
                    "Selected file · {}",
                    "Ausgewählte Datei · {}",
                    backup.file.display()
                ),
            );
            ui.label(tr!("The app imports the reviewed preview copy. Select the file again if it changes.", "Die App übernimmt die geprüfte Kopie aus der Vorschau. Bei Änderungen bitte die Datei erneut auswählen."));
            let sides = [
                (
                    tr!("On this computer", "Auf diesem Rechner"),
                    backup.current.as_ref().map(|(p, n)| (p, *n)),
                ),
                (
                    tr!("Verified backup", "Geprüfte Sicherung"),
                    Some((&backup.profiles, backup.attempts)),
                ),
            ];
            let side = |ui: &mut Ui, index: usize| {
                let (title, data) = sides[index];
                ui.label(design::bold(ui, title, 18.));
                let Some((profiles, attempts)) = data else {
                    ui.label(tr!("Some local data could not be counted. You can still restore a backup.", "Die lokalen Daten lassen sich nicht vollständig zählen. Die Wiederherstellung bleibt möglich."));
                    return;
                };
                ui.label(format!(
                    "{}, {}",
                    counted(
                        profiles.len(),
                        tr!("Profile", "Profil"),
                        tr!("Profiles", "Profile")
                    ),
                    counted(
                        attempts,
                        tr!("Sending blocked", "Versandsperre"),
                        tr!("Sending restrictions", "Versandsperren")
                    )
                ));
                for p in profiles {
                    ui.label(format!(
                        "{}: {}, {}, {}, {}{}",
                        p.name,
                        counted(p.jobs, tr!("Job", "Stelle"), tr!("Jobs", "Stellen")),
                        counted(
                            p.runs,
                            tr!("Search run", "Suchlauf"),
                            tr!("Search runs", "Suchläufe")
                        ),
                        if p.unreadable {
                            tr!("Unreadable profile", "Profil nicht lesbar")
                        } else if p.cv {
                            tr!("with resume", "mit Lebenslauf")
                        } else {
                            tr!("without resume", "ohne Lebenslauf")
                        },
                        counted(p.files, tr!("File", "Datei"), tr!("Files", "Dateien")),
                        if p.scheduled {
                            tr!(", scheduled search on", ", geplante Suche aktiv")
                        } else {
                            ""
                        }
                    ));
                }
            };
            ui.separator();
            if ui.available_width() >= 750. {
                ui.columns(2, |cols| {
                    side(&mut cols[0], 0);
                    side(&mut cols[1], 1);
                });
            } else {
                side(ui, 0);
                ui.add_space(6.);
                side(ui, 1);
            }
            ui.separator();
            ui.label(tr!("Replaces all local profiles, jobs, applications, search runs and documents. Keeps submission blocks from both copies.", "Alle lokalen Profile mit Stellen, Bewerbungen, Suchläufen und Unterlagen werden ersetzt. Die Versandsperren beider Seiten bleiben erhalten."));
            if !recovery && backup.has_schedule() {
                ui.label(tr!("Select a profile after restoring. Due searches can start online as soon as you open it.", "Wähle nach der Wiederherstellung ein Profil. Beim Öffnen können fällige Suchen sofort online starten."));
            }
            design::hint(
                ui,
                tr_format!(
                    "JobFINDER first saves an unencrypted backup of your data in {}",
                    "JobFINDER sichert vorher den aktuellen Stand unverschlüsselt in {}",
                    self.db.backups().display()
                ),
            );
            if backup.profiles.is_empty() {
                ui.colored_label(
                    ui.visuals().error_fg_color,
                    tr!("This backup contains no profiles. Restoring it will clear your profile list.", "Diese Sicherung enthält keine Profile. Danach ist die Profilliste leer."),
                );
            }
            if pending {
                ui.label(design::bold(ui,tr!("Unsaved jobs, links and previews across all profiles will be lost. Backups exclude them.", "Noch nicht übernommene Stellen, Links und Vorschauen aller Profile gehen verloren. Sie sind in keiner Sicherung enthalten."),17.));
            }
            ui.checkbox(
                &mut self.data.confirmed,
                tr!(
                    "Replace current data with this backup",
                    "Aktuelle Daten durch diese Sicherung ersetzen"
                ),
            );
            ui.horizontal_wrapped(|ui| {
                restore = ui
                    .add_enabled(
                        self.data.confirmed,
                        egui::Button::new(tr!("Restore now", "Jetzt wiederherstellen")),
                    )
                    .clicked();
                cancel = ui
                    .button(tr!("Cancel restore", "Wiederherstellung abbrechen"))
                    .clicked();
            });
            if restore {
                self.restore_backup()?;
                return Ok(true);
            }
            if cancel {
                self.data.backup = None;
                self.data.confirmed = false;
                self.return_to_data(Anchor::Restore);
                self.status = tr!(
                    "Restore canceled. Your local data is unchanged.",
                    "Wiederherstellung abgebrochen. Die lokalen Daten bleiben erhalten."
                )
                .into();
            }
            return Ok(true);
        }
        Ok(false)
    }

    /// True after the workspace was replaced or extended: the caller must not go on drawing.
    pub(super) fn data(&mut self, ui: &mut Ui) -> Result<bool> {
        if design::surface(ui, |ui| self.backup_options(ui))? {
            return Ok(true);
        }
        design::surface(ui, |ui| self.import_and_export(ui))
    }

    fn import_and_export(&mut self, ui: &mut Ui) -> Result<bool> {
        if self.id != 0 {
            design::section(
                ui,
                tr!("Tables for this profile", "Tabellen für dieses Profil"),
            );
            design::hint(
                ui,
                tr!(
                    "Exports include notes and application status. Review the preview before importing. Existing jobs are kept.",
                    "Exporte enthalten auch Notizen und Bewerbungsstatus. Beim Import prüfst du die Vorschau. Vorhandene Stellen bleiben erhalten."
                ),
            );
            ui.horizontal_wrapped(|ui| -> Result<()> {
                design::quiet_actions(ui);
                for (label, file, all) in [
                    (
                        tr!("Export jobs as CSV", "Stellen als CSV exportieren"),
                        tr!("Jobs.csv", "Stellen.csv"),
                        true,
                    ),
                    (
                        tr!(
                            "Export applications, saved and in-progress jobs as CSV",
                            "Bewerbungen, Merkliste und „In Arbeit“ als CSV exportieren"
                        ),
                        tr!("Applications.csv", "Bewerbungen.csv"),
                        false,
                    ),
                ] {
                    if Anchor::Export(all)
                        .visit(
                            &mut self.focus_content,
                            ui.add(egui::Button::new(label).wrap()),
                        )
                        .clicked()
                        && let Some(path) = self
                            .dialog
                            .clone()
                            .add_filter(tr!("CSV file", "CSV-Tabelle"), &["csv"])
                            .set_file_name(file)
                            .save_file()
                    {
                        self.export_csv(&path, all)?;
                    }
                }
                if Anchor::Table
                    .visit(
                        &mut self.focus_content,
                        ui.button(tr!("Import table (CSV)", "Tabelle (CSV) importieren")),
                    )
                    .clicked()
                    && let Some(path) = self
                        .dialog
                        .clone()
                        .add_filter(tr!("CSV file", "CSV-Tabelle"), &["csv", "txt", "tsv"])
                        .pick_file()
                {
                    self.read_table(&path)?;
                }
                Ok(())
            })
            .inner?;
            if self.data.transfer.is_some() {
                return Ok(true);
            }
            self.table_import(ui)?;
            if self.data.transfer.is_some() {
                return Ok(true);
            }
            ui.separator();
        }
        let reveal = matches!(
            self.focus_content,
            Some(PageFocus::Data(Anchor::Legacy | Anchor::Report))
        );
        design::disclosure(
            ui,
            tr!(
                "Data from previous version",
                "Daten aus der früheren Version"
            ),
            reveal,
            |ui| self.legacy_import(ui),
        )
        .unwrap_or(Ok(false))
    }

    fn legacy_import(&mut self, ui: &mut Ui) -> Result<bool> {
        design::hint(
            ui,
            tr!(
                "Close the old version and choose a copy of the SQLite database (version 0008). The copy is unchanged. Old profiles are added as new profiles.",
                "Beende die alte Version und wähle eine Kopie der SQLite-Datenbank (Stand 0008). Die Kopie bleibt unverändert. Alte Profile kommen als neue Profile hinzu."
            ),
        );
        if self.id != 0 {
            design::hint(
                ui,
                tr!(
                    "If the previous database has no profile, its sources are added to this profile.",
                    "Hat die alte Datenbank kein Profil, werden ihre Quellen dem aktuellen Profil hinzugefügt."
                ),
            );
        }
        if self.choose_legacy(ui)? {
            return Ok(true);
        }
        if !self.data.report.is_empty() {
            Anchor::Report.notice(
                &mut self.focus_content,
                ui,
                RichText::new(tr!("Import report", "Importbericht")).heading(),
            );
        }
        for c in &self.data.report {
            ui.label(tr_format!(
                "{}: {} read · {} imported · {} skipped",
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
    use crate::ui::tests::finish;

    #[test]
    fn legacy_import_keeps_the_custom_csv_mapping_with_its_profile() -> Result<()> {
        for sources_only in [false, true] {
            let dir = tempfile::tempdir()?;
            let old = dir.path().join("Alt.db");
            let db = rusqlite::Connection::open(&old)?;
            db.execute_batch(&include_str!("../store/legacy_0008.sql").replace("\r\n", "\n"))?;
            if sources_only {
                db.execute_batch(
                    "DELETE FROM search_profiles; DELETE FROM search_runs;
                     DELETE FROM search_run_results; DELETE FROM search_run_sources;
                     DELETE FROM resumes; DELETE FROM application_attempts;",
                )?;
            }
            drop(db);
            let mut app = App::new(Store::open(dir.path())?, false)?;
            app.new_name = "Bisher".into();
            app.create()?;
            let owner = app.id;
            let csv = dir.path().join("Stellen.csv");
            std::fs::write(&csv, "Aufgabe;Firma\nTestrolle;Nur hier\n")?;
            app.read_table(&csv)?;
            finish(&mut app)?;
            app.data.table.as_mut().unwrap().sheet.map[0] = "Aufgabe".into();
            app.refresh_table()?;
            finish(&mut app)?;
            app.import_file(&old)?;
            finish(&mut app)?;
            assert_eq!(app.id == owner, sources_only);
            if !sources_only {
                assert!(app.data.table.is_none());
                app.switch(owner)?;
            }
            assert!(app.data.table.is_some());
            assert!(app.w.entries.is_empty());
            app.import_table()?;
            finish(&mut app)?;
            let saved = app.db.load(owner)?;
            assert_eq!(
                saved.entries.values().next().unwrap().job.title,
                "Testrolle"
            );
        }
        Ok(())
    }

    #[test]
    fn a_csv_preview_can_only_be_imported_from_its_own_profile() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let mut app = App::new(Store::open(dir.path())?, false)?;
        app.new_name = "Erstes".into();
        app.create()?;
        let id = app.id;
        let csv = dir.path().join("Stellen.csv");
        std::fs::write(&csv, "Titel;Firma\nTestrolle;Nur A\n")?;
        app.read_table(&csv)?;
        finish(&mut app)?;
        assert!(app.data.table.is_some());
        app.new_name = "Zweites".into();
        app.create()?;
        assert!(app.data.table.is_none());
        assert!(app.w.entries.is_empty());
        app.switch(id)?;
        assert!(app.data.table.is_some());
        app.import_table()?;
        finish(&mut app)?;
        assert!(
            app.db
                .load(id)?
                .entries
                .values()
                .any(|e| e.job.title == "Testrolle")
        );
        Ok(())
    }

    fn duplicate_jobs(app: &mut App) -> [String; 2] {
        ["Arbeitnow", "Personio"].map(|source| {
            app.w
                .add(
                    Job {
                        id: format!("{source}:test:10"),
                        source: source.into(),
                        title: "Koch".into(),
                        company: "Beispielküche GmbH".into(),
                        location: "Bonn".into(),
                        url: format!("https://example.invalid/{source}/10"),
                        ..Default::default()
                    },
                    None,
                )
                .unwrap()
        })
    }

    #[test]
    fn application_csv_uses_group_decision_tracker_and_original_posting() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let mut app = App::new(Store::open(dir.path())?, false)?;
        app.new_name = "Test".into();
        app.create()?;
        let [feed, own] = duplicate_jobs(&mut app);
        let path = dir.path().join("Liste.csv");
        let tracker = app.w.entries.get_mut(&feed).unwrap();
        tracker.status = "Merkliste".into();
        tracker.tracking_revision = 1;
        tracker.follow_up = "2026-03-20".into();
        tracker.notes = "Kontakt im Büro".into();
        tracker.next_task = "Anrufen".into();
        let sent = app.w.entries.get_mut(&own).unwrap();
        sent.status = "Beworben".into();
        sent.applied_on = "2026-03-05".into();
        sent.origin = "Jobbörse".into();
        sent.channel = "Portal".into();
        sent.applied_job = Some(Job {
            title: "Küchenleitung".into(),
            url: "https://example.invalid/alt".into(),
            ..sent.job.clone()
        });
        assert_eq!(app.w.status_key(&feed), own);
        assert_eq!(app.w.tracker(&own), feed);
        app.export_csv(&path, false)?;
        finish(&mut app)?;
        let sheet = Sheet::read(&std::fs::read(&path)?)?;
        assert_eq!(sheet.rows.len(), 1);
        let entry = sheet.entry(&sheet.rows[0]).unwrap();
        assert_eq!(entry.status, "Beworben");
        assert_eq!(entry.applied_on, "2026-03-05");
        assert_eq!(entry.channel, "Portal");
        assert_eq!(entry.origin, "Jobbörse");
        assert_eq!(entry.job.title, "Küchenleitung");
        assert_eq!(entry.job.url, "https://example.invalid/alt");
        assert_eq!(entry.notes, "Kontakt im Büro");
        assert_eq!(entry.follow_up, "2026-03-20");
        assert_eq!(entry.next_task, "Anrufen");

        let corrected = app.w.entries.get_mut(&own).unwrap();
        corrected.status = "Ignoriert".into();
        corrected.decision_revision = 2;
        app.export_csv(&path, false)?;
        finish(&mut app)?;
        assert_eq!(std::fs::read_to_string(&path)?.lines().count(), 1);
        app.export_csv(&path, true)?;
        finish(&mut app)?;
        let all = Sheet::read(&std::fs::read(&path)?)?;
        assert_eq!(all.rows.len(), 2);
        assert!(
            all.rows
                .iter()
                .all(|r| all.entry(r).unwrap().job.title == "Koch")
        );
        Ok(())
    }

    #[test]
    fn application_csv_keeps_two_submissions_and_their_own_records() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let mut app = App::new(Store::open(dir.path())?, false)?;
        app.new_name = "Test".into();
        app.create()?;
        let [feed, own] = duplicate_jobs(&mut app);
        assert_eq!(app.w.group(&feed).len(), 2);
        for (key, status, date) in [
            (&feed, "Beworben", "2026-01-03"),
            (&own, "Gespräch", "2026-01-04"),
        ] {
            let e = app.w.entries.get_mut(key).unwrap();
            e.status = status.into();
            e.applied_on = date.into();
            e.notes = format!("Notiz {date}");
            e.next_task = format!("Aufgabe {date}");
            e.follow_up = date.into();
        }
        let path = dir.path().join("Liste.csv");
        app.export_csv(&path, false)?;
        finish(&mut app)?;
        let sheet = Sheet::read(&std::fs::read(&path)?)?;
        assert_eq!(sheet.rows.len(), 2);
        for row in &sheet.rows {
            let e = sheet.entry(row).unwrap();
            let original = &app.w.entries[&e.job.key()];
            assert_eq!(e.status, original.status);
            assert_eq!(e.applied_on, original.applied_on);
            assert_eq!(e.notes, original.notes);
            assert_eq!(e.next_task, original.next_task);
            assert_eq!(e.follow_up, original.follow_up);
        }
        Ok(())
    }

    #[test]
    fn csv_preview_recognises_moved_postings_and_submission_snapshots() -> Result<()> {
        let mut w = Workspace::default();
        let mut job = Job {
            id: "Personio:test:10".into(),
            source: "Personio".into(),
            title: "Koch".into(),
            company: "Meier".into(),
            url: "https://example.invalid/start".into(),
            ..Default::default()
        };
        let key = w.add(job.clone(), None).unwrap();
        job.url = "https://example.invalid/gesendet".into();
        let submission = w.entries.get_mut(&key).unwrap();
        submission.applied_job = Some(job.clone());
        submission.applied_on = "2026-03-01".into();
        submission.status = "Beworben".into();
        job.url = "https://example.invalid/heute".into();
        job.title = "Küchenleitung".into();
        assert_eq!(w.add(job, None).as_ref(), Some(&key));
        let sheet = Sheet::read(
            "Titel;Firma;Datum;Link\n\
            Küchenleitung;Meier;2026-03-01;https://example.invalid/heute?utm_source=csv\n\
            Koch;Meier;2026-03-01;https://example.invalid/gesendet\n\
            Koch;Meier;2026-03-01;\n\
            Koch;Meier;2026-03-01;https://example.invalid/weitere\n\
            Koch;Meier;2026-03-04;\n"
                .as_bytes(),
        )?;
        let preview = Preview::new(&w, &sheet, &Transfer::default())?;
        assert_eq!(preview.accepted, [3, 4]);
        assert_eq!(preview.issues.len(), 3);
        assert!(
            preview
                .issues
                .iter()
                .all(|(_, problem)| *problem == Problem::Existing)
        );
        Ok(())
    }

    #[test]
    fn csv_preview_skips_extra_values_by_physical_line_before_inferring_status() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let mut app = App::new(Store::open(dir.path())?, false)?;
        app.new_name = "Test".into();
        app.create()?;
        let path = dir.path().join("Liste.csv");
        std::fs::write(
            &path,
            "Titel;Firma;Datum;Status\r\n\
            Koch;\"Meyer\r\nGmbH\";;Merkliste\r\n\
            Maler;Weiss;2026-03-01;;;Nicht beworben\r\n\
            Lackierer;Maier;;Merkliste;;\r\n\
            Bäcker;Schmidt\r\n",
        )?;
        app.read_table(&path)?;
        finish(&mut app)?;
        let table = app.data.table.as_ref().unwrap();
        assert!(table.sheet.entry(&table.sheet.rows[1]).is_none());
        let text = screen(&mut app, &egui::Context::default());
        assert!(
            text.contains("Zeile 4 · ausgelassen · mehr Werte als Spalten"),
            "{text}"
        );
        assert!(
            text.contains("3 Stellen übernommen · 1 Zeile ausgelassen"),
            "{text}"
        );
        app.import_table()?;
        finish(&mut app)?;
        let saved = app.db.load(app.id)?;
        assert_eq!(saved.entries.len(), 3);
        assert!(
            saved
                .entries
                .values()
                .all(|e| e.status == "Merkliste" && e.applied_on.is_empty())
        );
        Ok(())
    }

    #[test]
    fn csv_uses_current_rules_even_when_the_results_list_was_not_reopened() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let mut app = App::new(Store::open(dir.path())?, false)?;
        app.new_name = "Test".into();
        app.create()?;
        app.w.profile.query = "Koch".into();
        for title in ["Koch", "Bäcker"] {
            let key = app
                .w
                .add(
                    Job {
                        id: title.into(),
                        title: title.into(),
                        source: "Manuell".into(),
                        ..Default::default()
                    },
                    None,
                )
                .unwrap();
            app.w.entries.get_mut(&key).unwrap().status = "Merkliste".into();
        }
        app.update_scores()?;
        app.w.profile.query = "Bäcker".into();
        app.w.profile.require_title = true;
        app.persist_profile()?;
        app.open_page(Page::Settings);
        for all in [true, false] {
            let path = dir.path().join(format!("Tabelle-{all}.csv"));
            assert_eq!(app.w.entries["Manuell:Koch"].score, 100);
            app.export_csv(&path, all)?;
            finish(&mut app)?;
            let sheet = Sheet::read(&std::fs::read(path)?)?;
            let column = |label| sheet.header.iter().position(|v| v == label).unwrap();
            let at = column("Passung zum Profil in %");
            assert_eq!(sheet.rows.len(), 2);
            for row in &sheet.rows {
                let title = &row[column("Titel")];
                assert_eq!(
                    row[at],
                    if title == "Bäcker" { "100" } else { "0" },
                    "{title}"
                );
            }
        }
        Ok(())
    }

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
        assert!(app.pending.is_some());
        finish(&mut app)?;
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
        assert!(app.pending.is_some());
        finish(&mut app)?;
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
        assert!(app.pending.is_some());
        finish(&mut app)?;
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
        assert!(app.pending.is_some());
        finish(&mut app)?;
        let ctx = egui::Context::default();
        let first = screen(&mut app, &ctx);
        assert!(first.contains("Seite 1 von 501"));
        assert!(first.contains("Zeile 12 · ausgelassen"));
        assert!(!first.contains("Zeile 13 · ausgelassen"));
        app.data.table.as_mut().unwrap().page = 500;
        assert!(screen(&mut app, &ctx).contains("Zeile 5003 · ausgelassen · doppelt mit Zeile 2"));
        app.data.table.as_mut().unwrap().sheet.map[1].clear();
        screen(&mut app, &ctx);
        assert!(app.pending.is_some());
        finish(&mut app)?;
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
        assert!(app.pending.is_some());
        finish(&mut app)?;
        let ctx = egui::Context::default();
        assert!(screen(&mut app, &ctx).contains("Ungültig: Beworben am „Dez 2026“"));
        app.data.table.as_mut().unwrap().sheet.map[5] = "Korrektur".into();
        screen(&mut app, &ctx);
        assert!(app.pending.is_some());
        finish(&mut app)?;
        let preview = screen(&mut app, &ctx);
        assert!(preview.contains("Koch · Meier · Beworben · 2026-12-07"));
        assert!(!preview.contains("Ungültig"));
        app.import_table()?;
        assert!(app.pending.is_some());
        finish(&mut app)?;
        let w = app.db.load(app.id)?;
        let saved = w.entries.values().next().unwrap();
        assert!(saved.notes.is_empty());
        assert_eq!(saved.applied_on, "2026-12-07");
        assert_eq!(saved.status, "Beworben");

        app.read_table(&path)?;
        assert!(app.pending.is_some());
        finish(&mut app)?;
        assert!(screen(&mut app, &ctx).contains("1 Stelle übernommen"));
        app.w
            .entries
            .values_mut()
            .next()
            .unwrap()
            .applied_on
            .clear();
        app.import_table()?;
        assert!(app.pending.is_some());
        finish(&mut app)?;
        assert!(app.status.contains("erneut prüfen"));
        assert!(screen(&mut app, &ctx).contains("Zeile 2 · ausgelassen · bereits im Profil"));
        assert_eq!(app.db.load(app.id)?.entries.len(), 1);
        Ok(())
    }

    #[test]
    fn cancelled_csv_preview_is_not_applied_or_restarted_by_the_next_frame() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let mut app = App::new(Store::open(dir.path())?, false)?;
        app.new_name = "Test".into();
        app.create()?;
        let path = dir.path().join("Liste.csv");
        std::fs::write(
            &path,
            "Stelle;Firma;Datum;Korrektur\nKoch;Meyer;Dez 2026;07.12.2026\n",
        )?;
        app.read_table(&path)?;
        assert!(app.data.transfer.as_ref().unwrap().cancel());
        finish(&mut app)?;
        assert!(app.data.table.is_none());
        assert!(app.status.contains("abgebrochen"));
        app.read_table(&path)?;
        finish(&mut app)?;
        let ctx = egui::Context::default();
        assert!(screen(&mut app, &ctx).contains("Ungültig"));
        app.data.table.as_mut().unwrap().sheet.map[5] = "Korrektur".into();
        screen(&mut app, &ctx);
        assert!(app.data.transfer.as_ref().unwrap().cancel());
        finish(&mut app)?;
        let frozen = screen(&mut app, &ctx);
        assert!(!frozen.contains("Zeilen übernehmen"));
        assert!(frozen.contains("Vorschau aktualisieren"));
        assert!(app.pending.is_none());
        assert!(app.db.load(app.id)?.entries.is_empty());
        app.refresh_table()?;
        finish(&mut app)?;
        assert!(screen(&mut app, &ctx).contains("2026-12-07"));
        app.import_table()?;
        finish(&mut app)?;
        assert_eq!(app.db.load(app.id)?.entries.len(), 1);
        Ok(())
    }

    #[test]
    fn cancellation_before_csv_publication_preserves_the_existing_file() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let path = dir.path().join("Liste.csv");
        std::fs::write(&path, "Vorher")?;
        let token = Transfer::default();
        let write = documents::write_when(&path, b"Neu", || {
            assert!(token.cancel());
            token.commit()
        });
        assert!(write.is_err());
        assert_eq!(std::fs::read_to_string(&path)?, "Vorher");
        assert_eq!(std::fs::read_dir(dir.path())?.count(), 1);
        assert!(publish_csv(&path, "Neu", &token).is_err());
        assert_eq!(std::fs::read_to_string(&path)?, "Vorher");
        let done = Transfer::default();
        publish_csv(&path, "Neu", &done)?;
        assert!(!done.cancel());
        assert_eq!(std::fs::read_to_string(path)?, "Neu");
        Ok(())
    }
}
