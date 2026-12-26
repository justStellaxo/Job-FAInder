use super::*;

/// Inputs of the search page that are not part of the profile.
#[derive(Default)]
pub(super) struct State {}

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
            if self.run.is_some() {
                ui.disable();
            }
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
}
