use super::*;

impl App {
    pub(in crate::ui) fn automation_settings(&mut self, ui: &mut Ui) -> Result<()> {
        let id = self.id;
        let mut config = self.automation.config.clone();
        design::explanation(
            ui,
            "Freigegebene Suchen starten sofort und laufen für alle Profile nacheinander. Bewerbungen versendest du selbst.",
        );
        let mut changed = false;
        let plan = config.profiles.entry(id).or_default();
        if self.w.profile.saved_searches.is_empty() {
            design::hint(
                ui,
                "Unter „Stellen suchen“ zuerst eine Suche mit Quellen speichern.",
            );
        }
        let mut stop = None;
        for (name, search) in &self.w.profile.saved_searches {
            ui.push_id(name, |ui| -> Result<()> {
                let mut enabled = plan
                    .watches
                    .get(name)
                    .is_some_and(|watch| watch.approval == signature(search));
                if ui.checkbox(&mut enabled, name).changed() {
                    if enabled {
                        plan.watches.insert(name.clone(), Watch::new(search)?);
                    } else {
                        plan.watches.remove(name);
                        stop = Some(name.clone());
                    }
                    changed = true;
                }
                design::hint(
                    ui,
                    format!(
                        "{} · {} · {}",
                        search.query,
                        search.region,
                        search
                            .sources
                            .iter()
                            .map(Source::label)
                            .collect::<Vec<_>>()
                            .join(", ")
                    ),
                );
                if enabled {
                    let watch = plan.watches.get_mut(name).unwrap();
                    ui.horizontal_wrapped(|ui| {
                        for h in [6, 12, 24] {
                            changed |= ui
                                .selectable_value(
                                    &mut watch.schedule.hours,
                                    h,
                                    format!("Alle {h} Std."),
                                )
                                .changed();
                        }
                        ui.label("Auswahl ab");
                        changed |= ui
                            .add(
                                egui::Slider::new(&mut watch.schedule.min_score, 0..=100)
                                    .suffix(" %"),
                            )
                            .changed();
                    });
                    if let Some(next) =
                        schedule::next_time(&watch.schedule).filter(|_| watch.schedule.last > 0)
                    {
                        design::hint(ui, format!("Nächster regulärer Lauf ab {next}"));
                    }
                }
                Ok(())
            })
            .inner?;
        }
        changed |= ui
            .checkbox(
                &mut plan.learning,
                "Aus Merken und Ignorieren in diesem Profil lernen",
            )
            .changed();
        design::hint(
            ui,
            "Ausschalten entfernt den Einfluss sofort. Deine Entscheidungen bleiben gespeichert.",
        );
        ui.add_space(8.);
        design::section(ui, "Posteingang");
        if let Some(mail) = &plan.mailbox {
            ui.label(mail.dir.display().to_string());
            if ui.button("Ordner trennen und Hinweise löschen").clicked() {
                plan.mailbox = None;
                changed = true;
            }
        } else {
            design::explanation(
                ui,
                "Alle fünf Minuten lokale EML-Dateien lesen. Betreff, Zuordnung und Jobalarm-Links können persönliche Daten enthalten und bleiben auf diesem Gerät. Kein Versand, keine Statusänderung.",
            );
            if ui.button("Mailordner freigeben …").clicked()
                && let Some(dir) = self.dialog.clone().pick_folder()
            {
                plan.mailbox = Some(Mailbox {
                    dir: dir.canonicalize().context("Mailordner nicht erreichbar.")?,
                    ..Default::default()
                });
                changed = true;
            }
        }
        ui.add_space(8.);
        design::section(ui, "Auf diesem Gerät");
        changed |= ui
            .checkbox(
                &mut config.notify,
                "Systemhinweise für Treffer, Einladungen, Fristen und Ausfälle",
            )
            .changed();
        changed |= ui
            .checkbox(
                &mut config.background,
                "Nach dem Schließen im Hintergrund weiterarbeiten",
            )
            .changed();
        #[cfg(windows)]
        {
            if config.background {
                changed |= ui
                    .checkbox(&mut config.startup, "Bei der Windows-Anmeldung starten")
                    .changed();
            } else {
                config.startup = false;
            }
        }
        if changed {
            #[cfg(windows)]
            let previous = self.automation.config.startup;
            #[cfg(windows)]
            if config.startup != previous {
                background::startup(config.startup)?;
            }
            let disconnected = plan.mailbox.is_none();
            #[cfg(windows)]
            let startup_changed = config.startup != previous;
            let stored = self.configure(|c| *c = config);
            #[cfg(windows)]
            if stored.is_err() && startup_changed {
                let _ = background::startup(previous);
            }
            stored?;
            if self.automation.pending.as_ref().is_some_and(|p| {
                p.id == id
                    && match &p.task {
                        TaskKind::Mail { .. } => disconnected,
                        TaskKind::Search { name, .. } => Some(name) == stop.as_ref(),
                    }
            }) {
                self.automation.pending = None;
            }
        }
        Ok(())
    }

    pub(in crate::ui) fn daily(&mut self, ui: &mut Ui) -> Result<bool> {
        let busy = self.busy();
        let state = &mut self.automation;
        if !state.problem.is_empty() {
            ui.colored_label(Color32::DARK_RED, &state.problem);
        }
        if state.config.delivery_failed && state.config.notify {
            design::hint(
                ui,
                "Systemmeldungen nicht verfügbar. Neuigkeiten findest du hier.",
            );
        }
        let today = chrono::Local::now().date_naive().to_string();
        let mut switch = None;
        for (id, name) in &self.profiles {
            if state.unavailable.contains(id) {
                ui.colored_label(
                    Color32::DARK_RED,
                    format!("Automatik für {name} pausiert. Das Profil ist nicht lesbar."),
                );
                continue;
            }
            if *id == self.id {
                continue;
            }
            let Some(other) = state.config.profiles.get(id) else {
                continue;
            };
            let news = other
                .watches
                .values()
                .any(|w| !w.failed.is_empty() || (w.day == today && !w.fresh.is_empty()))
                || other
                    .mailbox
                    .as_ref()
                    .is_some_and(|m| m.failed || !m.messages.is_empty());
            if news
                && ui
                    .add_enabled_ui(!busy, |ui| {
                        design::link(ui, &format!("Neuigkeiten in {name}"))
                    })
                    .inner
                    .clicked()
            {
                switch = Some(*id);
            }
        }
        if let Some(id) = switch {
            self.switch(id)?;
            self.automation.expanded = true;
            return Ok(true);
        }
        let Some(plan) = state.config.profiles.get(&self.id) else {
            return Ok(false);
        };
        if plan.watches.is_empty() && plan.mailbox.is_none() {
            return Ok(false);
        }

        let mut checked = 0;
        let mut fresh = BTreeSet::new();
        for (name, watch) in &plan.watches {
            if watch.day == today {
                checked += watch.checked;
                fresh.extend(&watch.fresh);
            }
            if !watch.failed.is_empty() {
                let retry = match watch.retry_at {
                    Some(t) => chrono::DateTime::from_timestamp(t, 0)
                        .map(|d| {
                            format!(
                                "Neuer Versuch ab {}",
                                d.with_timezone(&chrono::Local).format("%H:%M")
                            )
                        })
                        .unwrap_or_default(),
                    None => "Nächster Versuch im regulären Lauf".into(),
                };
                design::hint(
                    ui,
                    format!(
                        "{name} · {} nicht erreichbar · {retry}",
                        watch
                            .failed
                            .iter()
                            .map(Source::label)
                            .collect::<Vec<_>>()
                            .join(", ")
                    ),
                );
            }
        }
        if plan.mailbox.as_ref().is_some_and(|m| m.failed) {
            design::hint(
                ui,
                "Mailordner nicht lesbar. Bitte Freigabe und Pfad prüfen.",
            );
        }
        let mails = plan.mailbox.as_ref().map_or(0, |m| m.messages.len());
        ui.horizontal_wrapped(|ui| {
            design::toggle(ui, "Heute", &mut state.expanded);
            ui.label(format!(
                "{checked} geprüft   ·   {} neu   ·   {mails} Nachrichten",
                fresh.len()
            ));
            if state.pending.is_some() {
                ui.spinner();
            }
        });
        if !state.expanded {
            return Ok(false);
        }
        let mut picks_by_key = BTreeMap::new();
        for (name, watch) in &plan.watches {
            let Some(search) = self.w.profile.saved_searches.get(name) else {
                continue;
            };
            let mut profile = self.w.profile.clone();
            search.clone().apply(&mut profile);
            profile.schedule = watch.schedule.clone();
            for pick in picks(&self.w, &profile, &watch.fresh, plan.learning) {
                if picks_by_key
                    .get(&pick.key)
                    .is_none_or(|old: &advisor::Pick| old.score < pick.score)
                {
                    picks_by_key.insert(pick.key.clone(), pick);
                }
            }
        }
        let mut ranked = picks_by_key.into_values().collect::<Vec<_>>();
        ranked.sort_by_key(|pick| std::cmp::Reverse(pick.score));
        design::section(
            ui,
            format!("{} passend aus den letzten Läufen", ranked.len()),
        );
        for pick in ranked.into_iter().take(5) {
            let key = pick.key;
            let e = &self.w.entries[&key];
            let mut action = None;
            ui.push_id(&key, |ui| {
                ui.horizontal_wrapped(|ui| {
                    if design::link(ui, &e.job.title).clicked() {
                        action = Some("open");
                    }
                    ui.label(format!("{} · {} %", e.job.company, pick.score));
                });
                design::hint(ui, pick.reasons.join(" · "));
                ui.horizontal_wrapped(|ui| {
                    for (label, code) in [
                        ("Ignorieren", "Ignoriert"),
                        ("Merken", "Merkliste"),
                        ("Bewerbung vorbereiten", "draft"),
                    ] {
                        if search_page::quiet_button(ui, label).clicked() {
                            action = Some(code);
                        }
                    }
                });
            });
            if let Some(action) = action {
                match action {
                    "draft" => self.prepare_pair(&key)?,
                    "open" => self.select(Some(key)),
                    status => self.decide(&key, status)?,
                }
                return Ok(true);
            }
        }
        let mut dismiss = None;
        if let Some(mail) = &plan.mailbox {
            for (i, note) in mail.messages.iter().take(5).enumerate() {
                ui.separator();
                ui.label(format!("{} · {}", note.category, note.subject));
                if let Some(k) = &note.key
                    && let Some(entry) = self.w.entries.get(k)
                {
                    if design::link(
                        ui,
                        &format!(
                            "Zuordnung prüfen · {} bei {}",
                            entry.job.title, entry.job.company
                        ),
                    )
                    .clicked()
                    {
                        let key = k.clone();
                        self.select(Some(key));
                        return Ok(true);
                    }
                } else if note.leads.is_empty() {
                    design::hint(
                        ui,
                        "Keine eindeutige Zuordnung. Bitte im Mailprogramm prüfen.",
                    );
                }
                for job in &note.leads {
                    if design::link(ui, &format!("Hinweis übernehmen · {}", job.title))
                        .on_hover_text(&job.url)
                        .clicked()
                    {
                        let e = Entry {
                            job: job.clone(),
                            status: "Neu".into(),
                            ..Default::default()
                        };
                        if let Some((key, e)) = details::capture::outside(
                            &self.w.profile,
                            |k| self.w.entries.contains_key(k),
                            e,
                        ) {
                            self.db.add_entries(self.id, &[(key.clone(), e.clone())])?;
                            self.w.capture(key.clone(), e);
                            self.select(Some(key));
                        } else {
                            self.status = "Hinweis schon vorhanden.".into();
                        }
                        return Ok(true);
                    }
                }
                if search_page::quiet_button(ui, "Erledigt").clicked() {
                    dismiss = Some(i);
                }
            }
        }
        if let Some(i) = dismiss {
            let id = self.id;
            self.configure(|config| {
                config
                    .profiles
                    .get_mut(&id)
                    .unwrap()
                    .mailbox
                    .as_mut()
                    .unwrap()
                    .messages
                    .remove(i);
            })?;
        }
        Ok(false)
    }

    pub(super) fn prepare_pair(&mut self, key: &str) -> Result<()> {
        let mut entry = self.w.entries[key].clone();
        (entry.letter, entry.draft) = advisor::prepare(&self.w.profile, &entry)?;
        self.db.save_entry(self.id, key, &entry)?;
        self.w.entries.insert(key.to_owned(), entry);
        self.select(Some(key.into()));
        self.detail.request = Some(details::Section::Letter);
        self.saved("Anschreiben und Lebenslauf vorbereitet. Bitte beide Texte prüfen.");
        Ok(())
    }
}
