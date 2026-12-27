//! One ordered list for the on-screen check, the PDF and the archive.

use super::*;

enum Part<'a> {
    Letter(&'a str),
    Draft(&'a str),
    Original(&'a Attachment),
    Enclosure(&'a Attachment),
}

impl App {
    fn bundle_items<'a>(&'a self, e: &'a Entry) -> impl Iterator<Item = Part<'a>> {
        let letter = (!e.letter.trim().is_empty()).then_some(Part::Letter(&e.letter));
        let cv = if let Some(file) = self.original_pdf().filter(|_| self.uses_original(e)) {
            Some(Part::Original(file))
        } else {
            (!e.draft.trim().is_empty()).then_some(Part::Draft(&e.draft))
        };
        let files = self
            .w
            .profile
            .documents
            .iter()
            .filter(move |file| e.documents.contains(&file.id))
            .map(Part::Enclosure);
        letter.into_iter().chain(cv).chain(files)
    }

    /// The size of stored PDFs is known. Generated pages are not yet rendered.
    pub(super) fn contents(&self, e: &Entry) -> (Vec<String>, usize) {
        let mut bytes = 0;
        let names = self
            .bundle_items(e)
            .map(|part| match part {
                Part::Letter(_) => "Anschreiben".to_owned(),
                Part::Draft(_) => "Lebenslauf (Entwurf)".to_owned(),
                Part::Original(file) => {
                    bytes += file.bytes as usize;
                    format!("Lebenslauf (Original-PDF) · {}", file.name)
                }
                Part::Enclosure(file) => {
                    bytes += file.bytes as usize;
                    file.name.clone()
                }
            })
            .collect();
        (names, bytes)
    }

    pub(super) fn parts(&self, e: &Entry) -> Result<Vec<(String, Vec<u8>)>> {
        let made = |name: &str, text: &str| -> Result<_> {
            Ok((name.to_owned(), documents::pdf(name, text)?))
        };
        self.bundle_items(e)
            .map(|part| match part {
                Part::Letter(text) => made("Anschreiben", text),
                Part::Draft(text) => made("Lebenslauf", text),
                Part::Original(file) | Part::Enclosure(file) => {
                    Ok((file.name.clone(), self.db.profile_file(self.id, file)?))
                }
            })
            .collect()
    }

    pub(super) fn output_name(&self, e: &Entry, export: &Export) -> String {
        let (kind, extension) = match export {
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
        documents::file_name(
            &[
                kind,
                self.w.profile.contact.last.trim(),
                e.employer().unwrap_or_default(),
            ],
            extension,
        )
    }

    pub(super) fn missing_cv(&self, ui: &mut Ui) {
        let reason = match &self.w.profile.cv_file {
            Some(file) => format!(
                "„{}“ wird als Word-Datei nicht direkt eingefügt. Übernimm den Lebenslauf oben als Entwurf.",
                file.name
            ),
            None if self.w.profile.cv.trim().is_empty() => {
                "Du kannst den Lebenslauf separat beilegen.".into()
            }
            None => "Übernimm den Lebenslauf oben als Entwurf, wenn er in die Mappe soll.".into(),
        };
        ui.colored_label(
            ui.visuals().warn_fg_color,
            format!("Lebenslauf fehlt in der Mappe. {reason}"),
        );
    }

    pub(super) fn packet_summary(&self, ui: &mut Ui, e: &Entry) {
        let (names, bytes) = self.contents(e);
        ui.add_space(4.);
        ui.separator();
        ui.scope(|ui| {
            ui.spacing_mut().item_spacing.y = 5.;
            ui.label(design::bold(ui, format!("{} · {}", e.job.title, e.employer_label()), 19.));
            let file = self.output_name(e, &Export::Bundle);
            ui.label(design::bold(ui, format!("PDF-Mappe · {file}"), 17.).color(ACCENT));
            for (i, name) in names.iter().enumerate() {
                ui.label(format!("{}. {name}", i + 1));
            }
            if e.draft.trim().is_empty() && self.original_pdf().is_none() {
                self.missing_cv(ui);
            }
            if !self.w.profile.documents.iter().any(|f| e.documents.contains(&f.id)) {
                design::hint(ui, "Keine Anlagen ausgewählt");
            }
            if !e.ready.is_empty() {
                design::hint(ui, "Die Häkchen in der Prüfliste fügen keine Dateien hinzu.");
            }
            if bytes > documents::LARGE {
                ui.colored_label(ui.visuals().warn_fg_color, format!("Die ausgewählten PDF-Dateien haben bereits {}. Manche Postfächer und Portale erlauben höchstens 5 MB.", documents::size(bytes)));
            }
            ui.add_space(3.);
            let to = documents::recipient(e);
            if !to.is_empty() {
                ui.label(format!("E-Mail an {to}"));
            } else if e.mail_draft.as_ref().is_some_and(|mail| !mail.to.trim().is_empty()) {
                ui.colored_label(ui.visuals().error_fg_color, "Bitte eine einzelne gültige E-Mail-Adresse eintragen oder das Feld leer lassen.");
            } else {
                ui.label("Keine E-Mail-Adresse gewählt");
            }
            if e.mail_draft.is_some() {
                design::hint(ui, format!("{} · Entwurf mit PDF-Mappe als Anhang", self.output_name(e, &Export::Mail)));
            }
            design::hint(ui, "Die Freigabe erlaubt das Speichern auf diesem Gerät. JobFINDER versendet keine E-Mail.");
        });
    }
}
