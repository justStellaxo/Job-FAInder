use super::*;

impl App {
    pub(super) fn search_page(&mut self, ui: &mut Ui) -> Result<()> {
        ui.heading("Stellen suchen");
        ui.label("Titel und Region bestimmen die Reihenfolge. Remote und ausgeschlossene Firmen filtern die Liste.");
        let p = &mut self.w.profile;
        let mut changed = false;
        ui.columns(2, |cols| {
            changed |= field(&mut cols[0], "Rolle oder Stichwörter", &mut p.query);
            changed |= field(&mut cols[1], "Ort oder Region", &mut p.region);
        });
        ui.columns(2, |cols| {
            changed |= field(
                &mut cols[0],
                "Gewünschte Kenntnisse, kommagetrennt",
                &mut p.skills,
            );
            changed |= field(
                &mut cols[1],
                "Firmen ausschließen, kommagetrennt",
                &mut p.exclude,
            );
        });
        ui.horizontal_wrapped(|ui| {
            changed |= ui
                .checkbox(&mut p.require_title, "Alle Suchwörter im Titel")
                .changed();
            changed |= ui
                .checkbox(&mut p.require_region, "Zielregion erforderlich")
                .changed();
            changed |= ui
                .checkbox(&mut p.remote, "Nur Remote- und Hybridstellen")
                .changed();
        });
        ui.separator();
        ui.heading("Live-Quellen");
        ui.label("Suchbegriffe und Region können an die gewählten Dienste und über SearXNG an Suchmaschinen gehen. Der Lebenslauf bleibt lokal.");
        ui.horizontal_wrapped(|ui| {
            for &name in ["SearXNG"].iter().chain(sources::FEEDS) {
                let source = Source::new(name, "");
                let mut on = p.sources.contains(&source);
                if ui.checkbox(&mut on, name).changed() {
                    if on {
                        p.sources.push(source);
                    } else {
                        p.sources.retain(|s| s != &source);
                    }
                    changed = true;
                }
            }
        });
        ui.strong("Arbeitgeber hinzufügen");
        ui.horizontal_wrapped(|ui| {
            egui::ComboBox::from_id_salt("platform")
                .selected_text(&self.platform)
                .show_ui(ui, |ui| {
                    for &name in sources::BOARDS {
                        ui.selectable_value(&mut self.platform, name.into(), name);
                    }
                });
            ui.add(
                egui::TextEdit::singleline(&mut self.board).hint_text("Board-ID, z. B. contentful"),
            );
            if ui.button("Hinzufügen").clicked() && !self.board.trim().is_empty() {
                let source = Source::new(&self.platform, &self.board);
                if !p.sources.contains(&source) {
                    p.sources.push(source);
                    changed = true;
                }
                self.board.clear();
            }
        });
        p.sources.retain(|s| {
            if s.board.is_empty() {
                return true;
            }
            let remove = ui
                .horizontal(|ui| {
                    ui.label(s.label());
                    ui.small_button("Entfernen").clicked()
                })
                .inner;
            changed |= remove;
            !remove
        });
        if changed {
            self.db.save_profile(self.id, p)?;
        }
        ui.add_space(8.);
        let mut selected = None;
        ui.horizontal_wrapped(|ui| {
            if primary(ui, &format!("Live suchen  ·  {} Quellen", p.sources.len())) {
                selected = Some(p.sources.clone());
            }
            if ui.button("Offline-Demo starten").clicked() {
                selected = Some(vec![Source::new("Demo", "")]);
            }
        });
        ui.separator();
        ui.collapsing("Weitere Portale im Browser öffnen", |ui| {
            ui.horizontal_wrapped(|ui| {
                for (label, url) in sources::portals(&p.query, &p.region) {
                    if web_url(&url).is_some() {
                        ui.hyperlink_to(label, url);
                    }
                }
            });
        });
        let mut add = false;
        ui.collapsing("Eigene Stelle aus einem Portal erfassen", |ui| {
            field(ui, "Link zur Stelle", &mut self.manual.url);
            ui.columns(2, |cols| {
                field(&mut cols[0], "Stellentitel", &mut self.manual.title);
                field(&mut cols[1], "Arbeitgeber", &mut self.manual.company);
            });
            field(ui, "Ort", &mut self.manual.location);
            ui.checkbox(&mut self.manual.remote, "Remote möglich");
            ui.label("Stellentext");
            ui.add(
                egui::TextEdit::multiline(&mut self.manual.description)
                    .desired_width(f32::INFINITY),
            );
            add = ui.button("Auf die Merkliste setzen").clicked();
        });
        if add {
            ensure!(
                web_url(&self.manual.url).is_some()
                    && !self.manual.title.trim().is_empty()
                    && !self.manual.company.trim().is_empty(),
                "Titel, Arbeitgeber und vollständigen HTTP(S)-Link eintragen."
            );
            self.manual.source = "Manuell".into();
            self.manual.id = self.manual.key();
            let k = self.manual.key();
            if !self.w.entries.contains_key(&k) {
                let job = self.manual.clone();
                let (score, reasons) = self.w.profile.rank(&job).unwrap_or_default();
                let e = Entry {
                    job,
                    status: "Merkliste".into(),
                    score,
                    reasons,
                    ..Default::default()
                };
                self.db.save_entry(self.id, &k, &e)?;
                self.w.entries.insert(k.clone(), e);
            }
            self.manual = Job::default();
            self.page = Page::Results;
            self.filter = Filter::default();
            self.select(Some(k));
            return Ok(());
        }
        if let Some(s) = selected {
            self.search(s)?;
        }
        Ok(())
    }

    pub(super) fn history(&mut self, ui: &mut Ui) -> Result<()> {
        ui.heading("Suchverlauf");
        if self.w.runs.is_empty() {
            ui.label("Noch keine Suche ausgeführt.");
        }
        let mut retry = None;
        for (index, run) in self.w.runs.iter().enumerate() {
            ui.separator();
            ui.strong(format!(
                "{}   ·   {}   ·   {} Treffer",
                run.time,
                run.query,
                run.keys.len()
            ));
            for log in &run.logs {
                ui.label(log);
            }
            ui.horizontal(|ui| {
                if ui.button("Treffer anzeigen").clicked() {
                    self.filter = Filter {
                        run: Some(index),
                        ..Default::default()
                    };
                    self.page = Page::Results;
                }
                if !run.failed.is_empty()
                    && ui
                        .button("Fehlende Quellen mit aktuellem Profil wiederholen")
                        .clicked()
                {
                    retry = Some(run.failed.clone());
                }
            });
        }
        if let Some(s) = retry {
            self.search(s)?;
        }
        Ok(())
    }

    pub(super) fn results(&mut self, ui: &mut Ui) -> Result<()> {
        let applications = self.page == Page::Applications;
        ui.heading(if applications {
            "Bewerbungen"
        } else {
            "Treffer"
        });
        if let Some(n) = self.filter.run {
            ui.horizontal_wrapped(|ui| {
                ui.label(format!("Lauf vom {}", self.w.runs[n].time));
                if ui.button("Alle Läufe").clicked() {
                    self.filter = Filter::default();
                }
            });
            if !self.w.runs[n].failed.is_empty()
                && ui.button("Quellenfehler im Verlauf ansehen").clicked()
            {
                self.page = Page::History;
            }
        }
        let f = &mut self.filter;
        ui.horizontal_wrapped(|ui| {
            if ui
                .add(
                    egui::TextEdit::singleline(&mut f.text)
                        .hint_text("Rolle, Firma, Ort, Kenntnis"),
                )
                .changed()
            {
                f.page = 0;
            }
            if ui.checkbox(&mut f.remote, "Remote").changed() {
                f.page = 0;
            }
            egui::ComboBox::from_id_salt("stage")
                .selected_text(if f.stage.is_empty() {
                    "Alle Status"
                } else {
                    &f.stage
                })
                .show_ui(ui, |ui| {
                    if ui
                        .selectable_value(&mut f.stage, String::new(), "Alle Status")
                        .clicked()
                    {
                        f.page = 0;
                    }
                    for &s in STAGES {
                        if ui.selectable_value(&mut f.stage, s.into(), s).clicked() {
                            f.page = 0;
                        }
                    }
                });
        });
        ui.collapsing("Quelle, Datum, Vertrag und Sprache", |ui| {
            let mut changed = false;
            ui.horizontal_wrapped(|ui| {
                egui::ComboBox::from_id_salt("source_filter")
                    .selected_text(if f.source.is_empty() {
                        "Alle Quellen"
                    } else {
                        &f.source
                    })
                    .show_ui(ui, |ui| {
                        changed |= ui
                            .selectable_value(&mut f.source, String::new(), "Alle Quellen")
                            .changed();
                        for &name in sources::BOARDS
                            .iter()
                            .chain(sources::FEEDS)
                            .chain(["SearXNG", "Demo", "Manuell"].iter())
                        {
                            changed |= ui
                                .selectable_value(&mut f.source, name.into(), name)
                                .changed();
                        }
                    });
                changed |= ui.checkbox(&mut f.newest, "Neueste zuerst").changed();
                changed |= ui
                    .checkbox(&mut f.with_salary, "Nur mit Gehaltsangabe")
                    .changed();
            });
            ui.columns(3, |cols| {
                changed |= field(&mut cols[0], "Seit (JJJJ-MM-TT)", &mut f.since);
                changed |= field(&mut cols[1], "Vertrag laut Quelle", &mut f.contract);
                changed |= field(&mut cols[2], "Sprache laut Quelle", &mut f.language);
            });
            if changed {
                f.page = 0;
            }
        });
        if ui.small_button("Filter zurücksetzen").clicked() {
            *f = Filter {
                run: f.run,
                ..Default::default()
            };
        }
        let mut entries: Vec<_> = self
            .w
            .entries
            .iter()
            .filter(|(k, e)| {
                (!applications || !matches!(e.status.as_str(), "Neu" | "Ignoriert"))
                    && (f.stage.is_empty() || e.status == f.stage)
                    && f.includes(&e.job)
                    && f.run
                        .is_none_or(|n| self.w.runs[n].keys.binary_search(k).is_ok())
            })
            .collect();
        entries.sort_by_key(|(_, e)| {
            (
                if applications && !e.follow_up.is_empty() {
                    e.follow_up.as_str()
                } else {
                    "~"
                },
                std::cmp::Reverse(if f.newest {
                    e.job.details.published.as_str()
                } else {
                    ""
                }),
                std::cmp::Reverse(e.score),
            )
        });
        let count = entries.len();
        f.page = f.page.min(count.saturating_sub(1) / 20);
        ui.horizontal(|ui| {
            ui.label(format!("{count} Stellen"));
            if f.page > 0 && ui.button("Vorherige").clicked() {
                f.page -= 1;
            }
            if count > 20 * (f.page + 1) && ui.button("Weitere").clicked() {
                f.page += 1;
            }
        });
        if count == 0 {
            ui.label("Keine passenden Stellen. Filter oder Suchquellen prüfen.");
        }
        let mut select = None;
        for (key, e) in entries.into_iter().skip(f.page * 20).take(20) {
            egui::Frame::group(ui.style())
                .fill(Color32::WHITE)
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.horizontal_wrapped(|ui| {
                        ui.colored_label(
                            ACCENT,
                            RichText::new(format!("{} Pkt.", e.score)).strong(),
                        );
                        if ui
                            .link(RichText::new(&e.job.title).size(18.).strong())
                            .clicked()
                        {
                            select = Some(key.clone());
                        }
                        ui.label(&e.status);
                    });
                    ui.label(format!(
                        "{}  ·  {}  ·  {}  ·  {}",
                        e.job.company,
                        e.job.location,
                        e.job.source,
                        e.job.mode().label()
                    ));
                    if !e.follow_up.is_empty() {
                        ui.strong(format!("Wiedervorlage: {}", e.follow_up));
                    }
                    let summary = e.job.details.summary();
                    if !summary.is_empty() {
                        ui.small(summary);
                    }
                    if !e.reasons.is_empty() {
                        ui.small(e.reasons.join("   /   "));
                    }
                });
        }
        if select.is_some() {
            self.select(select);
        }
        Ok(())
    }

    pub(super) fn resume(&mut self, ui: &mut Ui) -> Result<()> {
        ui.heading("Lebenslauf");
        ui.label("Gespeichert wird der ausgelesene Text. Bestätigte Kenntnisse zählen ab der nächsten Suche.");
        if self.w.profile.cv.is_empty() {
            if primary(ui, "TXT, Markdown, DOCX oder PDF wählen")
                && let Some(path) = rfd::FileDialog::new()
                    .add_filter("Lebenslauf", &["txt", "md", "docx", "pdf"])
                    .pick_file()
            {
                self.launch("Lese Dokument …", move || Event::Resume(cv::read(&path)));
            }
            return Ok(());
        }
        let p = &mut self.w.profile;
        let mut changed = false;
        ui.strong("Kenntnisse bestätigen");
        ui.horizontal_wrapped(|ui| {
            for skill in self
                .cv_skills
                .get_or_insert_with(|| cv::skills(&p.cv))
                .iter()
                .cloned()
            {
                let mut active = p.confirmed.contains(&skill);
                if ui.checkbox(&mut active, &skill).changed() {
                    if active {
                        p.confirmed.push(skill);
                    } else {
                        p.confirmed.retain(|s| s != &skill);
                    }
                    changed = true;
                }
            }
        });
        if changed {
            self.db.save_profile(self.id, p)?;
        }
        egui::Frame::group(ui.style()).show(ui, |ui| {
            ui.label(&p.cv);
        });
        ui.checkbox(
            &mut self.confirm_delete,
            "Lebenslauf, Bestätigungen und alle zugehörigen Entwürfe entfernen",
        );
        if self.confirm_delete && ui.button("Endgültig löschen").clicked() {
            self.db.clear_cv(self.id, &mut self.w)?;
            self.cv_skills = None;
            self.confirm_delete = false;
            self.select(None);
        }
        Ok(())
    }

    pub(super) fn settings(&mut self, ui: &mut Ui) -> Result<()> {
        ui.heading("Profile und Daten");
        if ui.button("Sicherung aller Profile erstellen").clicked()
            && let Some(path) = rfd::FileDialog::new()
                .set_file_name("JobFINDER-Backup.sqlite3")
                .save_file()
        {
            self.db.backup(&path)?;
            self.status = "SQLite-Sicherung erstellt · enthält persönliche Daten".into();
        }
        field(ui, "Neuer Profilname", &mut self.new_name);
        if ui.button("Profil anlegen").clicked() {
            self.create()?;
            return Ok(());
        }
        ui.label("Import aus einer geschlossenen SQLite-Kopie (Version 0008): Profile, aktiver CV-Text, Stellen, Notizen, Status und Versandsperren.");
        if ui.button("Alte Datenbank importieren").clicked()
            && let Some(path) = rfd::FileDialog::new().pick_file()
        {
            let n = self.db.import(&path)?;
            let profiles = self.db.profiles()?;
            self.switch(profiles.last().map_or(0, |p| p.0))?;
            self.status = format!("{n} Profile importiert");
            return Ok(());
        }
        if self.id != 0 {
            ui.checkbox(
                &mut self.confirm_delete,
                format!(
                    "Profil „{}“ samt Stellen und Lebenslauf löschen",
                    self.w.profile.name
                ),
            );
            if self.confirm_delete && ui.button("Endgültig löschen").clicked() {
                self.db.delete(self.id)?;
                self.switch(self.db.profiles()?.first().map_or(0, |p| p.0))?;
                return Ok(());
            }
        }
        ui.separator();
        ui.heading("SearXNG");
        field(
            ui,
            "Lokale Basis-URL für diese Sitzung · leer = mitgelieferte Suche",
            &mut self.local_url,
        );
        if ui
            .button("SearXNG mit dem Suchwort „jobs“ testen")
            .clicked()
        {
            let local_url = self.local_url.clone();
            self.launch("Teste Websuche …", move || {
                Event::Message(crate::search::probe(&local_url))
            });
        }
        ui.separator();
        ui.heading("OpenAI · optional");
        ui.label("Nur für diese Sitzung. Test und Einzelanalysen senden Daten an api.openai.com und können Kosten verursachen.");
        field(ui, "Modell", &mut self.model);
        ui.add(
            egui::TextEdit::singleline(&mut self.token)
                .password(true)
                .hint_text("API-Schlüssel")
                .desired_width(f32::INFINITY),
        );
        ui.horizontal(|ui| {
            if ui.button("Verbindung testen").clicked() {
                let (key, model) = (self.token.clone(), self.model.clone());
                self.launch("Teste OpenAI …", move || {
                    Event::Message(ai::probe(&key, &model))
                });
            }
            if ui.button("Schlüssel entfernen").clicked() {
                self.token.clear();
                self.answer.clear();
            }
        });
        if !self.answer.is_empty() {
            ui.label(&self.answer);
        }
        Ok(())
    }
}
