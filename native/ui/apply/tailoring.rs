//! A single AI request is bound to the displayed inputs. A proposal is
//! temporary until the user chooses the changes and accepts the edited text.
use super::*;

pub(super) struct Panel {
    source: Arc<SourceText>,
    phase: Phase,
    focus: bool,
}

struct SourceText {
    profile: i64,
    key: String,
    job: Job,
    board: Option<Source>,
    cv: String,
    original: Option<Attachment>,
    contact: Contact,
    draft: String,
    model: String,
    glimmer: Option<ai::Glimmer>,
}

enum Phase {
    Ask {
        allow: bool,
        enter_key: bool,
    },
    Waiting,
    Suggest {
        proposal: ai::Proposal,
        include: Vec<bool>,
    },
    Edit {
        text: String,
        replace: bool,
    },
}

impl SourceText {
    fn new(app: &App, key: &str) -> Self {
        let p = &app.w.profile;
        let e = &app.w.entries[key];
        Self {
            profile: app.id,
            key: key.to_owned(),
            job: e.job.clone(),
            board: e.board.clone(),
            cv: p.cv.clone(),
            original: p.cv_file.clone(),
            contact: p.contact.clone(),
            draft: e.draft.clone(),
            model: app.model.clone(),
            glimmer: app.glimmer.clone(),
        }
    }

    fn current(&self, app: &App) -> bool {
        let p = &app.w.profile;
        self.profile == app.id
            && app.selected.as_deref() == Some(&self.key)
            && p.cv == self.cv
            && p.cv_file == self.original
            && p.contact == self.contact
            && self.model == app.model
            && self.glimmer == app.glimmer
            && app.w.entries.get(&self.key).is_some_and(|e| {
                e.job == self.job && e.board == self.board && e.draft == self.draft
            })
    }
}

impl Panel {
    fn send(&mut self, app: &mut App) -> Result<()> {
        app.task_free()?;
        ensure!(
            matches!(self.phase, Phase::Ask { allow: true, .. })
                && self.source.current(app)
                && self.source.job.has_description()
                && app.ai_ready()
                && app.ai_running.upgrade().is_none(),
            "Für den Vorschlag bitte die aktuelle Stelle und die Freigabe prüfen."
        );
        let provider = app.ai_provider();
        let source = self.source.clone();
        self.phase = Phase::Waiting;
        app.include_cv = false;
        #[cfg(test)]
        let endpoint = app.tailor_endpoint.clone();
        app.launch_ai("Erstelle Lebenslaufvorschläge …", move |cancel| {
            let job = source.job.with_employer(source.board.as_ref()).text();
            let result = provider.tailor(
                &job,
                &source.cv,
                cancel,
                #[cfg(test)]
                &endpoint,
            );
            Event::Done(Box::new(move |app| app.tailoring_reply(&source, result)))
        });
        Ok(())
    }

    /// Keep a failed save recoverable. Neither the old draft nor its approval
    /// should change in memory if the transaction fails.
    fn adopt(&self, app: &mut App, text: &str, replace: bool) -> Result<()> {
        ensure!(
            self.source.current(app),
            "Die Ausgangsdaten haben sich geändert."
        );
        ensure!(
            !text.trim().is_empty() && (self.source.draft.is_empty() || replace),
            "Bitte den Vorschlag und den bisherigen Entwurf prüfen."
        );
        let key = &self.source.key;
        let mut next = app.w.entries[key].clone();
        next.draft = text.to_owned();
        app.db.save_entry(app.id, key, &next).map_err(|_| anyhow!(
            "Der Entwurf konnte nicht gespeichert werden. Die Vorschau ist noch hier. Speicherplatz und Schreibrechte prüfen."))?;
        app.w.entries.insert(key.clone(), next);
        app.unsaved.remove(key);
        app.approved = false;
        app.include_cv = false;
        app.apply.original = false;
        app.apply.review = None;
        app.apply.revoke_mail();
        app.assist.invalidate();
        app.forget_editors = true;
        app.detail.request = Some(Section::Draft);
        app.saved("Stellenentwurf gespeichert. Bitte neue Angaben prüfen. Der Lebenslauf im Profil bleibt unverändert.");
        Ok(())
    }

    /// Returns true only for an explicit close or a successful save.
    fn draw(&mut self, app: &mut App, ui: &mut Ui, initial: bool) -> Result<bool> {
        match &mut self.phase {
            Phase::Ask { allow, enter_key } => {
                design::section(ui, "Lebenslauf für diese Stelle");
                let local = self.source.glimmer.is_some();
                if local {
                    ui.label("Glimmer verarbeitet die Stellenanzeige und den vollständigen Lebenslauf mit Kontaktdaten auf diesem Rechner.");
                    if !app.ai_ready() {
                        app.reconnect_glimmer(ui);
                    }
                } else {
                    ui.label(format!("OpenAI · {} · api.openai.com", self.source.model));
                    ui.label("Die KI erhält die Stellenanzeige und den vollständigen Lebenslauftext mit allen darin enthaltenen Kontaktdaten. Dabei entstehen Kosten.");
                }
                if self.source.job.excerpt() {
                    ui.label("Die Anzeige ist nur ein Ausschnitt. Für genauere Vorschläge zuerst den vollständigen Text ergänzen.");
                }
                design::hint(
                    ui,
                    "Dein Lebenslauf im Profil bleibt unverändert. Bleib bis zur Antwort bei dieser Stelle. Danach entscheidest du, welche Änderungen du übernimmst.",
                );
                if *enter_key {
                    design::hint(
                        ui,
                        "Der Schlüssel gilt nur für diese Sitzung. Du kannst ihn in den Einstellungen entfernen.",
                    );
                    if app.openai_key(ui) {
                        *allow = false;
                    }
                }
                let ready = app.ai_ready();
                if !ready {
                    *allow = false;
                }
                let checkbox = ui.add_enabled(
                    ready,
                    egui::Checkbox::new(
                        allow,
                        if local {
                            "Für diese Anfrage beide Texte lokal verarbeiten"
                        } else {
                            "Für diese Anfrage beide Texte an OpenAI senden"
                        },
                    ),
                );
                if ready {
                    app.apply.after_probe(&checkbox);
                    app.ai_winding_down(ui);
                } else if !local && !app.token.trim().is_empty() {
                    design::hint(ui, NO_MODEL);
                }
                let can_send =
                    ready && *allow && app.pending.is_none() && app.ai_running.upgrade().is_none();
                let (send, close) = ui
                    .horizontal_wrapped(|ui| {
                        (
                            ui.add_enabled_ui(can_send, |ui| {
                                primary(
                                    ui,
                                    if local {
                                        "Lokal anpassen"
                                    } else {
                                        "Kostenpflichtig anpassen"
                                    },
                                )
                            })
                            .inner,
                            ui.button(if local && !ready && app.pending.is_some() {
                                "Anpassung schließen"
                            } else {
                                "Abbrechen"
                            })
                            .clicked(),
                        )
                    })
                    .inner;
                if send {
                    self.send(app)?;
                }
                return Ok(close);
            }
            Phase::Waiting => {
                ui.label("Vorschläge werden erstellt. Bitte diese Stelle geöffnet lassen. Der Entwurf ist bis zur Antwort gesperrt.");
                return Ok(app.pending.is_none());
            }
            Phase::Suggest { proposal, include } => {
                if !self.source.current(app) {
                    ui.label("Die Ausgangsdaten haben sich geändert. Die Vorschläge passen möglicherweise nicht mehr.");
                    return Ok(ui.button("Vorschau verwerfen").clicked());
                }
                ui.label("Wähle die passenden Formulierungen aus. Prüfe jede Aussage, auch wenn sie plausibel klingt.");
                match proposal.omitted {
                    0 => {}
                    1 => design::hint(ui, "Ein Vorschlag wurde ausgelassen."),
                    n => design::hint(ui, format!("{n} Vorschläge wurden ausgelassen.")),
                }
                for (i, (change, selected)) in
                    proposal.changes.iter().zip(include.iter_mut()).enumerate()
                {
                    ui.separator();
                    let check = ui.checkbox(
                        selected,
                        format!("Änderung {} auswählen · Zeile {}", i + 1, change.line),
                    );
                    if initial && i == 0 {
                        check.request_focus();
                    }
                    let evidence = format!("Anzeige · „{}“", change.job_quote);
                    let context = (change.job_context != change.job_quote)
                        .then(|| format!("Im Zusammenhang · „{}“", change.job_context));
                    let before = format!("Bisher · {}", change.original.trim());
                    let label = if change.shortened {
                        "Aus dem Original gekürzt"
                    } else {
                        "Vorschlag"
                    };
                    let after = format!("{label} · {}", change.rewrite.trim());
                    ui.ctx().accesskit_node_builder(check.id, |node| {
                        let description = match &context {
                            Some(context) => format!("{evidence}\n{context}\n{before}\n{after}"),
                            None => format!("{evidence}\n{before}\n{after}"),
                        };
                        node.set_description(description);
                    });
                    design::hint(ui, evidence);
                    if let Some(context) = context {
                        design::hint(ui, context);
                    }
                    ui.label(before);
                    ui.label(design::bold(ui, after, 16.));
                }
                ui.add_space(6.);
                if ui
                    .add_enabled_ui(include.iter().any(|b| *b), |ui| {
                        primary(ui, "Vorschau bearbeiten")
                    })
                    .inner
                {
                    let text = proposal.selected(&self.source.cv, include)?;
                    self.phase = Phase::Edit {
                        text,
                        replace: false,
                    };
                    self.focus = true;
                }
            }
            Phase::Edit { text, replace } => {
                design::hint(
                    ui,
                    "Nur diese Bewerbung erhält den bearbeiteten Text. Neue Aussagen sind erst nach deiner Prüfung freigegeben.",
                );
                let current = self.source.current(app);
                if !current {
                    ui.colored_label(ui.visuals().error_fg_color,"Die Ausgangsdaten haben sich geändert. Du kannst deinen Text noch kopieren. Eine Übernahme ist für diese Fassung gesperrt.");
                }
                let name = "Bearbeitbare Vorschau · noch nicht gespeichert";
                let id = ui.make_persistent_id(("area", name));
                if initial {
                    ui.data_mut(|d| d.remove::<egui::text_edit::TextEditState>(id));
                }
                let response = text_area_output(ui, name, text, 9).response;
                if initial {
                    response.request_focus();
                }
                if response.changed() {
                    *replace = false;
                }
                if !current {
                    if ui.button("Text kopieren").clicked() {
                        ui.ctx().copy_text(text.clone());
                    }
                    return Ok(ui.button("Vorschau verwerfen").clicked());
                }
                let previous = &self.source.draft;
                if !previous.is_empty() {
                    ui.collapsing("Bisherigen Entwurf ansehen", |ui| {
                        ui.label(previous);
                    });
                    ui.checkbox(replace, "Bisherigen Stellenentwurf ersetzen");
                }
                let ready = !text.trim().is_empty() && (previous.is_empty() || *replace);
                if ui
                    .add_enabled_ui(ready, |ui| primary(ui, "Als Stellenentwurf übernehmen"))
                    .inner
                {
                    let (text, replace) = (text.clone(), *replace);
                    self.adopt(app, &text, replace)?;
                    return Ok(true);
                }
            }
        }
        Ok(ui.button("Vorschau verwerfen").clicked())
    }
}

impl State {
    /// Editing the draft now would invalidate the request already on its way.
    pub(super) fn awaits_proposal(&self) -> bool {
        self.tailoring
            .as_ref()
            .is_some_and(|p| matches!(p.phase, Phase::Waiting))
    }

    pub(in crate::ui) fn has_preview(&self) -> bool {
        self.tailoring
            .as_ref()
            .is_some_and(|p| matches!(p.phase, Phase::Suggest { .. } | Phase::Edit { .. }))
    }
}

impl App {
    pub(super) fn tailoring_panel(&mut self, ui: &mut Ui, key: &str, opened: bool) -> Result<()> {
        if opened {
            self.include_cv = false;
            self.apply.tailoring = Some(Box::new(Panel {
                source: Arc::new(SourceText::new(self, key)),
                focus: false,
                phase: Phase::Ask {
                    allow: false,
                    enter_key: self.glimmer.is_none() && self.token.trim().is_empty(),
                },
            }));
        }
        let Some(mut panel) = self.apply.tailoring.take() else {
            return Ok(());
        };
        // Until consent, a local connection can be rechecked in place.
        // Never rebind a pending request, proposal, edit or another provider.
        if let Phase::Ask { allow, .. } = &mut panel.phase
            && self.glimmer.is_some()
            && panel.source.glimmer.is_some()
            && self.glimmer != panel.source.glimmer
            && let Some(source) = Arc::get_mut(&mut panel.source)
        {
            *allow = false;
            source.glimmer.clone_from(&self.glimmer);
        }
        if !panel.source.current(self) {
            self.status =
                "Stelle, Profil oder Entwurf geändert. Bitte den Vorschlag neu anfordern.".into();
            return Ok(());
        }
        ui.separator();
        let result = ui.scope(|ui| panel.draw(self, ui, false)).inner;
        ui.separator();
        if !matches!(result, Ok(true)) {
            self.apply.tailoring = Some(panel);
        }
        result.map(|_| ())
    }

    /// Keep the proposed text in a dedicated view. While it is open no navigation,
    /// auto-saving editor or mail action can overwrite it. Re-check the binding
    /// on every redraw: a scheduled search can still refresh the posting.
    pub(in crate::ui) fn tailoring_preview(&mut self, ctx: &egui::Context) -> bool {
        if !self.apply.has_preview() {
            return false;
        }
        let mut panel = self.apply.tailoring.take().unwrap();
        let editing = matches!(panel.phase, Phase::Edit { .. });
        let initial = std::mem::take(&mut panel.focus);
        let width = ctx.screen_rect().width();
        let margin = ((width - 804.) / 2.).clamp(14., 110.);
        let result = egui::CentralPanel::default()
            .frame(
                egui::Frame::NONE
                    .fill(design::CANVAS)
                    .inner_margin(egui::Margin::symmetric(margin as i8, 14)),
            )
            .show(ctx, |ui| {
                // A failed save must be visible while the user is still at
                // the bottom of a long draft. Preserve the editor position.
                if !self.error.is_empty() {
                    let error = ui.colored_label(ui.visuals().error_fg_color, &self.error);
                    announce(&error, accesskit::Live::Assertive);
                    ui.add_space(6.);
                }
                let mut scroll = egui::ScrollArea::vertical()
                    .id_salt(("tailoring", self.id, &self.selected, editing))
                    .animated(false)
                    .drag_to_scroll(ctx.input(|i| i.any_touches()));
                if initial {
                    scroll = scroll.vertical_scroll_offset(0.);
                }
                let area = scroll.show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    let label = if editing {
                        "Lebenslauf bearbeiten"
                    } else {
                        "Vorschläge prüfen"
                    };
                    design::title(ui, label);
                    let job = panel.source.job.with_employer(panel.source.board.as_ref());
                    let title = [&job.title, &job.company, &job.location]
                        .into_iter()
                        .map(|s| s.trim())
                        .filter(|s| !s.is_empty())
                        .collect::<Vec<_>>()
                        .join(" · ");
                    ui.label(design::bold(ui, title, 17.));
                    ui.add_space(6.);
                    let out = ui
                        .push_id(
                            ("proposal", self.id, self.selected.clone(), editing),
                            |ui| design::surface(ui, |ui| panel.draw(self, ui, initial)),
                        )
                        .inner;
                    reveal_focus(ui);
                    page_keys(ui);
                    out
                });
                describe_scroll(ctx, area.id, "Lebenslaufvorschau");
                area.inner
            })
            .inner;
        if matches!(result, Ok(true)) {
            if self.detail.request != Some(Section::Draft) {
                self.detail.request = Some(Section::Documents);
                self.saved("Vorschau verworfen. Der bisherige Entwurf bleibt unverändert.");
            }
        } else {
            if let Err(err) = result {
                self.error = err.to_string();
            }
            self.apply.tailoring = Some(panel);
        }
        true
    }

    fn tailoring_reply(
        &mut self,
        source: &Arc<SourceText>,
        result: Result<ai::Proposal>,
    ) -> Result<()> {
        let current = source.current(self);
        if let Some(local) = &source.glimmer {
            self.check_glimmer_access(local, &result);
        }
        let Some(panel) = self
            .apply
            .tailoring
            .as_mut()
            .filter(|p| Arc::ptr_eq(&p.source, source) && matches!(p.phase, Phase::Waiting))
        else {
            self.status =
                "Die ursprüngliche Vorschau wurde geschlossen. Es wurde kein Entwurf geändert."
                    .into();
            return Ok(());
        };
        if !current {
            self.apply.tailoring = None;
            self.status =
                "Die Ausgangsdaten haben sich geändert. Der Entwurf bleibt unverändert.".into();
            return Ok(());
        }
        match result {
            Err(error) => {
                self.apply.tailoring = None;
                Err(error)
            }
            Ok(proposal) => {
                let include = vec![false; proposal.changes.len()];
                panel.focus = true;
                panel.phase = Phase::Suggest { proposal, include };
                self.status =
                    "Lebenslaufvorschläge liegen bei der Stelle zur Prüfung bereit.".into();
                Ok(())
            }
        }
    }
}
