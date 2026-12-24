use super::*;

fn verified(e: &Entry) -> bool {
    let Some(source) = &e.board else { return false };
    let Some(url) = web_url(&e.job.url) else {
        return false;
    };
    let Some(tenant) = url.path_segments().and_then(|mut it| it.next()) else {
        return false;
    };
    let provider = match url.host_str().unwrap_or_default() {
        "boards.greenhouse.io" | "job-boards.greenhouse.io" | "job-boards.eu.greenhouse.io" => {
            "greenhouse"
        }
        "jobs.lever.co" | "jobs.eu.lever.co" => "lever",
        "jobs.ashbyhq.com" => "ashby",
        _ => return false,
    };
    let Some(posting) = url
        .path_segments()
        .and_then(|mut segments| segments.nth(if provider == "greenhouse" { 2 } else { 1 }))
    else {
        return false;
    };
    let expected = format!("{}:{}:{}", source.name, source.board, posting);
    browser::supported(&e.job.url)
        && e.job.id.eq_ignore_ascii_case(&expected)
        && source.name.eq_ignore_ascii_case(provider)
        && !tenant.is_empty()
        && tenant.eq_ignore_ascii_case(&source.board)
}

#[test]
fn form_must_match_the_board_and_its_posting() {
    let mut e = Entry {
        board: Some(Source::new("Greenhouse", "example")),
        ..Default::default()
    };
    e.job.url = "https://job-boards.greenhouse.io/example/jobs/123".into();
    e.job.id = "Greenhouse:example:123".into();
    assert!(verified(&e));
    e.job.id = "Greenhouse:example:124".into();
    assert!(!verified(&e));
    e.job.id = "Greenhouse:other:123".into();
    assert!(!verified(&e));
}

impl App {
    pub(super) fn details(&mut self, ui: &mut Ui, key: &str) -> Result<()> {
        if ui.button("← Zur Liste").clicked() {
            self.select(None);
            return Ok(());
        }
        let e = self.w.entries.get_mut(key).unwrap();
        ui.heading(&e.job.title);
        ui.strong(format!(
            "{}   /   {}   /   {}",
            e.job.company, e.job.location, e.job.source
        ));
        ui.colored_label(
            ACCENT,
            format!("{} Punkte   ·   {}", e.score, e.reasons.join("   ·   ")),
        );
        let summary = e.job.details.summary();
        if !summary.is_empty() {
            ui.label(summary);
        }
        if !e.first_seen.is_empty() {
            ui.small(format!(
                "Hier erfasst: {}  ·  Zuletzt geladen: {}",
                e.first_seen, e.last_seen
            ));
        }
        if web_url(&e.job.url).is_some() {
            ui.hyperlink_to("Originalanzeige öffnen", &e.job.url);
        }
        if e.board.as_ref().is_some_and(|s| s.name == "SearXNG") {
            ui.label("Webtreffer · Ausschreibung und Arbeitgeber direkt auf der Zielseite prüfen.");
        }
        let mut changed = false;
        let mut advance = false;
        ui.horizontal_wrapped(|ui| {
            egui::ComboBox::from_id_salt("review")
                .selected_text(&e.status)
                .show_ui(ui, |ui| {
                    for &stage in STAGES {
                        changed |= ui
                            .selectable_value(&mut e.status, stage.into(), stage)
                            .changed();
                    }
                });
            if e.status == "Neu" {
                let zone = ui.add_sized(
                    [180., 32.],
                    egui::Label::new("← Hier wischen →").sense(egui::Sense::drag()),
                );
                if zone.drag_started()
                    && let Some(start) = ui.input(|i| i.pointer.press_origin())
                {
                    ui.data_mut(|data| data.insert_temp(zone.id, start));
                }
                if zone.drag_stopped()
                    && let Some(start) = ui.data_mut(|data| data.remove_temp::<egui::Pos2>(zone.id))
                    && let Some(end) = ui.input(|i| i.pointer.latest_pos())
                {
                    let delta = end - start;
                    if delta.x.abs() >= 75. && delta.x.abs() > 2. * delta.y.abs() {
                        e.status = if delta.x > 0. {
                            "Merkliste"
                        } else {
                            "Ignoriert"
                        }
                        .into();
                        changed = true;
                        advance = true;
                    }
                }
                for (label, status) in [("← Ignorieren", "Ignoriert"), ("Merken →", "Merkliste")]
                {
                    if ui.button(label).clicked() {
                        e.status = status.into();
                        changed = true;
                        advance = true;
                    }
                }
            }
        });
        ui.columns(2, |cols| {
            changed |= field(&mut cols[0], "Notizen", &mut e.notes);
            changed |= field(&mut cols[1], "Wiedervorlage (JJJJ-MM-TT)", &mut e.follow_up);
        });
        if !e.follow_up.is_empty()
            && chrono::NaiveDate::parse_from_str(&e.follow_up, "%Y-%m-%d").is_err()
        {
            ui.colored_label(egui::Color32::DARK_RED, "Datum prüfen, z. B. 2027-01-15.");
        }
        if changed {
            self.db.save_entry(self.id, key, e)?;
            self.approved = false;
        }
        if advance {
            let f = &self.filter;
            let next = self
                .w
                .entries
                .iter()
                .filter(|(k, e)| {
                    e.status == "Neu"
                        && (f.stage.is_empty() || f.stage == e.status)
                        && f.includes(&e.job)
                        && f.run
                            .is_none_or(|n| self.w.runs[n].keys.binary_search(k).is_ok())
                })
                .max_by_key(|(_, e)| e.score)
                .map(|(k, _)| k.clone());
            self.select(next);
            return Ok(());
        }
        egui::CollapsingHeader::new("Stellenbeschreibung")
            .default_open(true)
            .show(ui, |ui| {
                egui::ScrollArea::vertical()
                    .id_salt("description")
                    .max_height(190.)
                    .show(ui, |ui| {
                        ui.label(&e.job.description);
                    });
            });
        if !e.job.company.is_empty() && e.job.source != "Demo" {
            if ui.button("Firmennamen mit SearXNG recherchieren").clicked() {
                let (url, company) = (self.local_url.clone(), e.job.company.clone());
                self.launch("Firmenrecherche …", move || {
                    Event::Research(crate::search::research(&url, &company))
                });
                return Ok(());
            }
            for item in &e.research {
                if web_url(&item.url).is_some() {
                    ui.hyperlink_to(&item.title, &item.url);
                    ui.small(&item.snippet);
                }
            }
        }
        let text = e.job.text();
        let cv = &self.w.profile.cv;
        if !self.token.is_empty() {
            ui.separator();
            ui.strong("Einzelanalyse · OpenAI");
            ui.label("Sendet die Stellenanzeige an api.openai.com. Die Antwort ist eine ungeprüfte Einschätzung.");
            if !cv.is_empty() {
                ui.checkbox(
                    &mut self.include_cv,
                    "Auch den vollständigen CV-Text einschließlich Kontaktdaten an OpenAI senden",
                );
            }
            if ui.button("Kostenpflichtige Analyse anfragen").clicked() {
                let (token, model, job, cv) = (
                    self.token.clone(),
                    self.model.clone(),
                    text.clone(),
                    self.include_cv.then(|| cv.clone()),
                );
                self.include_cv = false;
                self.launch("Analysiere …", move || {
                    Event::Message(ai::analyze(&token, &model, &job, cv.as_deref()))
                });
                return Ok(());
            }
        }
        if !self.answer.is_empty() {
            ui.group(|ui| {
                ui.label(&self.answer);
            });
        }
        ui.separator();
        ui.heading("Lebenslauf abgleichen");
        if cv.is_empty() {
            if ui.button("Lebenslauf importieren").clicked() {
                self.select(None);
                self.page = Page::Resume;
            }
            return Ok(());
        }
        let comparison = self.comparison.get_or_insert_with(|| {
            let missing = cv::gaps(cv, &text);
            let matched = cv::skills(&text)
                .into_iter()
                .filter(|s| !missing.contains(s))
                .collect();
            Comparison {
                matched,
                missing,
                evidence: cv::evidence(cv, &text),
            }
        });
        ui.label(format!("Im CV gefunden: {}", comparison.matched.join(", ")));
        ui.label(format!(
            "Im CV nicht erkannt: {}",
            comparison.missing.join(", ")
        ));
        ui.small("Lokaler Textvergleich. Ein erwähnter Begriff ist keine bestätigte Anforderung.");
        let mut edit = false;
        ui.collapsing("Belegte Passagen für den Entwurf auswählen", |ui| {
            for passage in &comparison.evidence {
                if !cv.contains(passage) {
                    continue;
                }
                ui.label(passage);
                if !e.draft.contains(passage) && ui.small_button("Passage übernehmen").clicked() {
                    if !e.draft.is_empty() {
                        e.draft.push_str("\n\n");
                    }
                    e.draft.push_str(passage);
                    edit = true;
                }
            }
        });
        if e.draft.is_empty()
            && ui
                .button("Vollständigen CV als Entwurf übernehmen")
                .clicked()
        {
            e.draft = cv.clone();
            edit = true;
        }
        ui.label("Eigener Entwurf für diese Stelle · Änderungen werden lokal gespeichert");
        edit |= ui
            .add(
                egui::TextEdit::multiline(&mut e.draft)
                    .desired_rows(8)
                    .desired_width(f32::INFINITY),
            )
            .changed();
        if edit {
            self.approved = false;
            self.db.save_entry(self.id, key, e)?;
        }
        if e.draft.trim().is_empty() {
            return Ok(());
        }
        ui.checkbox(
            &mut self.approved,
            "Ich habe den Entwurf und seine Aussagen für diese Stelle geprüft.",
        );
        if !self.approved {
            return Ok(());
        }
        let mut export = None;
        ui.horizontal_wrapped(|ui| {
            for (name, ext) in [("Word", "docx"), ("Markdown", "md"), ("Text", "txt")] {
                if ui.button(format!("{name} exportieren")).clicked() {
                    export = Some(ext);
                }
            }
        });
        if let Some(ext) = export
            && let Some(path) = rfd::FileDialog::new()
                .set_file_name(format!("Lebenslauf.{ext}"))
                .save_file()
        {
            cv::export(&path, &e.draft)?;
            self.status = "Entwurf exportiert".into();
        }
        if !verified(e) || !matches!(e.status.as_str(), "Neu" | "Merkliste" | "In Arbeit") {
            ui.small("Bewerbung über die Originalanzeige abschließen. Danach den Status hier aktualisieren.");
            return Ok(());
        }
        ui.separator();
        ui.strong("Einzelbewerbung im sichtbaren Browser");
        ui.label(&e.job.url);
        ui.label("Auch beim Ausfüllen können Kontakt und Dokument bereits an den Anbieter gehen. Jeder Start sperrt eine erneute Assistenz für dieses Ziel.");
        ui.columns(2, |cols| {
            field(&mut cols[0], "Vorname", &mut self.contact.first);
            field(&mut cols[1], "Nachname", &mut self.contact.last);
            field(&mut cols[0], "E-Mail", &mut self.contact.email);
            field(&mut cols[1], "Telefon", &mut self.contact.phone);
        });
        let mut action = None;
        ui.horizontal_wrapped(|ui| {
            if ui.button("Nur ausfüllen").clicked() {
                action = Some(false);
            }
            if ui.button("Diese Bewerbung einmal absenden").clicked() {
                action = Some(true);
            }
        });
        if let Some(send) = action {
            ensure!(
                browser::installed(),
                "Chrome oder Chromium fehlt. Die Stelle bleibt für die Assistenz verfügbar."
            );
            ensure!(
                !self.contact.first.trim().is_empty()
                    && !self.contact.last.trim().is_empty()
                    && self.contact.email.contains('@'),
                "Name und E-Mail prüfen."
            );
            let temp = tempfile::tempdir()?;
            let file = temp.path().join("Lebenslauf.docx");
            cv::export(&file, &e.draft)?;
            let url = e.job.url.clone();
            let mut contact = self.contact.clone();
            contact.expected_title = e.job.title.clone();
            self.db.reserve(self.id, key, e)?;
            self.approved = false;
            self.launch(
                "Browser läuft · Ergebnis anschließend manuell prüfen",
                move || {
                    let _keep = temp;
                    Event::Message(browser::assist(&url, &contact, &file, send))
                },
            );
        }
        Ok(())
    }
}
