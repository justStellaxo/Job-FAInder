//! Modal data operations: the worker owns the live workspace until it returns
//! the result. No edits or scheduled searches may race a replacement.
use super::*;
use crate::search::Apply;

struct Replacement {
    profiles: Vec<(i64, String)>,
    id: i64,
    workspace: Workspace,
    reminders: reminders::State,
}

impl Replacement {
    fn load(db: &Store, select: Option<i64>) -> Result<Self> {
        let profiles = db.profiles()?;
        let id = select
            .filter(|id| *id == 0 || profiles.iter().any(|(i, _)| i == id))
            .or_else(|| profiles.first().map(|(i, _)| *i))
            .unwrap_or_default();
        let workspace = if id == 0 {
            Workspace::default()
        } else {
            db.load(id)?
        };
        let reminders = reminders::State::load(db, id, profiles.len());
        Ok(Self {
            profiles,
            id,
            workspace,
            reminders,
        })
    }

    fn install(self, app: &mut App) {
        app.profiles = self.profiles;
        // switch_inputs parks the previous profile's CSV before clearing Data.
        app.install(self.id, self.workspace, self.reminders);
        app.page = Page::Settings;
        app.return_to_data(if app.choosing_profile() {
            Anchor::Paused
        } else {
            Anchor::Backup
        });
    }
}

impl App {
    /// Called only on an unexpected disconnect. Never write the temporary empty
    /// workspace back over a completed restore, even if reopening also fails.
    pub(in crate::ui) fn recover_transfer(&mut self) {
        self.closing = false;
        // An interrupted replacement may have reused numeric profile IDs.
        self.discard_inputs();
        // A restore may already have committed and paused profile selection.
        let id = if self.db.last_profile(&self.profiles) == 0 {
            0
        } else {
            self.id
        };
        match Replacement::load(&self.db, Some(id)) {
            Ok(restored) => restored.install(self),
            Err(_) => {
                self.id = 0;
                self.profiles.clear();
                self.unsaved.clear();
                self.typed = Typed::default();
                self.unsaved_reports.clear();
                self.profile_unsaved = false;
                // Both hold text of a CV that may have been deleted.
                self.apply = Default::default();
                self.cv_skills = None;
                self.undo = None;
                self.select(None);
                self.page = Page::Settings;
            }
        }
    }

    /// The callback is applied on the UI thread after the worker connection
    /// has closed. Losing a cancellation race can never hide a successful write.
    pub(in crate::ui) fn run_transfer(
        &mut self,
        label: &str,
        target: Anchor,
        work: impl FnOnce(&mut Store, &Transfer, &mut Workspace, &mut Data) -> Result<Apply>
        + Send
        + 'static,
    ) -> Result<()> {
        self.settled()?;
        // The worker takes the workspace along.
        self.finish_typing();
        let transfer = Transfer::default();
        let mut db = self.db.worker(transfer.clone())?;
        let mut workspace = std::mem::take(&mut self.w);
        let mut data = std::mem::take(&mut self.data);
        self.data.transfer = Some(transfer.clone());
        let error = (self.profile_unsaved || !self.unsaved.is_empty()).then(|| self.error.clone());
        self.launch_firm(label, move || {
            let result = work(&mut db, &transfer, &mut workspace, &mut data);
            drop(db);
            Event::Done(Box::new(move |app| {
                app.data = data;
                app.w = workspace;
                app.closing = false;
                // Restore focus on cancellation and error too. A successful
                // comparison or replacement can supply a more specific target.
                app.return_to_data(target);
                if let Some(error) = error {
                    app.error = error;
                }
                if transfer.cancelled() {
                    app.status = tr!(
                        "Canceled · Existing data unchanged",
                        "Vorgang abgebrochen · bestehende Daten unverändert"
                    )
                    .into();
                    return Ok(());
                }
                result?(app)
            }))
        });
        Ok(())
    }

    pub(in crate::ui) fn transfer_panel(&self, ctx: &egui::Context) -> bool {
        let Some(transfer) = &self.data.transfer else {
            return false;
        };
        ctx.request_repaint_after(Duration::from_millis(80));
        egui::CentralPanel::default().show(ctx, |ui| {
            ui.heading("JobFINDER");
            ui.spinner();
            announce(&ui.label(&self.task.label), accesskit::Live::Polite);
            if transfer.can_cancel() {
                let cancel = ui.button(tr!("Cancel operation", "Vorgang abbrechen"));
                if ui.memory(|m| m.focused()) != Some(cancel.id) {
                    cancel.request_focus();
                }
                if cancel.clicked() || ui.input(|i| i.key_pressed(egui::Key::Escape)) {
                    transfer.cancel();
                }
            } else if transfer.cancelled() {
                announce(
                    &ui.label(tr!("Canceling…", "Abbruch läuft …")),
                    accesskit::Live::Polite,
                );
            } else {
                ui.label(tr!(
                    "Saving and opening your data. Please wait.",
                    "Die Daten werden abschließend gespeichert und geöffnet. Bitte warten."
                ));
            }
            if self.closing {
                ui.label(tr!(
                    "The window stays open until the task ends or you cancel.",
                    "Das Fenster bleibt bis zum Abschluss oder Abbruch geöffnet."
                ));
            }
        });
        focus_ring(ctx);
        true
    }

    pub(in crate::ui) fn create_backup(&mut self, path: &Path) -> Result<()> {
        let output = documents::Output::for_format(path, "sqlite3")?;
        self.settled()?;
        self.save_all()?;
        self.run_transfer(
            tr!(
                "Creating and verifying backup…",
                "Sicherung wird erstellt und geprüft …"
            ),
            Anchor::Backup,
            move |db, _, _, _| {
                db.backup(output.path())?;
                Ok(Box::new(|app| {
                    app.saved(tr!(
                        "SQLite backup created · Contains personal data",
                        "SQLite-Sicherung erstellt · enthält persönliche Daten"
                    ));
                    Ok(())
                }))
            },
        )
    }

    fn restore_revision(&self) -> ((u64, Option<i64>), bool) {
        (
            self.db.workspace_revision(),
            self.profile_unsaved || !self.unsaved.is_empty(),
        )
    }

    pub(in crate::ui) fn check_backup(&mut self, path: &Path) -> Result<()> {
        self.settled()?;
        self.data.backup = None;
        self.data.confirmed = false;
        let recovery = self.choosing_profile();
        let path = path.to_owned();
        self.run_transfer(tr!("Checking backup…", "Sicherung wird geprüft …"), Anchor::Restore, move |db, transfer, _, _| {
            let checked = Candidate::open_with(&path, transfer);
            let mut backup = if recovery {
                checked.context(tr!("Cannot verify backup. Choose another JobFINDER backup.", "Die Sicherung konnte nicht geprüft werden. Bitte eine andere JobFINDER-Sicherung auswählen."))?
            } else {
                checked?
            };
            backup.refresh_current(db);
            transfer.check()?;
            Ok(Box::new(move |app| {
                app.data.revision = app.restore_revision();
                app.data.backup = Some(backup);
                app.return_to_data(Anchor::Comparison);
                app.saved(tr!("Backup verified · Review the profiles shown", "Sicherung geprüft · bitte die angezeigten Profile kontrollieren"));
                Ok(())
            }))
        })
    }

    pub(in crate::ui) fn restore_backup(&mut self) -> Result<()> {
        self.settled()?;
        if self.data.backup.is_none() {
            return Ok(());
        }
        self.finish_typing();
        // The inventory cannot reveal a changed note or a replaced attachment.
        // Compare before save_all, which itself writes the current profile.
        let edited = self.data.revision != self.restore_revision();
        self.data.confirmed = false;
        self.save_all()?;
        self.revoke(None)?;
        let recovery = self.choosing_profile();
        self.run_transfer(
            tr!("Back up current data and restore…", "Vorherigen Stand sichern und Sicherung wiederherstellen …"), Anchor::Comparison,
            move |db, transfer, old, data| {
                let backup = data.backup.as_mut().context(tr!("Select a backup.", "Bitte Sicherung auswählen."))?;
                let changed = backup.refresh_current(db);
                transfer.check()?;
                if changed || edited {
                    return Ok(Box::new(|app| {
                        app.data.revision = app.restore_revision();
                        app.status = tr!("Local data changed. Review the comparison again.", "Lokale Daten geändert. Bitte den Vergleich erneut prüfen.").into();
                        Ok(())
                    }));
                }
                let pause = recovery || backup.has_schedule();
                let saved = if recovery {
                    db.restore_with_choice(backup, true).context(tr!("Restore failed. Check write permissions and free space, then restart JobFINDER.", "Wiederherstellung fehlgeschlagen. Bitte Schreibrechte und freien Speicher prüfen und JobFINDER neu starten."))?
                } else {
                    db.restore(backup)?
                };
                *old = Workspace::default();
                let state = Replacement::load(db, pause.then_some(0));
                Ok(Box::new(move |app| {
                    app.discard_inputs();
                    app.install_replacement(state)?;
                    app.status = tr_format!("Backup restored · Previous version: {}", "Sicherung wiederhergestellt · Vorheriger Stand: {}",
                        saved.display()
                    );
                    Ok(())
                }))
            },
        )
    }

    pub(in crate::ui) fn import_file(&mut self, path: &Path) -> Result<()> {
        self.settled()?;
        self.save_all()?;
        let current = (self.id != 0).then_some(self.id);
        let path = path.to_owned();
        self.run_transfer(
            tr!(
                "Import data from a previous version…",
                "Daten aus der früheren Version übernehmen …"
            ),
            Anchor::Legacy,
            move |db, _, old, _| {
                let (id, report) = db.import(&path, current)?;
                *old = Workspace::default();
                let state = Replacement::load(db, Some(id));
                Ok(Box::new(move |app| {
                    app.install_replacement(state)?;
                    app.status = tr!(
                        "Import complete · Review report",
                        "Import abgeschlossen · Bericht prüfen"
                    )
                    .into();
                    app.data.report = report;
                    app.return_to_data(Anchor::Report);
                    Ok(())
                }))
            },
        )
    }

    pub(in crate::ui) fn delete_profile(&mut self) -> Result<()> {
        self.settled()?;
        self.save_all()?;
        let id = self.id;
        self.confirm_delete = false;
        self.revoke(Some(id))?;
        self.run_transfer(
            tr!(
                "Back up and delete profile…",
                "Sicherung erstellen und Profil löschen …"
            ),
            Anchor::Backup,
            move |db, _, old, _| {
                let pause = db.remaining_schedule(id)?;
                let saved = db.delete(id)?;
                *old = Workspace::default();
                let state = Replacement::load(db, pause.then_some(0));
                Ok(Box::new(move |app| {
                    app.install_replacement(state)?;
                    app.status = tr_format!(
                        "Profile deleted · The previous backup still contains it: {}",
                        "Profil gelöscht · Die Sicherung davor enthält es noch: {}",
                        saved.display()
                    );
                    Ok(())
                }))
            },
        )
    }

    fn install_replacement(&mut self, state: Result<Replacement>) -> Result<()> {
        match state {
            Ok(state) => state.install(self),
            Err(error) => {
                self.recover_transfer();
                return Err(error.context(tr!("Change saved. Could not load the listing. Restart JobFINDER.", "Die Änderung ist gespeichert, aber die Anzeige konnte nicht geladen werden. Bitte JobFINDER neu starten.")));
            }
        }
        Ok(())
    }
}
