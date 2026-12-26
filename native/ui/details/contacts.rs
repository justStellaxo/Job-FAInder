//! People and appointments of one application.

use super::*;
use chrono::NaiveDateTime;

fn moment(text: &str) -> Option<NaiveDateTime> {
    NaiveDateTime::parse_from_str(text.trim(), "%Y-%m-%d %H:%M").ok()
}

impl App {
    /// True if something changed. The caller saves.
    pub(super) fn contacts(&mut self, ui: &mut Ui, key: &str) -> Result<bool> {
        let e = self.w.entries.get_mut(key).unwrap();
        let columns = if ui.available_width() < 420. { 1 } else { 2 };
        let count = e.people.len() + e.appointments.len();
        let mut changed = false;
        let mut save = None;
        egui::CollapsingHeader::new(format!("Kontakte und Termine · {count}"))
            .id_salt("contacts")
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
                let mut index = 0;
                e.appointments.retain_mut(|a| {
                    index += 1;
                    ui.push_id(("appointment", index), |ui| {
                        ui.columns(columns, |cols| {
                            changed |= field(
                                &mut cols[0],
                                "Termin (JJJJ-MM-TT HH:MM)",
                                &mut a.time,
                            );
                            changed |=
                                field(&mut cols[columns - 1], "Anlass", &mut a.title);
                        });
                        changed |= field(ui, "Ort, Telefon oder Link", &mut a.place);
                        let time = moment(&a.time);
                        if time.is_none() && !a.time.trim().is_empty() {
                            ui.colored_label(
                                Color32::DARK_RED,
                                "Termin: Datum und Uhrzeit prüfen, z. B. 2027-01-15 10:30.",
                            );
                        }
                        ui.horizontal_wrapped(|ui| {
                            if let Some(time) = time
                                && ui.button("Termin als Kalenderdatei (ICS)").clicked()
                            {
                                let what = if a.title.trim().is_empty() {
                                    "Termin"
                                } else {
                                    a.title.trim()
                                };
                                let mut text = e.job.url.clone();
                                for p in &e.people {
                                    text.push_str(&format!(
                                        "\n{}",
                                        [&p.name, &p.role, &p.phone, &p.email]
                                            .into_iter()
                                            .filter(|s| !s.trim().is_empty())
                                            .map(|s| s.trim())
                                            .collect::<Vec<_>>()
                                            .join(", ")
                                    ));
                                }
                                save = Some(ics(&Meeting {
                                    id: &format!("{key} {index}"),
                                    when: When::Hour(time),
                                    title: format!("{what}: {} · {}", e.job.title, e.job.company),
                                    place: &a.place,
                                    text: text.trim().into(),
                                }));
                            }
                            let remove = ui.button("Termin entfernen").clicked();
                            changed |= remove;
                            !remove
                        })
                        .inner
                    })
                    .inner
                });
                if ui.button("Termin hinzufügen").clicked() {
                    e.appointments.push(Appointment::default());
                    changed = true;
                }
                if !e.appointments.is_empty() {
                    ui.small("Zeiten gelten für Deutschland, Österreich und die Schweiz. Der Kalendereintrag dauert eine Stunde.");
                }
            });
        if let Some(text) = save {
            self.save_calendar("Termin.ics", &text)?;
        }
        Ok(changed)
    }

    pub(super) fn save_calendar(&mut self, name: &str, text: &str) -> Result<()> {
        if let Some(path) = rfd::FileDialog::new().set_file_name(name).save_file() {
            std::fs::write(path, text)?;
            self.status = "Kalenderdatei gespeichert".into();
        }
        Ok(())
    }
}

#[test]
fn appointment_needs_day_and_time() {
    assert!(moment("2027-01-15 10:30").is_some());
    for bad in ["2027-01-15", "2027-02-30 10:30", "2027-01-15 25:00", ""] {
        assert!(moment(bad).is_none(), "{bad}");
    }
}
