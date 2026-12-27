//! People and appointments of one application.

use super::*;
use chrono::NaiveDateTime;
use std::hash::{BuildHasher, RandomState};

fn moment(text: &str) -> Option<NaiveDateTime> {
    NaiveDateTime::parse_from_str(text.trim(), "%Y-%m-%d %H:%M").ok()
}

impl App {
    pub(in crate::ui) fn follow_up_calendar(
        &mut self,
        key: &str,
        day: NaiveDate,
    ) -> Result<String> {
        let tracker = self.w.tracker(key);
        // A posting key can occur in multiple profiles, and a deleted profile's
        // number can be reused. Save the ID before handing the event to a calendar.
        let entry = self.w.entries.get_mut(&tracker).unwrap();
        let new_id = entry.follow_up_uid.is_none();
        let id = *entry.follow_up_uid.get_or_insert_with(|| {
            RandomState::new().hash_one((self.id, &tracker, Utc::now().timestamp_nanos_opt()))
        });
        if new_id || self.unsaved.contains(&tracker) {
            self.save(&tracker)?;
        }
        let entry = &self.w.entries[&tracker];
        let status = self.w.task_status(key);
        let (job, board) = self.w.task_posting(&tracker);
        let task = match entry.next_task.trim() {
            "" => "Wiedervorlage",
            text => text,
        };
        Ok(ics(&Meeting {
            id,
            when: When::Day(day),
            title: format!("{task}: {} · {}", job.title, job.reminder_employer(board)),
            place: "",
            text: format!("Status: {status}\n{}", job.url),
        }))
    }
}

impl Appointment {
    /// Older calendars used the original appointment number instead of a stored ID.
    pub(in crate::ui) fn calendar_id(&self, key: &str, index: usize) -> u64 {
        self.uid
            .unwrap_or_else(|| calendar::legacy_id(&format!("{key} {}", index + 1)))
    }

    pub(in crate::ui) fn starts_at(&self) -> Option<NaiveDateTime> {
        moment(&self.time)
    }

    pub(in crate::ui) fn calendar(&self, job: &Job, people: &[Person]) -> Option<String> {
        let what = match self.title.trim() {
            "" => "Termin",
            text => text,
        };
        let mut text = job.url.clone();
        for p in people {
            let contact = [&p.name, &p.role, &p.phone, &p.email]
                .into_iter()
                .map(|s| s.trim())
                .filter(|s| !s.is_empty())
                .collect::<Vec<_>>()
                .join(", ");
            text.push('\n');
            text.push_str(&contact);
        }
        Some(ics(&Meeting {
            id: self.uid?,
            when: When::Hour(self.starts_at()?),
            title: format!("{what}: {} · {}", job.title, job.reminder_employer(None)),
            place: &self.place,
            text: text.trim().into(),
        }))
    }
}

impl App {
    /// Return edits and any calendar export. Save edits before opening the file dialog.
    pub(super) fn contacts(
        &mut self,
        ui: &mut Ui,
        key: &str,
        request: Option<Section>,
    ) -> (bool, Option<String>) {
        let e = self.w.entries.get_mut(key).unwrap();
        let columns = if ui.available_width() < 420. { 1 } else { 2 };
        let count = e.people.len() + e.appointments.len();
        let mut changed = false;
        let mut save = None;
        let jump = matches!(request, Some(Section::Appointment(_)));
        let panel = egui::CollapsingHeader::new(format!("Kontakte und Termine · {count}"))
            .id_salt("contacts")
            .open(jump.then_some(true))
            .show(ui, |ui| {
                let mut index = 0;
                e.people.retain_mut(|p| {
                    index += 1;
                    ui.push_id(("person", index), |ui| {
                        ui.columns(columns, |cols| {
                            let last = columns - 1;
                            changed |= field(&mut cols[0], "Name", &mut p.name);
                            changed |= field(&mut cols[last], "Funktion", &mut p.role);
                            changed |= field(&mut cols[0], "E-Mail", &mut p.email);
                            changed |= field(&mut cols[last], "Telefon", &mut p.phone);
                        });
                        let remove = ui.button("Kontakt entfernen").clicked();
                        self.forget_editors |= remove;
                        changed |= remove;
                        ui.separator();
                        !remove
                    })
                    .inner
                });
                if ui.button("Kontakt hinzufügen").clicked() {
                    e.people.push(Person::default());
                    changed = true;
                }
                ui.separator();
                // Freeze every legacy ID before deleting anything. The next edit saves the
                // IDs and the changed list together, even if the first edit is a removal.
                for (index, a) in e.appointments.iter_mut().enumerate() {
                    a.uid = Some(a.calendar_id(key, index));
                }
                if !e.appointments.is_empty() {
                    ui.small("Die Kalenderdatei enthält Anlass, Zeit, Ort, Stelle, Arbeitgeber, vollständigen Stellenlink und alle hier eingetragenen Kontakte einschließlich Telefon und E-Mail.");
                }
                e.appointments.retain_mut(|a| {
                    ui.push_id(("appointment", a.uid), |ui| {
                        ui.columns(columns, |cols| {
                            let target = Section::Appointment(a.uid.unwrap());
                            changed |= target.show(&mut cols[0], request, |ui| {
                                field(ui, "Termin (JJJJ-MM-TT HH:MM)", &mut a.time)
                            });
                            changed |=
                                field(&mut cols[columns - 1], "Anlass", &mut a.title);
                        });
                        changed |= field(ui, "Ort, Telefon oder Link", &mut a.place);
                        let time = a.starts_at();
                        if time.is_none() && !a.time.trim().is_empty() {
                            ui.colored_label(
                                Color32::DARK_RED,
                                "Termin: Datum und Uhrzeit prüfen, z. B. 2027-01-15 10:30.",
                            );
                        }
                        ui.horizontal_wrapped(|ui| {
                            if time.is_some()
                                && ui.button("Termin als Kalenderdatei (ICS)").clicked()
                            {
                                save = Some(a.clone());
                            }
                            let remove = ui.button("Termin entfernen").clicked();
                            self.forget_editors |= remove;
                            changed |= remove;
                            !remove
                        })
                        .inner
                    })
                    .inner
                });
                if ui.button("Termin hinzufügen").clicked() {
                    // Even removing the last appointment and adding another must not reuse its ID.
                    let uid = RandomState::new().hash_one((key, Utc::now().timestamp_nanos_opt()));
                    e.appointments.push(Appointment { uid: Some(uid), ..Default::default() });
                    changed = true;
                }
                if !e.appointments.is_empty() {
                    ui.small("Zeiten gelten für Deutschland, Österreich und die Schweiz. Der Kalendereintrag dauert eine Stunde.");
                }
            });
        // The first animation frame clips the expanded fields. Repeat the
        // jump once they are reachable at their final position.
        if jump && panel.openness < 1. {
            self.detail.request = request;
            ui.ctx().request_repaint();
        }
        let export = save.and_then(|appointment| {
            let (job, board) = self.w.task_posting(key);
            appointment.calendar(&job.with_employer(board), &self.w.entries[key].people)
        });
        (changed, export)
    }

    pub(super) fn save_calendar(&mut self, name: &str, text: &str) -> Result<()> {
        if let Some(path) = self
            .dialog
            .clone()
            .add_filter("Kalenderdatei", &["ics"])
            .set_file_name(name)
            .save_file()
        {
            Self::write_calendar(&path, text)?;
            self.saved("Kalenderdatei gespeichert");
        }
        Ok(())
    }

    pub(in crate::ui) fn write_calendar(path: &std::path::Path, text: &str) -> Result<()> {
        let output = documents::Output::for_format(path, "ics")?;
        output.write(text.as_bytes()).context(
            "Die Kalenderdatei konnte nicht geschrieben werden. Schließe eine geöffnete Datei oder wähle einen anderen Ordner mit Schreibzugriff.",
        )
    }
}

#[test]
fn appointment_needs_day_and_time() {
    assert!(moment("2027-01-15 10:30").is_some());
    for bad in ["2027-01-15", "2027-02-30 10:30", "2027-01-15 25:00", ""] {
        assert!(moment(bad).is_none(), "{bad}");
    }
}
