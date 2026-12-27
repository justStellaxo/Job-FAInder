use super::*;
use crate::mail::{self, Lead};
use sources::adzuna::{self, Key as Access};

/// Inputs of the search page that are not part of the profile.
#[derive(Default)]
pub(super) struct State {
    /// A board that did not answer the check, with the reason.
    rejected: Option<(Source, String)>,
    /// Boards seen in web results, with the state they were collected for.
    seen: (Option<[usize; 3]>, i64, Vec<Source>),
    /// Postings read from a pasted link, waiting for a decision.
    found: Vec<Job>,
    /// Where the user found a job entered by hand.
    origin: String,
    initiative: bool,
    leads: Vec<(bool, Lead)>,
    access: Option<Access>,
    loaded: bool,
    app_id: String,
    app_key: String,
    portal_filter: String,
    employer_filter: String,
}

impl State {
    pub(super) fn has_input(&self) -> bool {
        !self.leads.is_empty()
            || !self.found.is_empty()
            || !self.origin.trim().is_empty()
            || self.initiative
    }

    pub(super) fn discard_input(&mut self) {
        self.leads.clear();
        self.found.clear();
        self.origin.clear();
        self.initiative = false;
    }

    /// The stored Adzuna access, read once per session.
    pub(super) fn access(&mut self) -> Option<Access> {
        if !self.loaded {
            self.loaded = true;
            self.access = adzuna::load();
        }
        self.access.clone()
    }
}

/// A pasted address or, for the chosen platform, a plain id.
fn board(platform: &str, input: &str) -> Result<Source> {
    if let Some(source) = sources::detect(input) {
        return Ok(source);
    }
    ensure!(
        !input.contains(['/', '.', ':']),
        "In dieser Adresse steckt kein bekanntes Board. Öffne auf der Karriereseite eine Stelle und füge deren Adresse ein. Unterstützt werden: {}.",
        sources::BOARDS.join(", ")
    );
    Ok(Source::new(platform, input))
}

fn starters() -> impl Iterator<Item = Source> {
    ["SearXNG"]
        .iter()
        .chain(sources::FEEDS)
        .map(|name| Source::new(name, ""))
}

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
        changed |= filter::radius(ui, &mut p.region, &mut p.radius);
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
        ui.label("Nur SearXNG und Adzuna erhalten Suchbegriffe und Region; SearXNG gibt sie an Suchmaschinen weiter, je Titel eine Anfrage, höchstens drei. Feeds und Arbeitgeberboards werden ohne Suchbegriffe geladen und lokal gefiltert. Der Lebenslauf bleibt lokal.");
        if p.sources.is_empty() {
            ui.label("Noch keine Quelle gewählt. Für den Anfang eignen sich die lokale Websuche und die öffentlichen Feeds, darunter viele internationale Remote-Stellen. Firmen aus der Region ergänzt du unten als Board.");
            if ui.button("Startquellen übernehmen").clicked() {
                p.sources.extend(starters());
                changed = true;
            }
        }
        ui.horizontal_wrapped(|ui| {
            for source in starters() {
                let mut on = p.sources.contains(&source);
                if ui.checkbox(&mut on, &source.name).changed() {
                    if on {
                        p.sources.push(source);
                    } else {
                        p.sources.retain(|s| s != &source);
                    }
                    changed = true;
                }
            }
        });
        if p.sources.iter().any(|source| source.name == "Karriere.NRW") {
            ui.horizontal_wrapped(|ui| {
                ui.small("Karriere.NRW liefert die erste Seite.");
                as_link(ui.hyperlink_to(
                    "Alle Angebote bei Karriere.NRW öffnen",
                    "https://karriere.nrw/",
                ));
            });
        }
        if changed {
            self.persist_profile()?;
        }
        self.boards(ui)?;
        self.adzuna(ui)?;
        ui.add_space(8.);
        let access = self.finder.access().is_some();
        let p = &self.w.profile;
        let usable = |s: &&Source| access || s.name != "Adzuna";
        let ready: Vec<Source> = p.sources.iter().filter(usable).cloned().collect();
        if ready.len() < p.sources.len() {
            ui.label("Adzuna wird ausgelassen, weil die Zugangsdaten fehlen.");
        }
        let mut selected = None;
        ui.horizontal_wrapped(|ui| {
            if self.run.is_some() {
                ui.disable();
            }
            let noun = if ready.len() == 1 {
                "Quelle"
            } else {
                "Quellen"
            };
            if primary(ui, &format!("Live suchen  ·  {} {noun}", ready.len())) {
                selected = Some(ready);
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
            ui.label("Links mit * öffnen die Portalseite zur manuellen Suche. Andere Links übernehmen je nach Anbieter den ersten Titel und gegebenenfalls den ersten Ort.");
            let portals = sources::portals(&p.query, &p.region);
            let filter = &mut self.finder.portal_filter;
            field(ui, "Portale nach Name oder Gruppe filtern", filter);
            let term = filter.trim().to_lowercase();
            let mut shown = 0;
            for group in portals.chunk_by(|a, b| a.group == b.group) {
                let name = group[0].group;
                let matching = group.iter().filter(|portal| {
                    term.is_empty() || name.to_lowercase().contains(&term)
                        || portal.name.to_lowercase().contains(&term)
                }).collect::<Vec<_>>();
                if matching.is_empty() {
                    continue;
                }
                shown += matching.len();
                ui.strong(name);
                ui.horizontal_wrapped(|ui| {
                    for portal in matching {
                        let mark = if portal.filled { "" } else { " *" };
                        as_link(ui.hyperlink_to(format!("{}{mark}", portal.name), &portal.url));
                    }
                });
            }
            ui.small(format!("{shown} von {} Portalen", portals.len()));
        });
        self.own_job(ui)?;
        self.alerts(ui)?;
        if let Some(s) = selected {
            self.search(s)?;
        }
        Ok(())
    }

    fn boards(&mut self, ui: &mut Ui) -> Result<()> {
        let mut check = None;
        ui.strong("Arbeitgeber hinzufügen");
        ui.horizontal_wrapped(|ui| {
            let label = ui
                .label("Adresse der Karriereseite, einer Stelle oder Board-ID")
                .id;
            ui.add(
                egui::TextEdit::singleline(&mut self.board)
                    .hint_text("z. B. jobs.lever.co/firma")
                    .desired_width(260.),
            )
            .labelled_by(label);
            let combo = row_combo(ui, "platform", &self.platform).show_ui(ui, |ui| {
                for &name in sources::BOARDS {
                    ui.selectable_value(&mut self.platform, name.into(), name);
                }
                reveal_focus(ui);
            });
            describe_combo(&combo.response, "Plattform", &self.platform);
            if ui.button("Prüfen und hinzufügen").clicked() && !self.board.trim().is_empty() {
                check = Some(board(&self.platform, self.board.trim()));
            }
        });
        match sources::detect(&self.board) {
            Some(source) => ui.label(format!("Erkannt: {}", source.label())),
            None => ui.label(format!(
                "Bei {} steht die ID in der Adresse: {}. Ist die Adresse vollständig, erkennt die App die Plattform selbst.",
                self.platform,
                sources::hint(&self.platform)
            )),
        };
        if let Some(source) = employers::choose(
            ui,
            &self.w.profile.sources,
            &mut self.finder.employer_filter,
        ) {
            check = Some(Ok(source));
        }
        if let Some((source, reason)) = &self.finder.rejected {
            let source = source.clone();
            ui.label(format!("{}: {reason}", source.label()));
            let mut dismissed = false;
            ui.horizontal_wrapped(|ui| {
                if ui.button("Trotzdem hinzufügen").clicked() {
                    employers::add(&mut self.w.profile, source);
                    self.board.clear();
                    dismissed = true;
                }
                dismissed |= ui.button("Nicht hinzufügen").clicked();
            });
            if dismissed {
                self.finder.rejected = None;
                self.persist_profile()?;
            }
        }
        let Profile {
            sources, employers, ..
        } = &mut self.w.profile;
        let mut changed = false;
        sources.retain(|s| {
            if s.board.is_empty() || s.name == "Adzuna" {
                return true;
            }
            let label = s.label();
            let remove = ui
                .horizontal_wrapped(|ui| {
                    if sources::NAMELESS.contains(&s.name.as_str()) {
                        let name = employers.entry(label.clone()).or_insert_with(|| {
                            sources::employer_name(s).unwrap_or_default().into()
                        });
                        let id = ui.label(format!("{label} · Name des Arbeitgebers")).id;
                        changed |= ui
                            .add(
                                egui::TextEdit::singleline(name)
                                    .hint_text(sources::employer_name(s).unwrap_or("Name ergänzen"))
                                    .desired_width(180.),
                            )
                            .labelled_by(id)
                            .changed();
                    } else {
                        ui.label(&label);
                    }
                    ui.small_button("Entfernen").clicked()
                })
                .inner;
            if remove {
                employers.remove(&label);
            }
            changed |= remove;
            !remove
        });
        if changed {
            self.persist_profile()?;
        }
        let hints = self.seen_boards();
        if !hints.is_empty() {
            ui.collapsing(
                format!("Boards aus der Websuche · {}", hints.len()),
                |ui| {
                    ui.label("Diese Arbeitgeber kamen in Webtreffern vor. Je nach Board sind auch Anzeigen ohne Stellentext enthalten.");
                    for source in hints {
                        if ui
                            .button(format!("Prüfen und hinzufügen: {}", source.label()))
                            .clicked()
                        {
                            check = Some(Ok(source));
                        }
                    }
                },
            );
        }
        if let Some(source) = check {
            self.check_board(source?)?;
        }
        Ok(())
    }

    /// Boards behind web results that are not in the profile yet.
    fn seen_boards(&mut self) -> Vec<Source> {
        let known = &self.w.profile.sources;
        let state = [self.w.entries.len(), self.w.runs.len(), known.len()];
        let seen = &mut self.finder.seen;
        if (seen.0, seen.1) != (Some(state), self.id) {
            let mut found: Vec<Source> = Vec::new();
            let web = self
                .w
                .entries
                .values()
                .filter(|e| e.job.source == "SearXNG");
            for source in web.filter_map(|e| sources::detect(&e.job.url)) {
                if found.len() < 12 && !known.contains(&source) && !found.contains(&source) {
                    found.push(source);
                }
            }
            *seen = (Some(state), self.id, found);
        }
        seen.2.clone()
    }

    fn check_board(&mut self, source: Source) -> Result<()> {
        self.finder.rejected = None;
        ensure!(
            !self.w.profile.sources.contains(&source),
            "{} ist bereits gewählt.",
            source.label()
        );
        self.launch(&format!("Prüfe {} …", source.label()), move || {
            let result = sources::probe(&source, &AtomicBool::new(false));
            Event::Done(Box::new(move |app| app.checked(source, result)))
        });
        Ok(())
    }

    fn checked(&mut self, source: Source, result: Result<String>) -> Result<()> {
        match result {
            Ok(text) => {
                employers::add(&mut self.w.profile, source);
                self.board.clear();
                self.persist_profile()?;
                self.status = text;
            }
            Err(err) => {
                self.status = "Board nicht hinzugefügt".into();
                self.finder.rejected = Some((source, err.to_string()));
            }
        }
        Ok(())
    }

    fn adzuna(&mut self, ui: &mut Ui) -> Result<()> {
        let access = self.finder.access().is_some();
        let mut changed = false;
        let mut result = Ok(());
        ui.collapsing("Adzuna mit eigenem Schlüssel durchsuchen", |ui| {
            ui.label("Adzuna sammelt Stellen vieler Portale in Deutschland, Österreich und der Schweiz. Bei einer Suche erhält Adzuna Titel, Ort und deine Zugangsdaten. Der Text ist nur ein Ausschnitt, geschätzte Gehälter sind gekennzeichnet.");
            ui.horizontal_wrapped(|ui| {
                super::adzuna::logo(ui, "de");
                as_link(ui.hyperlink_to("Schlüssel bei Adzuna", "https://developer.adzuna.com"));
                as_link(ui.hyperlink_to("API-Bedingungen", "https://developer.adzuna.com/docs/terms_of_service"));
            });
            let state = &mut self.finder;
            if !access {
                field(ui, "App-ID", &mut state.app_id);
                let label = ui.label("App-Schlüssel").id;
                ui.add(
                    egui::TextEdit::singleline(&mut state.app_key)
                        .password(true)
                        .desired_width(f32::INFINITY),
                )
                .labelled_by(label);
                ui.small(if cfg!(windows) {
                    "Gespeichert wird in der Windows-Anmeldeinformationsverwaltung, nicht in den Profildaten oder Sicherungen."
                } else {
                    "Gilt nur für diese Sitzung und wird nicht gespeichert."
                });
                if ui.button("Zugangsdaten übernehmen").clicked() {
                    result = Access::new(&state.app_id, &state.app_key).and_then(|key| {
                        let kept = adzuna::save(&key);
                        state.access = Some(key);
                        state.app_id.clear();
                        state.app_key.clear();
                        self.status = if kept? {
                            "Adzuna-Zugangsdaten gespeichert. Jetzt Länder wählen."
                        } else {
                            "Adzuna-Zugangsdaten gelten für diese Sitzung. Jetzt Länder wählen."
                        }
                        .into();
                        Ok(())
                    });
                }
                return;
            }
            let chosen = &mut self.w.profile.sources;
            ui.horizontal_wrapped(|ui| {
                for (code, country) in adzuna::COUNTRIES {
                    let source = Source::new("Adzuna", code);
                    let mut on = chosen.contains(&source);
                    if ui.checkbox(&mut on, *country).changed() {
                        changed = true;
                        if on {
                            chosen.push(source);
                        } else {
                            chosen.retain(|s| s != &source);
                        }
                    }
                }
            });
            if ui.button("Zugangsdaten löschen").clicked() {
                result = adzuna::delete();
                if result.is_ok() {
                    state.access = None;
                    chosen.retain(|s| s.name != "Adzuna");
                    changed = true;
                    self.status = "Adzuna-Zugangsdaten gelöscht".into();
                }
            }
        });
        if changed {
            self.persist_profile()?;
        }
        result
    }

    /// Takes over a job and empties the form. It stays filled if the job is already known.
    fn keep(&mut self, job: Job, origin: &str, initiative: bool) -> Result<()> {
        self.capture(job, origin, initiative)?;
        self.manual = Job::default();
        let state = &mut self.finder;
        state.found.clear();
        state.origin.clear();
        state.initiative = false;
        Ok(())
    }

    fn own_job(&mut self, ui: &mut Ui) -> Result<()> {
        let mut read = false;
        let mut add = false;
        let mut take = None;
        ui.collapsing("Eigene Stelle erfassen: per Link oder von Hand", |ui| {
            field(ui, "Link zur Stelle, falls vorhanden", &mut self.manual.url);
            ui.label("„Stelle aus dem Link lesen“ ruft die Seite einmal ab, sofern sie das erlaubt. Portale wie LinkedIn, StepStone oder Indeed werden nicht gelesen.");
            read = ui.button("Stelle aus dem Link lesen").clicked();
            for (i, job) in self.finder.found.iter().enumerate() {
                egui::Frame::group(ui.style())
                    .fill(Color32::WHITE)
                    .show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.strong(&job.title);
                        ui.label(format!("{} · {}", job.company, job.location));
                        ui.label(job.details.summary());
                        let text: String = job.description.chars().take(400).collect();
                        ui.label(format!("{text} …"));
                        ui.small(format!("Fundort: {}", job.url));
                        if ui.button("Diese Stelle auf die Merkliste setzen").clicked() {
                            take = Some(i);
                        }
                    });
            }
            field(
                ui,
                "Fundort, z. B. Portal, Aushang oder Empfehlung",
                &mut self.finder.origin,
            );
            ui.checkbox(
                &mut self.finder.initiative,
                "Initiativbewerbung ohne ausgeschriebene Stelle",
            );
            ui.columns(2, |cols| {
                field(&mut cols[0], "Stellentitel", &mut self.manual.title);
                field(&mut cols[1], "Arbeitgeber", &mut self.manual.company);
            });
            field(ui, "Ort", &mut self.manual.location);
            ui.checkbox(&mut self.manual.remote, "Remote möglich");
            text_area(ui, "Stellentext", &mut self.manual.description, 4);
            add = ui.button("Auf die Merkliste setzen").clicked();
        });
        if read {
            self.finder.found.clear();
            let link = self.manual.url.clone();
            self.launch("Lese die Seite …", move || {
                let result = sources::read_page(&link);
                Event::Done(Box::new(move |app| {
                    app.finder.found = result?;
                    app.status = "Stelle gelesen. Angaben prüfen, dann übernehmen.".into();
                    Ok(())
                }))
            });
        }
        if let Some(i) = take {
            let job = self.finder.found[i].clone();
            let site = web_url(&job.url).and_then(|url| url.host_str().map(str::to_owned));
            let origin = match self.finder.origin.trim() {
                "" => site.unwrap_or_default(),
                origin => origin.to_owned(),
            };
            return self.keep(job, &origin, false);
        }
        if add {
            let origin = self.finder.origin.clone();
            return self.keep(self.manual.clone(), &origin, self.finder.initiative);
        }
        Ok(())
    }

    fn alerts(&mut self, ui: &mut Ui) -> Result<()> {
        let mut take = false;
        ui.collapsing("Jobalarm-Mails einlesen (.eml)", |ui| {
            ui.label("Speichere Jobalarme im Mailprogramm als .eml-Datei. Die App liest Titel, Link, Absender-Domain und Datum aus. Sie öffnet keinen Link.");
            if ui.button("Mails auswählen").clicked()
                && let Some(paths) = self.dialog.clone()
                    .add_filter("E-Mail", &["eml"])
                    .pick_files()
            {
                self.launch("Lese Mails …", move || {
                    let results: Vec<_> = paths
                        .iter()
                        .map(|path| {
                            let name = path.file_name().unwrap_or_default().to_string_lossy();
                            mail::read(path).map_err(|err| anyhow!("{name}: {err}"))
                        })
                        .collect();
                    Event::Done(Box::new(move |app| app.offer(results)))
                });
            }
            if self.finder.leads.is_empty() {
                return;
            }
            ui.label("Nicht jeder Link ist eine Stelle. Wähle aus, was du übernehmen möchtest.");
            ui.label("Weiterleitungslinks können persönliche Kennungen enthalten. Übernommene Links werden lokal gespeichert und können in Exporten und Sicherungen stehen.");
            let leads = &mut self.finder.leads;
            for (on, lead) in leads.iter_mut() {
                ui.checkbox(on, &lead.title);
                let host = web_url(&lead.url).and_then(|url| url.host_str().map(str::to_owned));
                ui.small(format!(
                    "Link zu {} · Mail von {} {}",
                    host.unwrap_or_default(),
                    lead.sender,
                    lead.date
                ));
                egui::CollapsingHeader::new("Vollständige Adresse anzeigen")
                    .id_salt(("mail-url", &lead.url))
                    .show(ui, |ui| {
                        ui.add(egui::Label::new(egui::RichText::new(&lead.url).monospace()).wrap());
                    });
            }
            let chosen = leads.iter().filter(|(on, _)| *on).count();
            ui.horizontal_wrapped(|ui| {
                if ui.button("Alle auswählen").clicked() {
                    leads.iter_mut().for_each(|(on, _)| *on = true);
                }
                take = ui
                    .add_enabled(
                        chosen > 0,
                        egui::Button::new(if chosen == 1 {
                            "1 als Suchhinweis übernehmen".to_owned()
                        } else {
                            format!("{chosen} als Suchhinweise übernehmen")
                        }),
                    )
                    .clicked();
                if ui.button("Liste verwerfen").clicked() {
                    leads.clear();
                }
            });
        });
        if take {
            self.take_leads()?;
        }
        Ok(())
    }

    fn offer(&mut self, results: Vec<Result<Vec<Lead>>>) -> Result<()> {
        let mut failed = Vec::new();
        for result in results {
            match result {
                Ok(leads) => {
                    for lead in leads {
                        if !self.finder.leads.iter().any(|(_, l)| l.url == lead.url) {
                            self.finder.leads.push((false, lead));
                        }
                    }
                }
                Err(err) => failed.push(err.to_string()),
            }
        }
        self.status = match self.finder.leads.len() {
            1 => "1 Link gefunden".into(),
            count => format!("{count} Links gefunden"),
        };
        ensure!(failed.is_empty(), "{}", failed.join(" · "));
        Ok(())
    }

    fn take_leads(&mut self) -> Result<()> {
        let mut keys = BTreeSet::new();
        let mut added = Vec::new();
        let mut known = 0;
        for (_, lead) in self.finder.leads.iter().filter(|(on, _)| *on) {
            let mut e = Entry {
                job: lead.job(),
                status: "Neu".into(),
                origin: format!("Jobalarm von {}", lead.sender),
                ..Default::default()
            };
            let text = format!("Aus Jobalarm von {} übernommen", lead.sender);
            details::log(&mut e, text);
            let taken = |k: &str| self.w.entries.contains_key(k) || keys.contains(k);
            if let Some((key, e)) = details::capture::outside(&self.w.profile, taken, e) {
                keys.insert(key.clone());
                added.push((key, e));
            } else {
                known += 1;
            }
        }
        self.db.add_entries(self.id, &added)?;
        let label = if added.len() == 1 {
            "Suchhinweis"
        } else {
            "Suchhinweise"
        };
        self.status = format!(
            "{} {label} übernommen, {known} schon vorhanden",
            added.len()
        );
        self.w.entries.extend(added);
        self.finder.leads.clear();
        self.page = Page::Results;
        self.filter = Filter::default();
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn uncommitted_mail_links_also_need_a_close_decision() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let mut app = App::new(Store::open(dir.path())?, false)?;
        app.new_name = "Test".into();
        app.create()?;
        app.offer(vec![Ok(vec![Lead {
            title: "Test".into(),
            url: "https://example.org/a".into(),
            sender: "example.org".into(),
            date: String::new(),
        }])])?;
        assert!(!app.may_close());
        assert_eq!(app.finder.leads.len(), 1);
        Ok(())
    }

    use super::*;
    use egui::{Pos2, RawInput, Rect, Shape, Vec2};

    const ALL: &[&str] = &[
        "Boards aus der Websuche · 1",
        "Adzuna mit eigenem Schlüssel durchsuchen",
        "Weitere Portale im Browser öffnen",
        "Eigene Stelle erfassen: per Link oder von Hand",
        "Jobalarm-Mails einlesen (.eml)",
    ];

    /// Visible texts with their area and clip.
    fn frame(
        app: &mut App,
        ctx: &egui::Context,
        size: Vec2,
        events: Vec<egui::Event>,
    ) -> Vec<(String, Rect, Rect)> {
        let input = RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, size)),
            events,
            ..Default::default()
        };
        let out = ctx.run(input, |ctx| app.render(ctx));
        let text = |s: egui::epaint::ClippedShape| match s.shape {
            Shape::Text(t) => Some((
                t.galley.text().to_string(),
                t.visual_bounding_rect(),
                s.clip_rect,
            )),
            _ => None,
        };
        out.shapes.into_iter().filter_map(text).collect()
    }

    const TALL: Vec2 = egui::vec2(1180., 6000.);

    fn click(app: &mut App, ctx: &egui::Context, label: &str) {
        let items = frame(app, ctx, TALL, vec![]);
        let pos = items.iter().find(|(s, ..)| s == label);
        let pos = pos
            .unwrap_or_else(|| panic!("{label} missing: {items:?}"))
            .1;
        let button = |pressed| egui::Event::PointerButton {
            pos: pos.center(),
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: Default::default(),
        };
        let moved = egui::Event::PointerMoved(pos.center());
        frame(app, ctx, TALL, vec![moved, button(true)]);
        frame(app, ctx, TALL, vec![button(false)]);
    }

    fn sees(app: &mut App, ctx: &egui::Context, part: &str) -> bool {
        let items = frame(app, ctx, TALL, vec![]);
        items.iter().any(|(s, ..)| s.contains(part))
    }

    fn start(dir: &std::path::Path) -> Result<(App, egui::Context)> {
        let mut app = App::new(Store::open(dir)?, false)?;
        app.new_name = "Test".into();
        app.create()?;
        let ctx = egui::Context::default();
        style(&ctx);
        ctx.style_mut(|s| s.animation_time = 0.);
        Ok((app, ctx))
    }

    fn web_hit(app: &mut App) {
        let job = Job {
            id: "web".into(),
            source: "SearXNG".into(),
            title: "Koch".into(),
            company: "jobs.lever.co".into(),
            url: "https://jobs.lever.co/firma/1".into(),
            ..Default::default()
        };
        app.w.add(job, Some(Source::new("SearXNG", ""))).unwrap();
    }

    fn lead(url: &str) -> Lead {
        Lead {
            title: "Koch (m/w/d)".into(),
            url: url.into(),
            sender: "example.org".into(),
            date: "2026-12-26".into(),
        }
    }

    #[test]
    fn starters_and_boards_are_saved_only_after_a_decision() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let (mut app, ctx) = start(dir.path())?;
        click(&mut app, &ctx, "Startquellen übernehmen");
        assert_eq!(app.w.profile.sources.len(), sources::FEEDS.len() + 1);
        assert!(!sees(&mut app, &ctx, "Startquellen übernehmen"));

        assert!(board("Lever", "https://firma.de/karriere").is_err());
        assert_eq!(board("Ashby", "firma")?, Source::new("Ashby", "firma"));
        let source = board("Ashby", "https://jobs.lever.co/firma/1")?;
        assert_eq!(source, Source::new("Lever", "firma"));

        web_hit(&mut app);
        assert!(sees(&mut app, &ctx, ALL[0]));
        assert_eq!(app.w.profile.sources.len(), sources::FEEDS.len() + 1);
        app.checked(source.clone(), Err(anyhow!("HTTP 404")))?;
        assert!(sees(&mut app, &ctx, "Lever firma: HTTP 404"));
        click(&mut app, &ctx, "Nicht hinzufügen");
        assert!(!sees(&mut app, &ctx, "HTTP 404"));
        assert_eq!(app.w.profile.sources.len(), sources::FEEDS.len() + 1);
        app.checked(source.clone(), Ok("12 Stellen gefunden".into()))?;
        assert!(sees(&mut app, &ctx, "12 Stellen gefunden"));
        assert!(!sees(&mut app, &ctx, ALL[0]));
        assert!(app.check_board(source.clone()).is_err());

        let names = &mut app.w.profile.employers;
        names.insert(source.label(), "Firma GmbH".into());
        click(&mut app, &ctx, "Entfernen");
        let p = app.db.load(app.id)?.profile;
        assert!(!p.sources.contains(&source) && p.employers.is_empty());
        Ok(())
    }

    #[test]
    fn filtering_portals_and_opening_suggestions_do_not_trigger_requests() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let (mut app, ctx) = start(dir.path())?;
        click(&mut app, &ctx, ALL[2]);
        app.finder.portal_filter = "stepstone".into();
        assert!(sees(&mut app, &ctx, "StepStone"));
        assert!(!sees(&mut app, &ctx, "hokify"));
        app.finder.portal_filter = "ÖSTERREICH".into();
        assert!(sees(&mut app, &ctx, "hokify"));
        click(&mut app, &ctx, ALL[2]);
        click(
            &mut app,
            &ctx,
            &format!("Arbeitgeber auswählen · {} Vorschläge", employers::COUNT),
        );
        assert!(sees(&mut app, &ctx, "Lingoda · Bildung"));
        app.finder.employer_filter = "  bildung ".into();
        assert!(sees(&mut app, &ctx, "Lingoda · Bildung"));
        assert!(!sees(&mut app, &ctx, "Unzer · Zahlungsverkehr"));
        app.finder.employer_filter = "UNZER".into();
        assert!(sees(&mut app, &ctx, "Unzer · Zahlungsverkehr"));
        assert!(!sees(&mut app, &ctx, "Lingoda · Bildung"));
        assert!(!app.busy() && app.w.profile.sources.is_empty());
        Ok(())
    }

    #[test]
    fn found_jobs_and_mail_links_need_a_click() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let (mut app, ctx) = start(dir.path())?;
        app.finder.found = vec![Job {
            source: "Manuell".into(),
            title: "Köchin".into(),
            company: "Firma GmbH".into(),
            url: "https://firma.de/1".into(),
            description: "Homeoffice möglich".into(),
            work_mode: Some(Mode::Unknown),
            ..Default::default()
        }];
        click(&mut app, &ctx, ALL[3]);
        assert!(sees(&mut app, &ctx, "Fundort: https://firma.de/1"));
        assert!(app.w.entries.is_empty());
        click(&mut app, &ctx, "Diese Stelle auf die Merkliste setzen");
        let e = &app.db.load(app.id)?.entries["https://firma.de/1"];
        assert_eq!((e.status.as_str(), e.job.remote), ("Merkliste", true));
        assert!(e.activity[0].text.ends_with("https://firma.de/1"));
        assert!(app.selected.is_some());

        app.select(None);
        app.page = Page::Search;
        app.offer(vec![Ok(vec![
            lead("https://firma.de/1"),
            lead("https://firma.de/2"),
            lead("https://firma.de/3"),
        ])])?;
        app.finder.leads[0].0 = true;
        app.finder.leads[1].0 = true;
        click(&mut app, &ctx, ALL[4]);
        click(&mut app, &ctx, "2 als Suchhinweise übernehmen");
        assert_eq!(app.status, "1 Suchhinweis übernommen, 1 schon vorhanden");
        let w = app.db.load(app.id)?;
        assert_eq!(w.entries.len(), 2);
        assert_eq!(w.entries["https://firma.de/1"].job.title, "Köchin");
        assert_eq!(w.entries["https://firma.de/2"].job.source, "Jobalarm");
        Ok(())
    }

    #[test]
    fn mail_preview_hides_identifiers_and_history_omits_them() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let (mut app, ctx) = start(dir.path())?;
        let url = "https://example.org/1?token=fake";
        app.offer(vec![Ok(vec![lead(url)])])?;
        assert_eq!(app.status, "1 Link gefunden");
        click(&mut app, &ctx, ALL[4]);
        assert!(sees(&mut app, &ctx, "Link zu example.org"));
        assert!(!sees(&mut app, &ctx, "token=fake"));
        click(&mut app, &ctx, "Vollständige Adresse anzeigen");
        assert!(sees(&mut app, &ctx, url));
        assert!(!app.busy() && app.db.load(app.id)?.entries.is_empty());
        click(&mut app, &ctx, "Koch (m/w/d)");
        click(&mut app, &ctx, "1 als Suchhinweis übernehmen");
        let w = app.db.load(app.id)?;
        let entry = w.entries.values().next().unwrap();
        assert_eq!(entry.job.url, url);
        assert_eq!(
            entry.activity[0].text,
            "Aus Jobalarm von example.org übernommen"
        );
        Ok(())
    }

    #[test]
    fn adzuna_needs_access_and_opened_sections_fit() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let (mut app, ctx) = start(dir.path())?;
        web_hit(&mut app);
        app.w.profile.query = "Koch, Köchin".into();
        app.w.profile.sources = vec![Source::new("Adzuna", "de"), Source::new("Lever", "a")];
        app.finder.leads = vec![(false, lead("https://firma.de/2"))];
        app.finder.rejected = Some((Source::new("Ashby", "b"), "HTTP 404".into()));
        for label in ALL {
            click(&mut app, &ctx, label);
        }
        assert!(sees(&mut app, &ctx, "Live suchen  ·  1 Quelle"));
        assert!(sees(&mut app, &ctx, "Adzuna wird ausgelassen"));
        for size in [egui::vec2(1180., 6000.), egui::vec2(425., 9000.)] {
            frame(&mut app, &ctx, size, vec![]);
            for (text, area, clip) in frame(&mut app, &ctx, size, vec![]) {
                assert!(
                    !area.is_positive()
                        || area.left() >= clip.left() - 1. && area.right() <= clip.right() + 1.,
                    "{size:?} {text}"
                );
            }
        }
        app.finder.app_id = "ab12".into();
        app.finder.app_key = "geheim34".into();
        click(&mut app, &ctx, "Zugangsdaten übernehmen");
        assert!(app.finder.app_key.is_empty() && app.finder.access().is_some());
        assert!(sees(&mut app, &ctx, "Live suchen  ·  2 Quellen"));
        app.save_all()?;
        click(&mut app, &ctx, "Zugangsdaten löschen");
        assert!(app.finder.access().is_none());
        let p = app.db.load(app.id)?.profile;
        assert!(p.sources == [Source::new("Lever", "a")]);
        assert!(!serde_json::to_string(&p)?.contains("geheim34"));
        Ok(())
    }
}
