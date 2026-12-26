//! Comparing the CV with one posting, the documents for it and preparing an interview.

use super::details::*;
use super::*;
use documents::Message;
use std::hash::{DefaultHasher, Hash, Hasher};

/// Inputs of the application section that are not saved with the entry.
#[derive(Default)]
pub(super) struct State {
    /// Belongs to the resume page, which has no field of its own in `App`.
    pub(super) resume: resume::State,
    /// Profile and entry the rest belongs to.
    owner: (i64, String),
    /// Use the original PDF although there is a draft.
    original: bool,
    pub(super) mail: Option<Mail>,
    review: Option<(u64, Review)>,
}

pub(super) struct Mail {
    pub(super) to: String,
    subject: String,
    body: String,
    pub(super) saved: Option<PathBuf>,
}

/// Hints computed from the texts, kept until one of them changes.
struct Review {
    open: Vec<String>,
    claims: Vec<String>,
    skills: Vec<String>,
    unsupported: Vec<char>,
    requirements: Vec<(&'static str, String)>,
    questions: Vec<String>,
}

impl Review {
    fn new(e: &Entry, p: &Profile) -> Self {
        let c = &p.contact;
        let known = [
            &c.first, &c.last, &c.email, &c.phone, &c.street, &c.city, &c.website,
        ]
        .map(String::as_str)
        .into_iter()
        .chain(e.people.iter().map(|p| p.name.as_str()))
        .collect::<Vec<_>>()
        .join("\n");
        let job = e.job.text();
        let texts = format!("{}\n\n{}", e.letter, e.draft);
        let today = chrono::Local::now().format("%d.%m.%Y").to_string();
        Self {
            open: documents::placeholders(&texts),
            claims: documents::claims(&texts, &[&p.cv, &job, &known, &today]),
            skills: if p.cv.is_empty() {
                vec![]
            } else {
                documents::missing_skills(&texts, &p.cv)
            },
            unsupported: documents::unsupported(&texts),
            requirements: documents::requirements(&job),
            questions: documents::questions(&e.job, &p.cv),
        }
    }
}

/// What an export button does.
pub(super) enum Export {
    Draft(&'static str),
    Letter(&'static str),
    Bundle,
    Mail,
}

fn warning(ui: &mut Ui, title: &str, items: &[String]) {
    if !items.is_empty() {
        ui.colored_label(Color32::DARK_RED, format!("{title}: {}", items.join(" · ")));
    }
}

impl App {
    pub(super) fn application(&mut self, ui: &mut Ui, key: &str) -> Result<()> {
        if self.apply.owner.0 != self.id || self.apply.owner.1 != key {
            self.apply = State {
                owner: (self.id, key.into()),
                ..Default::default()
            };
        }
        self.analysis(ui, key)?;
        self.compare(ui, key)?;
        if self.selected.is_none() {
            return Ok(());
        }
        self.letter(ui, key)?;
        self.refresh_review(key);
        self.checklist(ui, key)?;
        self.interview(ui, key)?;
        let e = &self.w.entries[key];
        let draft = !e.draft.trim().is_empty();
        if !draft && e.letter.trim().is_empty() && self.original_pdf().is_none() {
            return Ok(());
        }
        ui.separator();
        ui.heading("Prüfen und ausgeben");
        self.warnings(ui);
        ui.checkbox(
            &mut self.approved,
            "Ich habe die Unterlagen und ihre Aussagen für diese Stelle geprüft.",
        );
        if !self.approved {
            return Ok(());
        }
        if let Some(export) = self.outputs(ui, key) {
            return self.export(key, export);
        }
        if draft || self.w.profile.cv_file.is_some() {
            return self.assist(ui, key);
        }
        Ok(())
    }

    /// Optional requests to OpenAI. Each needs its own click, the CV its own check mark.
    fn analysis(&mut self, ui: &mut Ui, key: &str) -> Result<()> {
        let mut task = None;
        if !self.token.is_empty() {
            ui.separator();
            ui.strong("Einzelanalyse · OpenAI");
            ui.label("Sendet die Stellenanzeige an api.openai.com. Die Antwort ist eine ungeprüfte Einschätzung und wird bei dieser Stelle gespeichert.");
            if !self.w.profile.cv.is_empty() {
                ui.checkbox(
                    &mut self.include_cv,
                    "Auch den vollständigen CV-Text einschließlich Kontaktdaten an OpenAI senden",
                );
            }
            ui.horizontal_wrapped(|ui| {
                if ui.button("Kostenpflichtige Analyse anfragen").clicked() {
                    task = Some(false);
                }
                if ui
                    .button("Kostenpflichtige Gesprächsvorbereitung anfragen")
                    .clicked()
                {
                    task = Some(true);
                }
            });
        }
        if !self.answer.is_empty() {
            ui.group(|ui| {
                ui.label(&self.answer);
            });
        }
        let e = self.w.entries.get_mut(key).unwrap();
        let mut deleted = false;
        for (title, text) in [
            ("Gespeicherte KI-Einschätzung", &mut e.analysis),
            ("Gespeicherte KI-Gesprächsvorbereitung", &mut e.interview),
        ] {
            if text.is_empty() {
                continue;
            }
            egui::CollapsingHeader::new(title)
                .default_open(true)
                .show(ui, |ui| {
                    ui.label(text.as_str());
                    ui.horizontal_wrapped(|ui| {
                        if ui.button("Antwort kopieren").clicked() {
                            ui.ctx().copy_text(text.clone());
                        }
                        if ui.button("Antwort löschen").clicked() {
                            text.clear();
                            deleted = true;
                        }
                    });
                });
        }
        if deleted {
            self.save(key)?;
        }
        if let Some(interview) = task {
            let (token, model, job, cv) = (
                self.token.clone(),
                self.model.clone(),
                self.w.entries[key].job.text(),
                self.include_cv.then(|| self.w.profile.cv.clone()),
            );
            self.include_cv = false;
            let (id, key) = (self.id, key.to_owned());
            self.launch("Analysiere …", move || {
                let task = if interview {
                    &ai::INTERVIEW
                } else {
                    &ai::ANALYSIS
                };
                let result = ai::analyze(task, &token, &model, &job, cv.as_deref());
                Event::Done(Box::new(move |app| {
                    app.keep_answer(id, &key, interview, result?)
                }))
            });
        }
        Ok(())
    }

    fn keep_answer(&mut self, id: i64, key: &str, interview: bool, text: String) -> Result<()> {
        let e = self.w.entries.get_mut(key).filter(|_| self.id == id);
        let Some(e) = e else {
            self.answer = text;
            return Ok(());
        };
        let text = format!("Stand {}\n{text}", now());
        if interview {
            e.interview = text;
        } else {
            e.analysis = text;
        }
        if self.selected.as_deref() != Some(key) {
            self.status = format!("Ergebnis liegt bei der Stelle bereit: {}", e.job.title);
        }
        self.save(key)
    }

    fn compare(&mut self, ui: &mut Ui, key: &str) -> Result<()> {
        let e = self.w.entries.get_mut(key).unwrap();
        let cv = &self.w.profile.cv;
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
            let text = e.job.text();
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
        edit |= text_area(
            ui,
            "Eigener Entwurf für diese Stelle · Änderungen werden lokal gespeichert",
            &mut e.draft,
            8,
        );
        if edit {
            self.approved = false;
            self.save(key)?;
        }
        Ok(())
    }

    fn letter(&mut self, ui: &mut Ui, key: &str) -> Result<()> {
        let e = self.w.entries.get_mut(key).unwrap();
        let contact = &self.w.profile.contact;
        let mut edit = false;
        egui::CollapsingHeader::new("Anschreiben")
            .default_open(!e.letter.is_empty())
            .show(ui, |ui| {
                if e.letter.trim().is_empty() {
                    ui.label("Das Gerüst enthält Absender, Firma, Datum, Betreff, Anrede und Gruß. Die Aussagen schreibst du selbst.");
                    if contact.last.trim().is_empty() {
                        ui.label("Name und Adresse kommen aus den Kontaktdaten auf der Seite Lebenslauf.");
                    }
                    if ui.button("Gerüst für das Anschreiben anlegen").clicked() {
                        let today = chrono::Local::now().date_naive();
                        e.letter = documents::letter(contact, e, today);
                        edit = true;
                    }
                }
                edit |= text_area(ui, "Text des Anschreibens", &mut e.letter, 14);
                ui.small("**Text** wird in PDF und Word fett.");
            });
        if edit {
            self.approved = false;
            self.save(key)?;
        }
        Ok(())
    }

    fn refresh_review(&mut self, key: &str) {
        let (e, p) = (&self.w.entries[key], &self.w.profile);
        let mut hash = DefaultHasher::new();
        (&e.draft, &e.letter, &e.job.title, &e.job.description).hash(&mut hash);
        (&p.cv, format!("{:?}{:?}", p.contact, e.people)).hash(&mut hash);
        let hash = hash.finish();
        if self.apply.review.as_ref().is_none_or(|(h, _)| *h != hash) {
            self.apply.review = Some((hash, Review::new(e, p)));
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
            "Verlangte Unterlagen und Anlagen".to_owned()
        } else {
            format!(
                "Verlangte Unterlagen und Anlagen · {} von {} vorhanden",
                ready.count(),
                wanted.len()
            )
        };
        egui::CollapsingHeader::new(title)
            .id_salt("wanted")
            .show(ui, |ui| {
                if wanted.is_empty() {
                    ui.label("In der Anzeige nicht erkannt. Bitte die Anzeige selbst prüfen.");
                } else {
                    ui.label("In der Anzeige erwähnt. Ob es Pflicht ist, steht in der Textstelle.");
                }
                for (name, quote) in wanted {
                    let mut have = e.ready.iter().any(|r| r == name);
                    if ui.checkbox(&mut have, *name).changed() {
                        if have {
                            e.ready.push(name.to_string());
                        } else {
                            e.ready.retain(|r| r != name);
                        }
                        edit = true;
                    }
                    ui.small(format!("„{quote}“"));
                }
                if files.is_empty() {
                    ui.label("Zeugnisse und weitere Anlagen auf der Seite Lebenslauf hinzufügen.");
                } else {
                    ui.strong("Anlagen für diese Bewerbung");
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
        egui::CollapsingHeader::new("Gespräch vorbereiten")
            .default_open(self.w.entries[key].status == "Gespräch")
            .show(ui, |ui| {
                ui.label("Fragen aus Anzeige und Lebenslauf, lokal nach festen Regeln erstellt.");
                for question in &review.questions {
                    ui.label(format!("• {question}"));
                }
                if ui.button("Fragen kopieren").clicked() {
                    ui.ctx().copy_text(review.questions.join("\n"));
                }
            });
        Ok(())
    }

    fn warnings(&self, ui: &mut Ui) {
        let Some((_, review)) = &self.apply.review else {
            return;
        };
        warning(ui, "Noch offene Platzhalter", &review.open);
        warning(
            ui,
            "Nicht im Lebenslauf, in der Anzeige oder in den Kontaktdaten gefunden, bitte prüfen",
            &review.claims,
        );
        warning(
            ui,
            "Kenntnisse im Text, die der Lebenslauf nicht nennt",
            &review.skills,
        );
        if !review.unsupported.is_empty() {
            ui.colored_label(
                Color32::DARK_RED,
                format!(
                    "Im PDF nicht darstellbar: {}. Bitte ersetzen, sonst nur als Word oder Text ausgeben.",
                    documents::list(&review.unsupported)
                ),
            );
        }
        ui.small("Einfache Textprüfung: Ein Hinweis kann unnötig sein, eine falsche Angabe unbemerkt bleiben.");
    }

    fn original_pdf(&self) -> Option<&Attachment> {
        let file = self.w.profile.cv_file.as_ref()?;
        file.name.to_lowercase().ends_with(".pdf").then_some(file)
    }

    fn uses_original(&self, e: &Entry) -> bool {
        self.original_pdf().is_some() && (self.apply.original || e.draft.trim().is_empty())
    }

    fn outputs(&mut self, ui: &mut Ui, key: &str) -> Option<Export> {
        let mut export = None;
        let e = &self.w.entries[key];
        let (draft, letter) = (!e.draft.trim().is_empty(), !e.letter.trim().is_empty());
        for (show, title, make, formats) in [
            (
                draft,
                "Lebenslauf",
                Export::Draft as fn(&'static str) -> Export,
                &["PDF", "Word", "Markdown", "Text"][..],
            ),
            (
                letter,
                "Anschreiben",
                Export::Letter,
                &["PDF", "Word", "Text"],
            ),
        ] {
            if show {
                ui.horizontal_wrapped(|ui| {
                    for format in formats {
                        if ui.button(format!("{title} als {format}")).clicked() {
                            export = Some(make(format));
                        }
                    }
                });
            }
        }
        if draft && self.original_pdf().is_some() {
            ui.checkbox(
                &mut self.apply.original,
                "In der Mappe das Original-PDF statt des Entwurfs verwenden",
            );
        }
        let e = &self.w.entries[key];
        let (names, bytes) = self.contents(e);
        if names.is_empty() {
            return export;
        }
        ui.label(format!("Bewerbungsmappe: {}", names.join(", ")));
        if bytes > documents::LARGE {
            ui.strong(format!(
                "Die Dateien haben zusammen {}. Manche Portale und Postfächer lehnen mehr als 5 MB ab.",
                documents::size(bytes)
            ));
        }
        if ui.button("Bewerbungsmappe als eine PDF").clicked() {
            export = Some(Export::Bundle);
        }
        let contact = &self.w.profile.contact;
        egui::CollapsingHeader::new("E-Mail-Entwurf").show(ui, |ui| {
            let mail = self.apply.mail.get_or_insert_with(|| Mail {
                to: std::iter::once(&e.job.details.email)
                    .chain(e.people.iter().map(|p| &p.email))
                    .find_map(|a| documents::address(a))
                    .unwrap_or_default()
                    .into(),
                subject: documents::subject(e),
                body: documents::mail_text(contact, e),
                saved: None,
            });
            ui.label("Erstellt eine Datei mit der Bewerbungsmappe als Anhang. Die App verschickt nichts; gesendet wird erst in deinem Mailprogramm.");
            field(ui, "Empfänger", &mut mail.to);
            field(ui, "Betreff", &mut mail.subject);
            text_area(ui, "Text der E-Mail", &mut mail.body, 7);
            if ui.button("E-Mail-Entwurf speichern (.eml)").clicked() {
                export = Some(Export::Mail);
            }
            if let Some(path) = &mail.saved {
                if ui.button("Gespeicherten Entwurf im Mailprogramm öffnen").clicked()
                    && let Err(err) = documents::open(path)
                {
                    self.error = err.to_string();
                }
                ui.small("Zeigt das Mailprogramm den Entwurf nur zum Lesen, dort „Als neue Nachricht bearbeiten“ oder „Weiterleiten“ wählen.");
            }
        });
        export
    }

    /// Parts of the combined PDF in their fixed order, and the size of the stored files.
    fn contents(&self, e: &Entry) -> (Vec<String>, usize) {
        let mut names = Vec::new();
        let mut bytes = 0;
        if !e.letter.trim().is_empty() {
            names.push("Anschreiben".to_owned());
        }
        if self.uses_original(e) {
            names.push("Lebenslauf (Original-PDF)".into());
            bytes += self.original_pdf().map_or(0, |f| f.bytes as usize);
        } else if !e.draft.trim().is_empty() {
            names.push("Lebenslauf (Entwurf)".into());
        }
        for file in self.w.profile.documents.iter() {
            if e.documents.contains(&file.id) {
                names.push(file.name.clone());
                bytes += file.bytes as usize;
            }
        }
        (names, bytes)
    }

    fn parts(&self, e: &Entry) -> Result<Vec<(String, Vec<u8>)>> {
        let mut parts = Vec::new();
        let made = |name: &str, text: &str| -> Result<_> {
            Ok((name.to_owned(), documents::pdf(name, text)?))
        };
        if !e.letter.trim().is_empty() {
            parts.push(made("Anschreiben", &e.letter)?);
        }
        if let Some(file) = self.original_pdf().filter(|_| self.uses_original(e)) {
            parts.push((file.name.clone(), self.db.file(file.id)?));
        } else if !e.draft.trim().is_empty() {
            parts.push(made("Lebenslauf", &e.draft)?);
        }
        for file in &self.w.profile.documents {
            if e.documents.contains(&file.id) {
                parts.push((file.name.clone(), self.db.file(file.id)?));
            }
        }
        Ok(parts)
    }

    fn export(&mut self, key: &str, export: Export) -> Result<()> {
        let e = &self.w.entries[key];
        let last = self.w.profile.contact.last.trim();
        let company = e.job.company.trim();
        let (kind, extension) = match &export {
            Export::Draft(format) | Export::Letter(format) => (
                if matches!(export, Export::Draft(_)) {
                    "Lebenslauf"
                } else {
                    "Anschreiben"
                },
                match *format {
                    "PDF" => "pdf",
                    "Word" => "docx",
                    "Markdown" => "md",
                    _ => "txt",
                },
            ),
            Export::Bundle => ("Bewerbung", "pdf"),
            Export::Mail => ("Bewerbung", "eml"),
        };
        let Some(path) = rfd::FileDialog::new()
            .set_file_name(documents::file_name(&[kind, last, company], extension))
            .save_file()
        else {
            return Ok(());
        };
        self.export_to(key, export, path)
    }

    pub(super) fn export_to(&mut self, key: &str, export: Export, path: PathBuf) -> Result<()> {
        let e = &self.w.entries[key];
        let mail = match export {
            Export::Draft(format) => {
                cv::export(&path, &e.draft)?;
                let text = e.draft.clone();
                self.record(key, &format!("Lebenslauf als {format} exportiert"), text)?;
                self.status = "Lebenslauf exportiert".into();
                return Ok(());
            }
            Export::Letter(format) => {
                // Plain text has no bold type.
                let plain = e.letter.replace("**", "");
                let text = if format == "Text" { &plain } else { &e.letter };
                cv::export(&path, text)?;
                self.record(key, &format!("Anschreiben als {format} exportiert"), plain)?;
                self.status = "Anschreiben exportiert".into();
                return Ok(());
            }
            Export::Bundle => None,
            Export::Mail => self
                .apply
                .mail
                .as_ref()
                .map(|m| (m.to.clone(), m.subject.clone(), m.body.clone())),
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
        let parts = self.parts(e)?;
        let name = documents::file_name(
            &[
                "Bewerbung",
                self.w.profile.contact.last.trim(),
                e.job.company.trim(),
            ],
            "pdf",
        );
        // Texts in full, stored files by name: this is what left the app.
        let mut text = Vec::new();
        if let Some((to, subject, body)) = &mail {
            text.push(format!("An: {to}\nBetreff: {subject}\n\n{body}"));
        }
        text.push(format!(
            "Inhalt der Mappe: {}",
            self.contents(e).0.join(", ")
        ));
        if !e.letter.trim().is_empty() {
            text.push(e.letter.clone());
        }
        if !self.uses_original(e) && !e.draft.trim().is_empty() {
            text.push(e.draft.clone());
        }
        let text = text.join("\n\n---\n\n");
        let label = if mail.is_some() {
            "E-Mail-Entwurf mit Bewerbungsmappe erstellt"
        } else {
            "Bewerbungsmappe exportiert"
        };
        let (id, key) = (self.id, key.to_owned());
        let title = name.trim_end_matches(".pdf").replace(['_', '-'], " ");
        self.launch("Stelle Bewerbungsmappe zusammen …", move || {
            let made = documents::bundle(&title, &parts).and_then(|bundle| {
                let (pages, size) = (bundle.pages, bundle.bytes.len());
                match &mail {
                    Some((to, subject, body)) => {
                        let files = vec![(name, "application/pdf", bundle.bytes)];
                        let message = Message {
                            to,
                            subject,
                            body,
                            files,
                        }
                        .eml()?;
                        documents::write(&path, &message)?;
                    }
                    None => documents::write(&path, &bundle.bytes)?,
                }
                Ok((pages, size))
            });
            Event::Done(Box::new(move |app| {
                let (pages, size) = made?;
                if app.id == id && app.w.entries.contains_key(&key) {
                    app.record(&key, label, text)?;
                }
                if let Some(draft) = app.apply.mail.as_mut().filter(|_| mail.is_some()) {
                    draft.saved = Some(path);
                }
                app.status = format!(
                    "{label} · Mappe: Seiten {pages}, Größe {}{}",
                    documents::size(size),
                    if size > documents::LARGE {
                        " · über 5 MB, manche Portale und Postfächer lehnen das ab"
                    } else {
                        ""
                    }
                );
                Ok(())
            }))
        });
        Ok(())
    }

    /// Keeps an unchanged copy of what was exported; later edits do not touch it.
    fn record(&mut self, key: &str, label: &str, text: String) -> Result<()> {
        let e = self.w.entries.get_mut(key).unwrap();
        log(e, label.into());
        e.versions.push(Version {
            time: now(),
            label: label.into(),
            text,
        });
        self.save(key)
    }
}
