//! Comparing the CV with one posting, the documents for it and preparing an interview.

use super::details::*;
use super::*;
use documents::Message;
use std::hash::{DefaultHasher, Hash, Hasher};

mod packet;
mod tailoring;

fn answer_origin(source: Option<&AnswerSource>, job: &str, cv: &str) -> String {
    let Some(source) = source else {
        return tr!(
            "Unknown provider and text version",
            "Anbieter und Textstand unbekannt"
        )
        .into();
    };
    let provider = if source.glimmer { "Glimmer" } else { "OpenAI" };
    let used = if source.used_cv() {
        tr!("With resume", "Mit Lebenslauf")
    } else {
        tr!("Without resume", "Ohne Lebenslauf")
    };
    let change = match source.changes(job, cv) {
        (true, true) => tr!(
            " · The job listing and resume have changed since then.",
            " · Stellenanzeige und Lebenslauf haben sich seitdem geändert."
        ),
        (true, false) => tr!(
            " · The job listing has changed since then.",
            " · Die Stellenanzeige hat sich seitdem geändert."
        ),
        (false, true) => tr!(
            " · The resume has changed since then.",
            " · Der Lebenslauf hat sich seitdem geändert."
        ),
        (false, false) => "",
    };
    format!("{provider} · {used}{change}")
}

const NO_MODEL: &str = "Für OpenAI fehlt das Modell. Trage es in den Einstellungen ein.";

/// Answers by posting and kind, in the order of their keys.
pub(super) type Reports = std::collections::BTreeMap<(String, bool), Report>;

/// A request may have been paid for and cannot be repeated for free. Keep
/// its answer apart from the saved one until it could be written.
pub(super) struct Report {
    text: String,
    source: Option<Box<AnswerSource>>,
}

impl Report {
    fn put(&self, e: &mut Entry, interview: bool) {
        let (text, source) = if interview {
            (&mut e.interview, &mut e.interview_source)
        } else {
            (&mut e.analysis, &mut e.analysis_source)
        };
        text.clone_from(&self.text);
        source.clone_from(&self.source);
    }
}

fn report_name(interview: bool) -> &'static str {
    if interview {
        tr!("Interview prep", "Gesprächsvorbereitung")
    } else {
        tr!("Job analysis", "Stellenanalyse")
    }
}

/// Use only the posting visible in the application, never internal source
/// identifiers, private notes, live profile data or the mail alert sender.
fn copy_heading(job: &Job, interview: bool) -> String {
    let mut parts = vec![report_name(interview).to_owned()];
    for field in [&job.title, &job.company, &job.location] {
        let label = field.split_whitespace().collect::<Vec<_>>().join(" ");
        if !label.is_empty() && label.chars().count() <= 150 && !ai::private_excerpt(&label) {
            parts.push(label);
        }
    }
    parts.join(" · ")
}

/// Only text belonging to this posting can be resumed. A profile PDF or
/// a selected enclosure by itself has no editor in the application.
pub(super) fn draft_section(e: &Entry) -> Option<Section> {
    if !e.draft.trim().is_empty() {
        Some(Section::Draft)
    } else if !e.letter.trim().is_empty() {
        Some(Section::Letter)
    } else if e.mail_draft.as_ref().is_some_and(|mail| {
        [&mail.to, &mail.subject, &mail.body]
            .iter()
            .any(|s| !s.trim().is_empty())
    }) {
        Some(Section::Mail)
    } else {
        None
    }
}

/// Inputs of the application section that are not saved with the entry.
#[derive(Default)]
pub(super) struct State {
    /// Belongs to the resume page, which has no field of its own in `App`.
    pub(super) resume: resume::State,
    /// Consumed after the normal keyboard focus scroll in this same pass.
    pub(super) draft_scroll: Option<egui::Rect>,
    /// Only transfer keyboard focus if the user has not moved away while waiting.
    pub(super) glimmer_focus: Option<egui::Id>,
    /// Open a newly saved report once, without moving keyboard focus.
    reveal_report: Option<&'static str>,
    /// Profile and entry the rest belongs to.
    owner: (i64, String),
    /// Use the original PDF although there is a draft.
    original: bool,
    /// Separate permission for preparing a packet without its unfinished message.
    defer_mail: bool,
    pub(super) saved_mail: Option<PathBuf>,
    mail_proof: Option<MailProof>,
    discard_mail: bool,
    /// An empty address is permitted in an unsent local draft.
    approved_to: Option<String>,
    review: Option<(u64, Review)>,
    /// Reused for every posting and keystroke while the CV stays the same.
    pub(super) facts: Option<documents::CvFacts>,
    tailoring: Option<Box<tailoring::Panel>>,
}

impl State {
    fn draft_area(
        &mut self,
        ui: &mut Ui,
        name: &str,
        value: &mut String,
        rows: usize,
        resume: bool,
    ) -> bool {
        let start = ui.cursor().top();
        let out = text_area_output(ui, name, value, rows);
        if resume {
            // Focus after rendering so Enter on the shortcut cannot edit the text.
            // Match TextEdit's saved selection or its initial cursor at the end.
            out.response.request_focus();
            let cursor = out
                .state
                .cursor
                .range(&out.galley)
                .map_or_else(|| out.galley.end(), |range| range.primary);
            let mut target = out
                .galley
                .pos_from_cursor(&cursor)
                .translate(out.galley_pos.to_vec2());
            target.min.y = start;
            self.draft_scroll = Some(target);
        }
        out.response.changed()
    }

    fn after_probe(&mut self, response: &egui::Response) {
        if let Some(from) = self.glimmer_focus.take()
            && response
                .ctx
                .memory(|m| m.focused().is_none_or(|id| id == from))
        {
            response.request_focus();
            response.scroll_to_me(Some(egui::Align::Center));
        }
    }

    pub(super) fn leave_entry(&mut self) {
        self.glimmer_focus = None;
        self.reveal_report = None;
        self.tailoring = None;
        self.reset_mail();
    }

    fn reset_mail(&mut self) {
        self.defer_mail = false;
        self.revoke_mail();
    }

    fn revoke_mail(&mut self) {
        self.discard_mail = false;
        self.saved_mail = None;
        self.mail_proof = None;
        self.approved_to = None;
    }
}

/// In-memory link between one approved export and its immutable archive copy.
struct MailProof {
    path: PathBuf,
    file: Attachment,
    draft: MailDraft,
    bundle: MailBundle,
}

#[derive(PartialEq)]
struct MailBundle {
    review: u64,
    job: Job,
    board: Option<Source>,
    original: Option<Attachment>,
    documents: Vec<Attachment>,
}

const REPORT_UNSAVED: &str = "Die neue Antwort konnte nicht gespeichert werden. Sie steht bei der Stelle bereit, die bisherige Fassung bleibt erhalten. Bitte freien Speicher und Schreibrechte prüfen und erneut speichern.";

const WRONG_PERSON: &str = "Anrede oder Anschrift passt nicht zum Empfänger. Bitte den Kontakt in Anschreiben und E-Mail prüfen und den Namen anpassen oder neutral formulieren.";

/// Hints computed from the texts, kept until one of them changes.
struct Review {
    evidence: documents::Evidence,
    unsupported: Vec<char>,
    requirements: Vec<(&'static str, String)>,
    questions: Vec<String>,
}

impl Review {
    fn new(
        e: &Entry,
        p: &Profile,
        today: chrono::NaiveDate,
        original: bool,
        defer_mail: bool,
        facts: &mut Option<documents::CvFacts>,
    ) -> Self {
        let posting = e.job.with_employer(e.board.as_ref());
        let job = posting.text();
        let draft = if original { "" } else { &e.draft };
        let texts = format!("{}\n\n{draft}", e.letter);
        let message = e.mail_draft.as_ref().filter(|_| !defer_mail);
        let mut evidence = documents::evidence_for(e, p, today, draft, message, facts);
        for statement in &mut evidence.statements {
            compact_notes(&mut statement.notes);
        }
        Self {
            evidence,
            unsupported: documents::unsupported(&texts),
            requirements: documents::requirements(&job),
            questions: documents::questions_for(&posting, &p.cv, &p.confirmed, facts),
        }
    }
    fn ready(&self) -> bool {
        self.evidence.open.is_empty()
            && self
                .evidence
                .statements
                .iter()
                .flat_map(|s| &s.confirmations)
                .all(|(_, ok)| *ok)
    }

    /// Research stays on this device. Read it live so even a saved AI answer uses current sources.
    fn preparation(&self, ui: &mut Ui, research: &[Reference]) {
        for question in &self.questions {
            design::paragraph(ui, format!("• {question}"));
        }
        let mut copy = self.questions.join("\n");
        let mut sources = research
            .iter()
            .filter(|r| web_url(&r.url).is_some())
            .peekable();
        if sources.peek().is_some() {
            let title = tr!(
                "Company research · unverified results",
                "Firmenrecherche · ungeprüfte Suchtreffer"
            );
            ui.strong(title);
            copy.push_str(&format!("\n\n{title}"));
            for source in sources {
                let name = if source.title.trim().is_empty() {
                    &source.url
                } else {
                    &source.title
                };
                design::external(ui, name, &source.url);
                design::explanation(ui, &source.snippet);
                copy.push_str(&format!("\n• {name} · {}\n{}", source.snippet, source.url));
            }
            let question = tr!(
                "Which warnings apply to this job? Check the source and ask the company.",
                "Welche dieser Hinweise betreffen die Stelle? Prüfe die Quelle und frage beim Unternehmen nach."
            );
            ui.label(question);
            copy.push_str(&format!("\n{question}"));
        }
        if ui
            .button(tr!("Copy questions", "Fragen kopieren"))
            .clicked()
        {
            ui.ctx().copy_text(copy);
        }
    }
}

/// One citation per source and sentence. Keep separate source types (e.g.
/// confirmed vs. unconfirmed skills) and never merge the confirmation controls.
fn compact_notes(notes: &mut Vec<String>) {
    if notes.len() < 2 {
        return;
    }
    let mut groups = std::collections::HashMap::<String, (usize, bool)>::new();
    for note in std::mem::take(notes) {
        if let Some((term, source)) = note.split_once(" · ")
            && source.contains('„')
            && source.ends_with('“')
        {
            if let Some((index, repeated)) = groups.get_mut(source) {
                let grouped = &mut notes[*index];
                grouped.push_str(if *repeated {
                    ", "
                } else {
                    tr!("\nSame source for ", "\nGleiche Fundstelle für ")
                });
                grouped.push_str(term);
                *repeated = true;
                continue;
            }
            groups.insert(source.to_owned(), (notes.len(), false));
        }
        notes.push(note);
    }
}

/// What an export button does.
pub(super) enum Export {
    Draft(&'static str),
    Letter(&'static str),
    Bundle,
    Mail,
}

impl Export {
    fn extension(&self) -> &'static str {
        match self {
            Self::Bundle | Self::Draft("PDF") | Self::Letter("PDF") => "pdf",
            Self::Draft("Word") | Self::Letter("Word") => "docx",
            Self::Draft("Markdown") => "md",
            Self::Mail => "eml",
            Self::Draft(_) | Self::Letter(_) => "txt",
        }
    }
}

fn warning(ui: &mut Ui, title: &str, items: &[String]) {
    if !items.is_empty() {
        ui.colored_label(
            ui.visuals().error_fg_color,
            format!("{title}: {}", items.join(" · ")),
        );
    }
}

impl App {
    pub(super) fn application(
        &mut self,
        ui: &mut Ui,
        key: &str,
        request: Option<details::Section>,
    ) -> Result<()> {
        if self.apply.owner.0 != self.id || self.apply.owner.1 != key {
            self.apply = State {
                owner: (self.id, key.into()),
                facts: self.apply.facts.take(),
                ..Default::default()
            };
        }
        if let Some(from) = self.apply.glimmer_focus
            && (ui.memory(|m| m.focused().is_some_and(|id| id != from))
                || ui.input(|i| {
                    i.pointer.any_pressed()
                        || i.key_pressed(Key::Tab)
                        || i.key_pressed(Key::PageUp)
                        || i.key_pressed(Key::PageDown)
                        || i.raw_scroll_delta != egui::Vec2::ZERO
                })
                || self.pending.is_none() && !self.glimmer_probe)
        {
            self.apply.glimmer_focus = None;
        }
        design::surface(ui, |ui| {
            Section::Documents.show(ui, request, |ui| self.compare(ui, key, request))?;
            if self.selected.is_none() {
                return Ok(());
            }
            self.letter(ui, key, request)?;
            self.refresh_review(key);
            self.checklist(ui, key)?;
            self.analysis(ui, key)?;
            self.interview(ui, key)
        })?;
        if self.selected.is_none() {
            return Ok(());
        }
        let e = &self.w.entries[key];
        let draft = !e.draft.trim().is_empty();
        if !self.has_documents(e) {
            self.approved = false;
            self.apply.approved_to = None;
            self.apply.saved_mail = None;
            self.apply.mail_proof = None;
            if e.mail_draft.is_some() {
                return design::surface(ui, |ui| {
                    Section::Review.show(ui, request, |ui| {
                        design::section(ui, tr!("Email draft", "E-Mail-Entwurf"));
                        if self.w.profile.cv_file.is_some() {
                            self.missing_cv(ui);
                        }
                        design::explanation(ui, tr!("Your draft stays here. To save an email file, add a resume or cover letter above and review the PDF packet. JobFINDER does not send email.", "Der Entwurf bleibt hier gespeichert. Für eine E-Mail-Datei fehlt die PDF-Mappe. Ergänze oben einen Lebenslauf oder ein Anschreiben und prüfe die Unterlagen. JobFINDER versendet keine E-Mail."));
                        self.mail_editor(ui, key, false, request)
                    })
                });
            }
            if self.w.profile.cv_file.is_some() {
                self.missing_cv(ui);
            }
            return Ok(());
        }
        design::surface(ui, |ui| {
            Section::Review.show(ui, request, |ui| {
                self.review_outputs(ui, key, draft, request)
            })
        })
    }

    /// Enclosures and a saved message alone do not make an application packet.
    pub(super) fn has_documents(&self, e: &Entry) -> bool {
        !e.draft.trim().is_empty() || !e.letter.trim().is_empty() || self.original_pdf().is_some()
    }

    fn review_outputs(
        &mut self,
        ui: &mut Ui,
        key: &str,
        draft: bool,
        request: Option<Section>,
    ) -> Result<()> {
        design::section(ui, tr!("Review and export", "Prüfen und ausgeben"));
        let jump = request == Some(Section::Review);
        let mut changed = false;
        if draft && self.original_pdf().is_some() {
            changed |= ui
                .checkbox(
                    &mut self.apply.original,
                    tr!(
                        "Use original PDF instead of draft in packet",
                        "In der Mappe das Original-PDF statt des Entwurfs verwenden"
                    ),
                )
                .changed();
        }
        if self.w.entries[key].mail_draft.is_some() {
            changed |= ui
                .checkbox(
                    &mut self.apply.defer_mail,
                    tr!(
                        "Review email later · Skip draft for now",
                        "E-Mail später prüfen · Entwurf vorerst auslassen"
                    ),
                )
                .changed();
        }
        if changed {
            self.assist.invalidate();
            self.refresh_review(key);
        }
        let ready = self.text_hints(ui, jump);
        self.packet_summary(ui, &self.w.entries[key]);
        if ready {
            // egui resolves pointer targets using the previous frame. A click
            // on a disappearing control must never become consent, and consent
            // is tied to the exact draft, destination and selected documents.
            let entry = &self.w.entries[key];
            let to = documents::recipient(entry);
            let revision = self.apply.review.as_ref().map(|(revision, _)| *revision);
            let mail_to = entry.mail_draft.as_ref().map(|mail| &mail.to);
            let approval = ui
                .push_id(
                    ("approve packet", revision, to, mail_to, &entry.documents),
                    |ui| {
                        ui.checkbox(
                            &mut self.approved,
                            tr!("I reviewed the documents and their claims for this job.", "Ich habe die Unterlagen und ihre Aussagen für diese Stelle geprüft."),
                        )
                    },
                )
                .inner;
            if jump {
                approval.request_focus();
            }
            if approval.changed() {
                self.apply.approved_to = (self.approved && !to.is_empty()).then(|| to.to_owned());
            }
        } else {
            self.approved = false;
        }
        // Preparing an optional message is independent of permission to export.
        if self.approved
            && let Some(export) = self.outputs(ui, key)
        {
            self.export(key, export)?;
        }
        self.mail_editor(ui, key, true, request)
    }

    /// Every analysis needs a click. Consent to include the CV expires after one request.
    fn analysis(&mut self, ui: &mut Ui, key: &str) -> Result<()> {
        let mut task = None;
        let local = self.glimmer.is_some();
        let ready = self.ai_ready();
        let show_provider = if local {
            ready || self.apply.tailoring.is_none()
        } else {
            !self.token.trim().is_empty()
        };
        let job = &self.w.entries[key].job;
        if job.mail_notice() || (job.source == "Jobalarm" && !job.has_description()) {
            self.include_cv = false;
            ui.separator();
            ui.label(tr!("This alert has no description. To use AI, add the full listing with the same link under “Add job”.", "Der Jobalarm enthält keinen Anzeigentext. Ergänze unter „Stelle erfassen“ die vollständige Anzeige mit demselben Link, um die KI zu nutzen."));
        } else if show_provider {
            ui.separator();
            if local {
                design::section(
                    ui,
                    tr!("Glimmer · On this computer", "Glimmer · Auf diesem Rechner"),
                );
                if ready {
                    ui.label(tr!("Glimmer receives the listing. The report and selected quotes are saved with this job.", "Glimmer erhält die Anzeige. Der Bericht mit den ausgewählten Zitaten wird bei dieser Stelle gespeichert."));
                } else {
                    self.reconnect_glimmer(ui);
                }
            } else {
                design::section(
                    ui,
                    tr!("Single analysis · OpenAI", "Einzelanalyse · OpenAI"),
                );
                ui.label(tr!("Sends the listing to api.openai.com. The unverified assessment is saved with this job.", "Sendet die Stellenanzeige an api.openai.com. Die Antwort ist eine ungeprüfte Einschätzung und wird bei dieser Stelle gespeichert."));
                ui.small(tr!("Confirmations and company research stay local. Use “Prepare for interview” below without sending a request.", "Bestätigungen und Firmenrecherche bleiben lokal. Ohne Anfrage kannst du unten „Gespräch vorbereiten“ verwenden."));
            }
            if !ready && !local {
                design::hint(ui, crate::language::label(NO_MODEL));
            }
            if ready {
                self.ai_winding_down(ui);
                let free = self.pending.is_none() && self.ai_running.upgrade().is_none();
                if !self.w.profile.cv.is_empty() {
                    let consent = if local {
                        tr!(
                            "Include full resume and contact details locally",
                            "Vollständigen Lebenslauf mit Kontaktdaten lokal einbeziehen"
                        )
                    } else {
                        tr!(
                            "Also send the full resume, including contact details, to OpenAI",
                            "Auch den vollständigen CV-Text einschließlich Kontaktdaten an OpenAI senden"
                        )
                    };
                    let checkbox =
                        ui.add_enabled(free, egui::Checkbox::new(&mut self.include_cv, consent));
                    self.apply.after_probe(&checkbox);
                }
                let (analyze, interview) = if local {
                    (
                        tr!("Analyze job locally", "Stelle lokal analysieren"),
                        tr!(
                            "Prepare for interview locally",
                            "Gespräch lokal vorbereiten"
                        ),
                    )
                } else {
                    (
                        tr!("Request paid analysis", "Kostenpflichtige Analyse anfragen"),
                        tr!(
                            "Request paid interview prep",
                            "Kostenpflichtige Gesprächsvorbereitung anfragen"
                        ),
                    )
                };
                ui.horizontal_wrapped(|ui| {
                    let button = ui.add_enabled(free, egui::Button::new(analyze));
                    self.apply.after_probe(&button);
                    if button.clicked() {
                        task = Some(false);
                    }
                    if ui.add_enabled(free, egui::Button::new(interview)).clicked() {
                        task = Some(true);
                    }
                });
            }
        }
        if !self.answer.is_empty() {
            design::paragraph(ui, self.answer.as_str());
        }
        self.waiting_reports(ui, key);
        let e = &self.w.entries[key];
        let reveal = self.apply.reveal_report.take();
        let mut delete_report = None;
        let posting = e.job.with_employer(e.board.as_ref());
        let current =
            (e.analysis_source.is_some() || e.interview_source.is_some()).then(|| posting.text());
        for (title, text, source, interview) in [
            (
                tr!("Saved AI assessment", "Gespeicherte KI-Einschätzung"),
                &e.analysis,
                &e.analysis_source,
                false,
            ),
            (
                tr!(
                    "Saved AI interview prep",
                    "Gespeicherte KI-Gesprächsvorbereitung"
                ),
                &e.interview,
                &e.interview_source,
                true,
            ),
        ] {
            if text.is_empty() {
                continue;
            }
            let name = report_name(interview);
            egui::CollapsingHeader::new(title)
                .id_salt(("report", self.id, key, interview))
                .default_open(true)
                .open((reveal == Some(name)).then_some(true))
                .show(ui, |ui| {
                    let origin = answer_origin(
                        source.as_deref(),
                        current.as_deref().unwrap_or_default(),
                        &self.w.profile.cv,
                    );
                    ui.label(design::bold(ui, origin.as_str(), 17.));
                    design::explanation(ui, tr!("Unverified AI response. Separate fixed rules determine your profile match.", "Ungeprüfte KI-Antwort. Die Passung zum Profil wird unabhängig davon nach festen Regeln berechnet."));
                    design::paragraph(ui, text.as_str());
                    if interview && let Some((_, review)) = &self.apply.review {
                        ui.strong(tr!("Current local comparison · Separate from AI response", "Aktueller Abgleich vor Ort · getrennt von der KI-Antwort"));
                        review.preparation(ui, &e.research);
                    }
                    // A click intended for an old answer cannot delete a
                    // new answer that arrived while the button was down.
                    ui.push_id((key, interview, text), |ui| {
                        ui.horizontal_wrapped(|ui| {
                            if ui.button(tr_format!("Copy {name}", "{name} kopieren")).clicked() {
                                let heading = copy_heading(&posting, interview);
                                ui.ctx().copy_text(format!("{heading}\n{origin}\n{text}"));
                            }
                            if ui.button(tr_format!("Delete {name}", "{name} löschen")).clicked() {
                                delete_report = Some(interview);
                            }
                        });
                    });
                });
        }
        if let Some(interview) = delete_report {
            let mut updated = e.clone();
            if interview {
                updated.interview.clear();
                updated.interview_source = None;
            } else {
                updated.analysis.clear();
                updated.analysis_source = None;
            }
            self.db.save_entry(self.id, key, &updated).map_err(|_| anyhow!(
                tr!("Could not delete the report. The previous version is unchanged.", "Der Bericht konnte nicht gelöscht werden. Die bisherige Fassung bleibt erhalten.")
            ))?;
            self.w.entries.insert(key.to_owned(), updated);
            self.unsaved.remove(key);
            self.saved(&tr_format!(
                "{} deleted.",
                "{} gelöscht.",
                report_name(interview)
            ));
        }
        if let Some(interview) = task {
            let entry = &self.w.entries[key];
            let (provider, job, cv) = (
                self.ai_provider(),
                entry.job.with_employer(entry.board.as_ref()).text(),
                (self.include_cv && !self.w.profile.cv.is_empty())
                    .then(|| self.w.profile.cv.clone()),
            );
            self.include_cv = false;
            let (id, key) = (self.id, key.to_owned());
            let previous = if interview {
                entry.interview.clone()
            } else {
                entry.analysis.clone()
            };
            let progress = if interview {
                tr!("Preparing interview…", "Bereite das Gespräch vor …")
            } else {
                tr!("Analyzing job…", "Analysiere die Stelle …")
            };
            self.launch_ai(progress, move |cancel| {
                let task = if interview {
                    &ai::INTERVIEW
                } else {
                    &ai::ANALYSIS
                };
                let result = provider.analyze(task, &job, cv.as_deref(), cancel);
                Event::Done(Box::new(move |app| {
                    // Even a scheduled refresh can change this posting during inference.
                    let current = app.id == id
                        && app.ai_provider() == provider
                        && cv.as_ref().is_none_or(|cv| *cv == app.w.profile.cv)
                        && app.w.entries.get(&key).is_some_and(|e| {
                            e.job.with_employer(e.board.as_ref()).text() == job
                                && (if interview { &e.interview } else { &e.analysis }) == &previous
                        });
                    if let ai::Provider::Glimmer(local) = &provider {
                        app.check_glimmer_access(local, &result);
                    }
                    if !current {
                        app.status = tr!(
                            "Source data changed. Response discarded.",
                            "Die Ausgangsdaten haben sich geändert. Die Antwort wurde verworfen."
                        )
                        .into();
                        return Ok(());
                    }
                    app.keep_answer(id, &key, interview, cv.is_some(), result?)
                }))
            });
        }
        Ok(())
    }

    pub(super) fn keep_answer(
        &mut self,
        id: i64,
        key: &str,
        interview: bool,
        used_cv: bool,
        text: String,
    ) -> Result<()> {
        let Some(mut e) = self.w.entries.get(key).filter(|_| self.id == id).cloned() else {
            return Ok(());
        };
        let source = Some(Box::new(AnswerSource::new(
            self.glimmer.is_some(),
            &e.job.with_employer(e.board.as_ref()).text(),
            used_cv.then_some(self.w.profile.cv.as_str()),
        )));
        let report = Report {
            text: tr_format!("As of {}\n{text}", "Stand {}\n{text}", now()),
            source,
        };
        report.put(&mut e, interview);
        let slot = (key.to_owned(), interview);
        if self.db.save_entry(self.id, key, &e).is_err() {
            self.unsaved_reports.insert(slot, report);
            self.close_unsaved = false;
            return Err(anyhow!(crate::language::label(REPORT_UNSAVED)));
        }
        self.unsaved_reports.remove(&slot);
        let name = report_name(interview);
        if self.selected.as_deref() == Some(key) {
            self.apply.reveal_report = Some(name);
            self.status = tr_format!("{name} saved.", "{name} gespeichert.");
        } else {
            self.status = tr_format!(
                "Result available on the job · {}",
                "Ergebnis liegt bei der Stelle bereit · {}",
                copy_heading(&e.job.with_employer(e.board.as_ref()), interview)
            );
        }
        self.w.entries.insert(key.to_owned(), e);
        self.unsaved.remove(key);
        Ok(())
    }

    /// Repeat the save of answers that arrived while the disk was unavailable.
    pub(super) fn save_reports(&mut self) -> Result<()> {
        while let Some(((key, interview), report)) = self.unsaved_reports.first_key_value() {
            let key = key.clone();
            if let Some(mut e) = self.w.entries.get(&key).cloned() {
                report.put(&mut e, *interview);
                if self.db.save_entry(self.id, &key, &e).is_err() {
                    self.close_unsaved = false;
                    return Err(anyhow!(crate::language::label(REPORT_UNSAVED)));
                }
                self.w.entries.insert(key.clone(), e);
                self.unsaved.remove(&key);
            }
            self.unsaved_reports.pop_first();
        }
        Ok(())
    }

    /// The answer stays readable while it cannot be saved.
    fn waiting_reports(&mut self, ui: &mut Ui, key: &str) {
        let mut discard = None;
        for interview in [false, true] {
            let slot = (key.to_owned(), interview);
            let Some(report) = self.unsaved_reports.get(&slot) else {
                continue;
            };
            let name = report_name(interview);
            ui.scope(|ui| {
                let title = tr_format!("New {name} · unsaved", "Neue {name} · noch nicht gespeichert");
                design::badge(ui, title, design::Tone::Warning);
                design::explanation(ui, tr!("Unverified AI response. “Save again” replaces the previous version.", "Ungeprüfte KI-Antwort. Mit „Erneut speichern“ ersetzt sie die bisherige Fassung."));
                design::paragraph(ui, report.text.as_str());
                ui.push_id(("waiting", key, interview, &report.text), |ui| {
                    ui.horizontal_wrapped(|ui| {
                        if ui.button(tr_format!("Copy new {name}", "Neue {name} kopieren")).clicked() {
                            ui.ctx().copy_text(report.text.clone());
                        }
                        if ui.button(tr_format!("Discard new {name}", "Neue {name} verwerfen")).clicked() {
                            discard = Some(slot);
                        }
                    });
                });
            });
        }
        if let Some(slot) = discard {
            self.unsaved_reports.remove(&slot);
            self.saved(tr!(
                "New AI response discarded. Previous version kept.",
                "Neue KI-Antwort verworfen. Die bisherige Fassung bleibt erhalten."
            ));
        }
    }

    fn compare(&mut self, ui: &mut Ui, key: &str, request: Option<Section>) -> Result<()> {
        design::section(ui, tr!("Compare resume", "Lebenslauf abgleichen"));
        if self.w.profile.cv.is_empty() {
            self.apply.tailoring = None;
            if primary(ui, tr!("Import resume", "Lebenslauf importieren")) {
                self.resume_from_posting(key);
                return Ok(());
            }
            design::hint(
                ui,
                tr!(
                    "You can also write a draft here. Confirm individual claims missing from your resume before export.",
                    "Du kannst auch hier einen Entwurf schreiben. Angaben ohne Beleg im Lebenslauf bestätigst du vor der Ausgabe einzeln."
                ),
            );
            return self.draft_editor(ui, key, false, request);
        }
        let mut copied = false;
        let mut opened = false;
        let locked = self.apply.awaits_proposal();
        ui.horizontal_wrapped(|ui| {
            if self.w.entries[key].draft.is_empty()
                && ui
                    .add_enabled_ui(!locked, |ui| {
                        primary(
                            ui,
                            tr!(
                                "Use full resume as draft",
                                "Vollständigen CV als Entwurf übernehmen"
                            ),
                        )
                    })
                    .inner
            {
                copied = true;
            }
            if self.w.entries[key].job.has_description() && self.apply.tailoring.is_none() {
                opened = ui
                    .button(tr!("Tailor resume with AI", "Lebenslauf mit KI anpassen"))
                    .clicked();
            }
        });
        if !self.w.entries[key].job.has_description() && !self.w.entries[key].job.mail_notice() {
            design::hint(
                ui,
                tr!(
                    "AI suggestions need a job description. Add a job with its full text.",
                    "Für einen KI-Vorschlag fehlt der Anzeigentext. Du kannst eine Stelle mit ihrem vollständigen Text erfassen."
                ),
            );
        }
        if copied {
            self.w
                .entries
                .get_mut(key)
                .unwrap()
                .draft
                .clone_from(&self.w.profile.cv);
            self.approved = false;
            self.save(key)?;
        }
        self.tailoring_panel(ui, key, opened)?;
        let locked = self.apply.awaits_proposal();
        let mut edit = false;
        let e = self.w.entries.get_mut(key).unwrap();
        let cv = &self.w.profile.cv;
        let comparison = self
            .comparison
            .get_or_insert_with(|| cv::comparison(cv, &e.job.text()));
        for (label, skills) in [
            (
                tr!("Your resume details", "Eigene Angaben im Lebenslauf"),
                &comparison.matched,
            ),
            (
                tr!(
                    "Mentioned but unverified as your skill",
                    "Erwähnt, aber nicht als eigene Kenntnis belegt"
                ),
                &comparison.mentioned,
            ),
            (
                tr!(
                    "Conflicting details in resume",
                    "Widersprüchliche Angaben im Lebenslauf"
                ),
                &comparison.conflicting,
            ),
            (
                tr!("Missing from resume", "Im Lebenslauf nicht erkannt"),
                &comparison.missing,
            ),
        ] {
            if !skills.is_empty() {
                ui.horizontal_wrapped(|ui| {
                    ui.label(design::bold(ui, label, 17.));
                    ui.label(skills.join(", "));
                });
            }
        }
        design::hint(
            ui,
            tr!(
                "Imported resume text is already confirmed. Skills for search are selected separately.",
                "Übernommener Lebenslauftext ist bereits bestätigt. Die Auswahl für die Stellensuche bleibt unabhängig davon."
            ),
        );
        if !comparison.evidence.is_empty() {
            ui.collapsing(
                tr!(
                    "Select supporting excerpts for the draft",
                    "Belegte Passagen für den Entwurf auswählen"
                ),
                |ui| {
                    for passage in &comparison.evidence {
                        if !cv.contains(passage) {
                            continue;
                        }
                        ui.label(passage);
                        if !e.draft.contains(passage)
                            && ui
                                .add_enabled(
                                    !locked,
                                    egui::Button::new(tr!("Use excerpt", "Passage übernehmen"))
                                        .small(),
                                )
                                .clicked()
                        {
                            if !e.draft.is_empty() {
                                e.draft.push_str("\n\n");
                            }
                            e.draft.push_str(passage);
                            edit = true;
                        }
                    }
                },
            );
        }
        self.draft_editor(ui, key, edit, request)
    }

    fn draft_editor(
        &mut self,
        ui: &mut Ui,
        key: &str,
        mut edit: bool,
        request: Option<Section>,
    ) -> Result<()> {
        let e = self.w.entries.get_mut(key).unwrap();
        let locked = self.apply.awaits_proposal();
        edit |= ui
            .add_enabled_ui(!locked, |ui| {
                self.apply.draft_area(
                    ui,
                    tr!(
                        "Your draft for this job · Changes saved locally",
                        "Eigener Entwurf für diese Stelle · Änderungen werden lokal gespeichert"
                    ),
                    &mut e.draft,
                    8,
                    request == Some(Section::Draft),
                )
            })
            .inner;
        if edit {
            self.approved = false;
            self.save_typing(ui.ctx(), Some(key))?;
        }
        Ok(())
    }

    fn letter(&mut self, ui: &mut Ui, key: &str, request: Option<Section>) -> Result<()> {
        let e = self.w.entries.get_mut(key).unwrap();
        let contact = &self.w.profile.contact;
        let mut edit = false;
        egui::CollapsingHeader::new(design::bold(ui, tr!("Cover letter", "Anschreiben"), 18.))
            .default_open(!e.letter.is_empty())
            .open((request == Some(Section::Letter)).then_some(true))
            .show(ui, |ui| {
                if e.letter.trim().is_empty() {
                    design::hint(ui, tr!("The outline adds letterhead, date, subject, greeting and sign-off. Write your own message.", "Das Gerüst ergänzt Briefkopf, Datum, Betreff, Anrede und Gruß. Den persönlichen Text schreibst du selbst."));
                    if contact.last.trim().is_empty() {
                        ui.label(tr!("Name and address come from your contact details under Resume.", "Name und Adresse kommen aus den Kontaktdaten auf der Seite Lebenslauf."));
                    }
                    if ui.button(tr!("Create cover letter outline", "Gerüst für das Anschreiben anlegen")).clicked() {
                        let today = chrono::Local::now().date_naive();
                        e.letter = documents::letter(contact, e, today);
                        edit = true;
                    }
                }
                edit |= self.apply.draft_area(
                    ui,
                    tr!("Cover letter text", "Text des Anschreibens"),
                    &mut e.letter,
                    14,
                    request == Some(Section::Letter),
                );
                design::hint(ui, tr!("Use ** around text for bold in PDF and Word.", "Für Fettdruck in PDF und Word den Text mit ** markieren."));
            });
        if edit {
            self.approved = false;
            self.save_typing(ui.ctx(), Some(key))?;
        }
        Ok(())
    }

    fn review_id(&self, key: &str, today: chrono::NaiveDate) -> u64 {
        let (e, p) = (&self.w.entries[key], &self.w.profile);
        let mut hash = DefaultHasher::new();
        (&e.draft, &e.letter, today, e.initiative).hash(&mut hash);
        (self.uses_original(e), self.apply.defer_mail).hash(&mut hash);
        // The recipient controls which name is part of the unedited frame.
        e.job.details.email.hash(&mut hash);
        if !e.people.is_empty() {
            documents::recipient(e).hash(&mut hash);
        }
        // Opening the unedited template must preserve the checks already made.
        if let Some(m) = &e.mail_draft
            && (m.subject != documents::subject(e) || m.body != documents::mail_text(&p.contact, e))
        {
            (&m.subject, &m.body).hash(&mut hash);
        }
        (
            &e.job.title,
            &e.job.company,
            e.employer(),
            &e.job.description,
            &e.job.location,
        )
            .hash(&mut hash);
        (
            &e.job.details.salary,
            &e.job.details.contract,
            e.job.remote,
            e.job.work_mode.map(Mode::label),
        )
            .hash(&mut hash);
        (
            &p.cv,
            &p.confirmed,
            p.cv_file.as_ref().map(|f| f.id),
            format!("{:?}{:?}", p.contact, e.people),
        )
            .hash(&mut hash);
        hash.finish()
    }

    fn refresh_review(&mut self, key: &str) {
        let (e, p) = (&self.w.entries[key], &self.w.profile);
        let today = chrono::Local::now().date_naive();
        let hash = self.review_id(key, today);
        // The destination is separate from the factual review. Changing it
        // revokes approval without discarding confirmations about the CV.
        if self
            .apply
            .approved_to
            .as_deref()
            .is_some_and(|to| to != documents::recipient(e))
        {
            self.approved = false;
            self.apply.approved_to = None;
            self.apply.saved_mail = None;
            self.apply.mail_proof = None;
        }
        if self.apply.review.as_ref().is_none_or(|(h, _)| *h != hash) {
            self.approved = false;
            self.apply.saved_mail = None;
            self.apply.mail_proof = None;
            self.apply.approved_to = None;
            let (original, defer) = (self.uses_original(e), self.apply.defer_mail);
            let facts = &mut self.apply.facts;
            self.apply.review = Some((hash, Review::new(e, p, today, original, defer, facts)));
        }
    }

    /// Requested documents with a tick for what is ready, and the certificates to add.
    fn checklist(&mut self, ui: &mut Ui, key: &str) -> Result<()> {
        let Some((_, review)) = &self.apply.review else {
            return Ok(());
        };
        let e = self.w.entries.get_mut(key).unwrap();
        let files = &self.w.profile.documents;
        let (mut edit, mut chosen) = (false, false);
        let wanted = &review.requirements;
        let ready = wanted
            .iter()
            .filter(|(n, _)| e.ready.iter().any(|r| r == n));
        let title = if wanted.is_empty() {
            tr!(
                "Required documents and attachments",
                "Verlangte Unterlagen und Anlagen"
            )
            .to_owned()
        } else {
            tr_format!(
                "Required documents and attachments · {} of {} available",
                "Verlangte Unterlagen und Anlagen · {} von {} vorhanden",
                ready.count(),
                wanted.len()
            )
        };
        egui::CollapsingHeader::new(design::bold(ui, title, 18.))
            .id_salt("wanted")
            .show(ui, |ui| {
                if wanted.is_empty() {
                    design::hint(ui, tr!("No requirements detected. Review the listing yourself.", "Keine Anforderungen erkannt. Prüfe bitte die Anzeige selbst."));
                } else {
                    ui.label(design::bold(ui, tr!("Listing checklist", "Prüfliste zur Anzeige"), 17.));
                    design::hint(ui, tr!("Mark what you have prepared. This does not attach files.", "Markiere, was du vorbereitet hast. Die Häkchen fügen keine Dateien hinzu."));
                }
                for (name, quote) in wanted {
                    let mut have = e.ready.iter().any(|r| r == name);
                    if ui.checkbox(&mut have, crate::language::label(name)).changed() {
                        if have {
                            e.ready.push(name.to_string());
                        } else {
                            e.ready.retain(|r| r != name);
                        }
                        edit = true;
                    }
                    design::hint(ui, format!("„{quote}“"));
                }
                ui.separator();
                if files.is_empty() {
                    design::hint(ui, tr!("Add certificates and other PDF files under Resume.", "Zeugnisse und weitere PDF-Dateien kannst du auf der Seite Lebenslauf hinzufügen."));
                } else {
                    ui.label(design::bold(ui, tr!("Attachments for this application", "Anlagen für diese Bewerbung"), 17.));
                    design::hint(ui, tr!("Selected files appear in this order at the end of the PDF packet.", "Ausgewählte Dateien stehen in dieser Reihenfolge am Ende der PDF-Mappe."));
                }
                for file in files {
                    let mut active = e.documents.contains(&file.id);
                    let label = format!("{} · {}", file.name, documents::size(file.bytes as usize));
                    if ui.checkbox(&mut active, label).changed() {
                        if active {
                            e.documents.push(file.id);
                        } else {
                            e.documents.retain(|id| *id != file.id);
                        }
                        chosen = true;
                    }
                }
            });
        if chosen {
            self.apply.saved_mail = None;
            self.apply.mail_proof = None;
            self.approved = false;
        }
        if edit || chosen {
            self.save(key)?;
        }
        Ok(())
    }

    fn interview(&mut self, ui: &mut Ui, key: &str) -> Result<()> {
        let Some((_, review)) = &self.apply.review else {
            return Ok(());
        };
        egui::CollapsingHeader::new(design::bold(ui, tr!("Prepare for interview", "Gespräch vorbereiten"), 18.))
            .default_open(self.w.entries[key].status == "Gespräch")
            .show(ui, |ui| {
                ui.label(tr!("Questions based on the listing, confirmed skills and resume. Runs on this device.", "Fragen aus Anzeige, bestätigten Kenntnissen und Lebenslauf. Die Vorbereitung läuft auf diesem Gerät."));
                review.preparation(ui, &self.w.entries[key].research);
            });
        Ok(())
    }

    fn text_hints(&mut self, ui: &mut Ui, mut focus_pending: bool) -> bool {
        let Some((revision, review)) = &mut self.apply.review else {
            return false;
        };
        let evidence = &mut review.evidence;
        warning(
            ui,
            tr!("Unresolved placeholders", "Noch offene Platzhalter"),
            &evidence.open,
        );
        warning(
            ui,
            tr!(
                "Listed in the job, missing from your resume",
                "Nur in der Anzeige, bei dir nicht belegt"
            ),
            &evidence.posting,
        );
        warning(
            ui,
            tr!(
                "No matching resume excerpt. Please check.",
                "Keine Fundstelle im Lebenslauf, bitte prüfen"
            ),
            &evidence.missing,
        );
        warning(
            ui,
            tr!(
                "Skills in the listing missing from your resume",
                "Kenntnisse im Text, die der Lebenslauf nicht nennt"
            ),
            &evidence.skills,
        );
        if !review.unsupported.is_empty() {
            ui.colored_label(
                ui.visuals().error_fg_color,
                tr_format!("Unsupported in PDF: {}. Replace these characters or export as Word or text.", "Im PDF nicht darstellbar: {}. Bitte ersetzen, sonst nur als Word oder Text ausgeben.",
                    documents::list(&review.unsupported)
                ),
            );
        }
        if !evidence.open.is_empty() {
            ui.label(tr!(
                "Replace or remove all placeholders first.",
                "Ersetze oder entferne zuerst alle Platzhalter."
            ));
            return false;
        }
        if !evidence.statements.is_empty() {
            let pending = evidence
                .statements
                .iter()
                .flat_map(|s| &s.confirmations)
                .filter(|(_, ok)| !ok)
                .count();
            let title = match pending {
                0 => tr!("Claims and sources", "Aussagen und Fundstellen").into(),
                1 => tr!(
                    "Claims and sources · 1 to confirm",
                    "Aussagen und Fundstellen · 1 Bestätigung offen"
                )
                .into(),
                n => tr_format!(
                    "Claims and sources · {n} to confirm",
                    "Aussagen und Fundstellen · {n} Bestätigungen offen"
                ),
            };
            // Isolate the conditional hint from the IDs of all checkboxes.
            // Removing the last warning must keep the focus on that claim.
            ui.scope(|ui| {
                if pending > 0 {
                    design::badge(ui, title, design::Tone::Warning);
                    design::hint(
                        ui,
                        tr!("Check each new detail. An employer’s requirement is no proof of your experience.", "Prüfe jede neue Angabe einzeln. Eine Anforderung der Firma belegt keine eigene Erfahrung."),
                    );
                } else {
                    ui.label(design::bold(ui, title, 18.));
                }
            });
            let mut index = 0;
            for (position, statement) in evidence.statements.iter_mut().enumerate() {
                // Editing the message can replace a claim at the same position.
                ui.push_id(("claim", *revision, position), |ui| {
                    ui.spacing_mut().item_spacing.y = 4.;
                    ui.label(
                        design::bold(ui, crate::language::label(statement.document), 16.)
                            .color(ACCENT),
                    );
                    design::paragraph(ui, &statement.text);
                    for note in &statement.notes {
                        design::hint(ui, note.as_str());
                    }
                    for (label, checked) in &mut statement.confirmations {
                        index += 1;
                        let response = ui.checkbox(
                            checked,
                            tr_format!(
                                "Confirm claim {index} · {label}",
                                "Aussage {index} bestätigen · {label}"
                            ),
                        );
                        ui.ctx().accesskit_node_builder(response.id, |node| {
                            node.set_description(format!(
                                "{} · {}",
                                crate::language::label(statement.document),
                                statement.text
                            ));
                        });
                        if focus_pending && !*checked {
                            response.request_focus();
                            focus_pending = false;
                        }
                    }
                });
            }
        }
        review.ready()
    }

    pub(super) fn original_pdf(&self) -> Option<&Attachment> {
        let file = self.w.profile.cv_file.as_ref()?;
        file.name.to_lowercase().ends_with(".pdf").then_some(file)
    }

    fn uses_original(&self, e: &Entry) -> bool {
        self.original_pdf().is_some() && (self.apply.original || e.draft.trim().is_empty())
    }

    pub(super) fn selected_draft(&self, e: &Entry) -> bool {
        !self.uses_original(e) && !e.draft.trim().is_empty()
    }

    fn outputs(&self, ui: &mut Ui, key: &str) -> Option<Export> {
        let mut export = None;
        let e = &self.w.entries[key];
        let (draft, letter) = (self.selected_draft(e), !e.letter.trim().is_empty());
        if primary(
            ui,
            tr!("Application as one PDF", "Bewerbungsmappe als eine PDF"),
        ) {
            export = Some(Export::Bundle);
        }
        for (show, title, make, formats) in [
            (
                draft,
                tr!("Resume", "Lebenslauf"),
                Export::Draft as fn(&'static str) -> Export,
                &["PDF", "Word", "Markdown", "Text"][..],
            ),
            (
                letter,
                tr!("Cover letter", "Anschreiben"),
                Export::Letter,
                &["PDF", "Word", "Text"],
            ),
        ] {
            if show {
                ui.horizontal_wrapped(|ui| {
                    for format in formats {
                        if ui
                            .button(tr_format!("{title} as {format}", "{title} als {format}"))
                            .clicked()
                        {
                            export = Some(make(format));
                        }
                    }
                });
            }
        }
        export
    }

    fn mail_editor(
        &mut self,
        ui: &mut Ui,
        key: &str,
        with_documents: bool,
        request: Option<Section>,
    ) -> Result<()> {
        let e = self.w.entries.get_mut(key).unwrap();
        // An expanded section can survive both discarding a draft and erasing a CV.
        // Only a deliberate click may put a message back on the applications list.
        if e.mail_draft.is_none() {
            let title = if self.approved {
                tr!("Create email draft", "E-Mail-Entwurf anlegen")
            } else {
                tr!("Prepare email · optional", "E-Mail vorbereiten · optional")
            };
            if with_documents
                && ui
                    .push_id("prepare mail", |ui| ui.button(title))
                    .inner
                    .clicked()
            {
                e.mail_draft = Some(MailDraft {
                    to: documents::recipient(e).into(),
                    subject: documents::subject(e),
                    body: documents::mail_text(&self.w.profile.contact, e),
                });
                self.detail.request = Some(Section::Mail);
                self.refresh_review(key);
                self.save(key)?;
            }
            return Ok(());
        }

        let mut changed = false;
        let mut discard = false;
        let mut export = false;
        let mut reopen = false;
        let fields = |ui: &mut Ui| {
            let mail = e.mail_draft.as_mut().unwrap();
            if with_documents {
                design::hint(
                    ui,
                    tr!(
                        "The text stays with this job. Saving the email attaches the PDF packet.",
                        "Der Text bleibt bei dieser Stelle gespeichert. Die PDF-Mappe wird beim Speichern der E-Mail angehängt."
                    ),
                );
            }
            changed |= Section::Mail.show(ui, request, |ui| {
                field(ui, tr!("Recipient", "Empfänger"), &mut mail.to)
            });
            changed |= field(ui, tr!("Subject", "Betreff"), &mut mail.subject);
            changed |= text_area(ui, tr!("Email body", "Text der E-Mail"), &mut mail.body, 7);
            if changed {
                self.apply.discard_mail = false;
            }
            if self.apply.discard_mail {
                ui.label(tr!("Discard this email draft only? Previous versions and saved files will be kept.", "Nur diesen E-Mail-Entwurf verwerfen? Frühere Fassungen und gespeicherte Dateien bleiben erhalten."));
                ui.horizontal_wrapped(|ui| {
                    if ui.button(tr!("Keep draft", "Entwurf behalten")).clicked() {
                        self.apply.discard_mail = false;
                    }
                    discard = ui
                        .button(tr!("Discard permanently", "Endgültig verwerfen"))
                        .clicked();
                });
                return;
            }
            if ui
                .button(tr!("Discard email draft", "E-Mail-Entwurf verwerfen"))
                .clicked()
            {
                self.apply.discard_mail = true;
                return;
            }
            if self.apply.defer_mail && with_documents {
                design::hint(
                    ui,
                    tr!(
                        "Clear “Review email later” above and review the message and packet before saving.",
                        "Zum Speichern der E-Mail oben „E-Mail später prüfen“ abwählen und die Nachricht mit der Mappe prüfen."
                    ),
                );
                return;
            }
            if documents::conflicting_addressee(e) {
                ui.colored_label(
                    ui.visuals().error_fg_color,
                    crate::language::label(WRONG_PERSON),
                );
                return;
            }
            if !with_documents {
                return;
            }
            if changed || !self.approved {
                design::hint(
                    ui,
                    tr!(
                        "Review the details and confirm the documents above before saving the email as a file.",
                        "Prüfe oben die Angaben und bestätige die Unterlagen. Dann kannst du die E-Mail als Datei speichern."
                    ),
                );
                return;
            }
            if e.mail_draft.as_ref().is_some_and(|mail| {
                !mail.to.trim().is_empty() && documents::address(&mail.to).is_none()
            }) {
                return;
            }
            export = ui
                .button(tr!(
                    "Save email draft (.eml)",
                    "E-Mail-Entwurf speichern (.eml)"
                ))
                .clicked();
            if self.apply.saved_mail.is_some() {
                reopen = ui
                    .button(tr!(
                        "Open saved draft in email app",
                        "Gespeicherten Entwurf im Mailprogramm öffnen"
                    ))
                    .clicked();
                ui.small(tr!("If your email app opens the draft as read-only, select “Edit as new message” or “Forward”.", "Zeigt das Mailprogramm den Entwurf nur zum Lesen, dort „Als neue Nachricht bearbeiten“ oder „Weiterleiten“ wählen."));
            }
        };
        if with_documents {
            let response = egui::CollapsingHeader::new(design::bold(
                ui,
                tr!("Email draft", "E-Mail-Entwurf"),
                18.,
            ))
            .id_salt(("mail", self.id, key))
            .open((request == Some(Section::Mail)).then_some(true))
            .show(ui, fields);
            if response.header_response.clicked() {
                self.apply.discard_mail = false;
            }
        } else {
            ui.push_id(("mail", self.id, key), fields);
        }
        if discard {
            e.mail_draft = None;
            self.apply.reset_mail();
            self.forget_editors = true;
        }
        if changed || discard {
            self.assist.invalidate();
            self.approved = false;
            self.apply.approved_to = None;
            self.apply.saved_mail = None;
            self.apply.mail_proof = None;
            self.refresh_review(key);
            self.save_typing(ui.ctx(), Some(key))?;
            if discard {
                self.saved(tr!("Email draft discarded", "E-Mail-Entwurf verworfen"));
            }
        } else if reopen {
            let path = self.checked_mail_path(key)?;
            documents::open(&path)?;
        } else if export {
            self.export(key, Export::Mail)?;
        }
        Ok(())
    }

    /// Validate on the explicit click. A file at the same path may have been
    /// replaced after export, even by another draft of exactly the same size.
    pub(super) fn checked_mail_path(&self, key: &str) -> Result<PathBuf> {
        use std::io::Read;
        const STALE: &str = "Der Entwurf gehört nicht zu den aktuell bestätigten Unterlagen. Bitte die E-Mail erneut prüfen und speichern.";
        const CHANGED: &str = "Die gespeicherte E-Mail fehlt oder wurde verändert. Bitte den Entwurf erneut als .eml speichern.";
        let proof = self
            .apply
            .mail_proof
            .as_ref()
            .ok_or_else(|| anyhow!(crate::language::label(STALE)))?;
        let e = self
            .w
            .entries
            .get(key)
            .ok_or_else(|| anyhow!(crate::language::label(STALE)))?;
        ensure!(
            self.apply.owner.0 == self.id
                && self.apply.owner.1 == key
                && self.selected.as_deref() == Some(key)
                && self.approved
                && self.has_documents(e)
                && self
                    .apply
                    .review
                    .as_ref()
                    .is_some_and(|(id, review)| *id == proof.bundle.review && review.ready())
                && !self.apply.defer_mail
                && self.apply.saved_mail.as_ref() == Some(&proof.path)
                && e.mail_draft.as_ref() == Some(&proof.draft)
                && !documents::conflicting_addressee(e)
                && proof.bundle == self.mail_bundle(key)
                && e.versions
                    .iter()
                    .any(|v| v.file.as_ref() == Some(&proof.file)),
            crate::language::label(STALE)
        );
        let path = &proof.path;
        ensure!(
            path.is_absolute()
                && path
                    .extension()
                    .is_some_and(|s| s.eq_ignore_ascii_case("eml"))
                && path
                    .symlink_metadata()
                    .is_ok_and(|info| info.is_file() && info.len() == proof.file.bytes),
            crate::language::label(CHANGED)
        );
        let archived = self.db.version_file(self.id, &proof.file)?;
        ensure!(
            archived.starts_with(b"X-Unsent: 1\r\n"),
            crate::language::label(CHANGED)
        );
        let mut saved =
            std::fs::File::open(path).map_err(|_| anyhow!(crate::language::label(CHANGED)))?;
        let mut buffer = [0; 16 * 1024];
        for expected in archived.chunks(buffer.len()) {
            let actual = &mut buffer[..expected.len()];
            saved
                .read_exact(actual)
                .map_err(|_| anyhow!(crate::language::label(CHANGED)))?;
            ensure!(actual == expected, crate::language::label(CHANGED));
        }
        ensure!(
            matches!(saved.read(&mut buffer), Ok(0)),
            crate::language::label(CHANGED)
        );
        Ok(path.clone())
    }

    /// Attachments are immutable. Their order, names and the CV selection can
    /// change while an older, already approved version is being written.
    fn mail_bundle(&self, key: &str) -> MailBundle {
        let e = &self.w.entries[key];
        let files = self
            .w
            .profile
            .documents
            .iter()
            .filter(|file| e.documents.contains(&file.id))
            .cloned()
            .collect();
        MailBundle {
            review: self.review_id(key, chrono::Local::now().date_naive()),
            job: e.job.clone(),
            board: e.board.clone(),
            original: self
                .original_pdf()
                .filter(|_| self.uses_original(e))
                .cloned(),
            documents: files,
        }
    }

    fn export(&mut self, key: &str, export: Export) -> Result<()> {
        let e = &self.w.entries[key];
        let extension = export.extension();
        let Some(path) = self
            .dialog
            .clone()
            .add_filter(extension.to_ascii_uppercase(), &[extension])
            .set_file_name(self.output_name(e, &export))
            .save_file()
        else {
            return Ok(());
        };
        self.export_to(key, export, path)
    }

    pub(super) fn export_to(&mut self, key: &str, export: Export, path: PathBuf) -> Result<()> {
        self.finish_typing();
        self.refresh_review(key);
        let e = &self.w.entries[key];
        ensure!(
            self.selected.as_deref() == Some(key)
                && self.apply.owner.0 == self.id
                && self.apply.owner.1 == key
                && self.approved
                && self.has_documents(e)
                && self
                    .apply
                    .review
                    .as_ref()
                    .is_some_and(|(_, review)| review.ready()),
            tr!(
                "Review and confirm the claims and documents for this job first.",
                "Bitte zuerst die Aussagen und Unterlagen für diese Stelle prüfen und bestätigen."
            )
        );
        ensure!(
            !matches!(export, Export::Draft(_)) || self.selected_draft(e),
            tr!(
                "To use the draft, deselect the original PDF and review the draft.",
                "Für den Entwurf bitte das Original-PDF abwählen und den Entwurf prüfen."
            )
        );
        ensure!(
            !matches!(export, Export::Mail) || !self.apply.defer_mail,
            tr!(
                "Review the email and application packet together first.",
                "Bitte zuerst die E-Mail zusammen mit der Mappe prüfen."
            )
        );
        let output = documents::Output::for_format(&path, export.extension())?;
        let mail = match export {
            Export::Draft(format) => {
                let bytes = cv::render(output.path(), &e.draft)?;
                let text = e.draft.clone();
                self.record(
                    key,
                    &tr_format!(
                        "Resume exported as {format}",
                        "Lebenslauf als {format} exportiert"
                    ),
                    text,
                    &output,
                    &bytes,
                )?;
                self.saved(tr!("Resume exported", "Lebenslauf exportiert"));
                return Ok(());
            }
            Export::Letter(format) => {
                // Plain text has no bold type.
                let plain = e.letter.replace("**", "");
                let text = if format == "Text" { &plain } else { &e.letter };
                let bytes = cv::render(output.path(), text)?;
                self.record(
                    key,
                    &tr_format!(
                        "Cover letter exported as {format}",
                        "Anschreiben als {format} exportiert"
                    ),
                    plain,
                    &output,
                    &bytes,
                )?;
                self.saved(tr!("Cover letter exported", "Anschreiben exportiert"));
                return Ok(());
            }
            Export::Bundle => None,
            Export::Mail => {
                ensure!(
                    !documents::conflicting_addressee(e),
                    crate::language::label(WRONG_PERSON)
                );
                let draft = e.mail_draft.as_ref().ok_or_else(|| {
                    anyhow!(tr!(
                        "Open the email draft first.",
                        "Öffne zuerst den E-Mail-Entwurf."
                    ))
                })?;
                Some((draft.to.clone(), draft.subject.clone(), draft.body.clone()))
            }
        };
        // An unusable address is reported before the files are put together.
        if let Some((to, subject, body)) = &mail {
            Message {
                to,
                subject,
                body,
                files: vec![],
            }
            .eml()?;
        }
        let bundle = mail.as_ref().map(|_| self.mail_bundle(key));
        let parts = self.parts(e)?;
        let name = self.output_name(e, &Export::Bundle);
        // The text preview supplements the exact file saved below.
        let mut text = Vec::new();
        if let Some((to, subject, body)) = &mail {
            text.push(tr_format!(
                "To: {to}\nSubject: {subject}\n\n{body}",
                "An: {to}\nBetreff: {subject}\n\n{body}"
            ));
        }
        text.push(tr_format!(
            "Packet contents: {}",
            "Inhalt der Mappe: {}",
            self.contents(e).0.join(", ")
        ));
        if !e.letter.trim().is_empty() {
            text.push(e.letter.clone());
        }
        if self.selected_draft(e) {
            text.push(e.draft.clone());
        }
        let text = text.join("\n\n---\n\n");
        let label = if mail.is_some() {
            tr!(
                "Email draft created with application packet",
                "E-Mail-Entwurf mit Bewerbungsmappe erstellt"
            )
        } else {
            tr!("Application packet exported", "Bewerbungsmappe exportiert")
        };
        let (id, key) = (self.id, key.to_owned());
        let title = name.trim_end_matches(".pdf").replace(['_', '-'], " ");
        self.launch(
            tr!(
                "Preparing application packet…",
                "Stelle Bewerbungsmappe zusammen …"
            ),
            move || {
                let made = documents::bundle(&title, &parts).and_then(|bundle| {
                    let (pages, size) = (bundle.pages, bundle.bytes.len());
                    let bytes = match &mail {
                        Some((to, subject, body)) => {
                            let files = vec![(name, "application/pdf", bundle.bytes)];
                            Message {
                                to,
                                subject,
                                body,
                                files,
                            }
                            .eml()?
                        }
                        None => bundle.bytes,
                    };
                    Ok((pages, size, bytes))
                });
                Event::Done(Box::new(move |app| {
                    // Dropping a cancelled task's result must never write the target file.
                    let (pages, size, bytes) = made?;
                    ensure!(
                        app.id == id && app.w.entries.contains_key(&key),
                        tr!(
                            "The job is no longer open. Export canceled.",
                            "Die Stelle ist nicht mehr geöffnet. Der Export wurde abgebrochen."
                        )
                    );
                    app.record(&key, label, text, &output, &bytes)?;
                    if app.apply.owner.0 == id
                        && app.apply.owner.1 == key
                        && app.selected.as_deref() == Some(&key)
                        && app.approved
                        && let Some((to, subject, body)) = &mail
                        && let Some(bundle) = bundle
                        && bundle == app.mail_bundle(&key)
                        && let Some(current) =
                            app.w.entries.get(&key).and_then(|e| e.mail_draft.as_ref())
                        && (&current.to, &current.subject, &current.body) == (to, subject, body)
                        && let Some(file) = app.w.entries[&key]
                            .versions
                            .last()
                            .and_then(|v| v.file.as_ref())
                    {
                        let path = output.path().to_owned();
                        app.apply.mail_proof = Some(MailProof {
                            path: path.clone(),
                            file: file.clone(),
                            draft: current.clone(),
                            bundle,
                        });
                        app.apply.saved_mail = Some(path);
                    }
                    app.status = tr_format!(
                        "{label} · Packet: {pages} pages, size {}{}",
                        "{label} · Mappe: Seiten {pages}, Größe {}{}",
                        documents::size(size),
                        if size > documents::LARGE {
                            tr!(
                                " · over 5 MB, some job boards and mailboxes may reject it",
                                " · über 5 MB, manche Portale und Postfächer lehnen das ab"
                            )
                        } else {
                            ""
                        }
                    );
                    Ok(())
                }))
            },
        );
        Ok(())
    }

    /// Keeps an unchanged copy of what was exported; later edits do not touch it.
    fn record(
        &mut self,
        key: &str,
        label: &str,
        text: String,
        output: &documents::Output,
        bytes: &[u8],
    ) -> Result<()> {
        let mut copy = self.w.entries[key].clone();
        keep_text(&mut copy, label, text);
        self.db
            .export_version(self.id, key, &mut copy, output, bytes)?;
        self.w.entries.insert(key.into(), copy);
        self.unsaved.remove(key);
        Ok(())
    }
}

#[test]
fn shared_quotes_preserve_claim_labels_and_distinct_source_types() {
    let mut notes = vec![
        "Rust · Eigene Angabe im Lebenslauf „Rust, SQL, Java, Kafka“".into(),
        "SQL · Im Profil bestätigt · Lebenslauf „Rust, SQL, Java, Kafka“".into(),
        "Java · Eigene Angabe im Lebenslauf „Rust, SQL, Java, Kafka“".into(),
        "Kafka · Eigene Angabe im Lebenslauf „Rust, SQL, Java, Kafka“".into(),
        "Master · Kein Beleg gefunden".into(),
        "25 · Kein Beleg gefunden".into(),
    ];
    compact_notes(&mut notes);
    assert_eq!(
        notes,
        [
            "Rust · Eigene Angabe im Lebenslauf „Rust, SQL, Java, Kafka“\nGleiche Fundstelle für Java, Kafka",
            "SQL · Im Profil bestätigt · Lebenslauf „Rust, SQL, Java, Kafka“",
            "Master · Kein Beleg gefunden",
            "25 · Kein Beleg gefunden",
        ]
    );
}

#[test]
fn restored_old_selection_cannot_attach_the_next_pdf_to_the_application() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let saved = dir.path().join("Sicherung.sqlite3");
    let mut db = Store::open(dir.path())?;
    let p = Profile {
        name: "Beispiel".into(),
        ..Default::default()
    };
    let id = db.create(&p)?;
    let old = db.add_file(id, "Alt.pdf", &documents::pdf("Alt", "Frühere Anlage")?)?;
    let e = Entry {
        documents: vec![old.id],
        draft: "Lebenslauf".into(),
        ..Default::default()
    };
    db.save_entry(id, "alt", &e)?;
    // A prior version removed the file, but left the application selection.
    db.delete_file(id, old.id)?;
    db.backup(&saved)?;
    let other = tempfile::tempdir()?;
    db = Store::open(other.path())?;
    db.restore(&crate::store::Candidate::open(&saved)?)?;
    let mut app = App::new(db, false)?;
    let new_pdf = documents::pdf("Neu", "Nur nach neuer Auswahl")?;
    let new = app.db.add_file(id, "Neu.pdf", &new_pdf)?;
    app.w.profile.documents.push(new.clone());
    let e = &app.w.entries["alt"];
    let parts = app.parts(e)?;
    assert_eq!(parts.len(), 1);
    assert_eq!(parts[0].0, "Lebenslauf");
    assert!(!app.contents(e).0.contains(&new.name));
    app.w.entries.get_mut("alt").unwrap().documents.push(new.id);
    let parts = app.parts(&app.w.entries["alt"])?;
    assert_eq!(parts.len(), 2);
    assert_eq!(parts[1], (new.name, new_pdf));
    Ok(())
}
