use super::*;

impl App {
    pub(super) fn search_page(&mut self, ui: &mut Ui) -> Result<()> {
        ui.heading("Stellen suchen");
        ui.label("Titel und Region bestimmen die Reihenfolge. Präsenzstellen lassen sich ausblenden, ausgeschlossene Firmen erscheinen nicht.");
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
                .checkbox(&mut p.remote, "Reine Präsenzstellen ausblenden")
                .changed();
        });
        ui.separator();
        ui.heading("Live-Quellen");
        ui.label("Nur SearXNG gibt Suchbegriffe und Region an Suchmaschinen weiter. Feeds und Arbeitgeberboards werden ohne Suchbegriffe geladen und lokal gefiltert. Der Lebenslauf bleibt lokal.");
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
            let combo = egui::ComboBox::from_id_salt("platform")
                .selected_text(&self.platform)
                .show_ui(ui, |ui| {
                    for &name in sources::BOARDS {
                        ui.selectable_value(&mut self.platform, name.into(), name);
                    }
                    reveal_focus(ui);
                });
            describe_combo(&combo.response, "Plattform", &self.platform);
            let label = ui.label("Board-ID").id;
            ui.add(egui::TextEdit::singleline(&mut self.board).hint_text("z. B. contentful"))
                .labelled_by(label);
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
        ui.collapsing("Regeln und Obergrenzen der Quellen", |ui| {
            for policy in sources::POLICIES {
                ui.horizontal_wrapped(|ui| {
                    ui.strong(policy.name);
                    ui.label(format!("{} · {}", policy.access.label(), policy.limit));
                    if !policy.rule.is_empty() {
                        ui.hyperlink_to(format!("Regel, geprüft {}", policy.checked), policy.rule);
                    }
                    if policy.access != sources::Access::External {
                        let last = self
                            .w
                            .runs
                            .iter()
                            .find(|run| run.ok.iter().any(|s| s.name == policy.name));
                        ui.label(last.map_or("noch kein erfolgreicher Abruf".into(), |run| {
                            format!("zuletzt erfolgreich {}", run.time)
                        }));
                    }
                });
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
            text_area(ui, "Stellentext", &mut self.manual.description, 4);
            add = ui.button("Auf die Merkliste setzen").clicked();
        });
        if add {
            ensure!(
                web_url(&self.manual.url).is_some()
                    && !self.manual.title.trim().is_empty()
                    && !self.manual.company.trim().is_empty(),
                "Titel, Arbeitgeber und vollständigen HTTP(S)-Link eintragen."
            );
            let k = self.manual.key();
            ensure!(
                !self.w.entries.contains_key(&k),
                "Diese Stelle ist bereits unter „Treffer“ gespeichert. Die Eingaben bleiben hier stehen."
            );
            let mut job = self.manual.clone();
            job.source = "Manuell".into();
            job.id = k.clone();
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
            "Lebenslauf, Bestätigungen, alle Entwürfe und exportierte oder übergebene Fassungen entfernen",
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
        if self.data(ui)? {
            return Ok(());
        }
        ui.separator();
        field(ui, "Neuer Profilname", &mut self.new_name);
        if ui.button("Profil anlegen").clicked() {
            self.create()?;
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
        let label = ui.label("API-Schlüssel").id;
        ui.add(
            egui::TextEdit::singleline(&mut self.token)
                .password(true)
                .desired_width(f32::INFINITY),
        )
        .labelled_by(label);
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
