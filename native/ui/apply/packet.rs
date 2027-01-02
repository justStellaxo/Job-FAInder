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
                Part::Letter(_) => tr!("Cover letter", "Anschreiben").to_owned(),
                Part::Draft(_) => tr!("Resume (draft)", "Lebenslauf (Entwurf)").to_owned(),
                Part::Original(file) => {
                    bytes += file.bytes as usize;
                    tr_format!(
                        "Resume (original PDF) · {}",
                        "Lebenslauf (Original-PDF) · {}",
                        file.name
                    )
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
                Part::Letter(text) => made(tr!("Cover letter", "Anschreiben"), text),
                Part::Draft(text) => made(tr!("Resume", "Lebenslauf"), text),
                Part::Original(file) | Part::Enclosure(file) => {
                    Ok((file.name.clone(), self.db.profile_file(self.id, file)?))
                }
            })
            .collect()
    }

    pub(super) fn output_name(&self, e: &Entry, export: &Export) -> String {
        let kind = match export {
            Export::Draft(_) => tr!("Resume", "Lebenslauf"),
            Export::Letter(_) => tr!("Cover letter", "Anschreiben"),
            Export::Bundle | Export::Mail => tr!("Application", "Bewerbung"),
        };
        documents::file_name(
            &[
                kind,
                self.w.profile.contact.last.trim(),
                e.employer().unwrap_or_default(),
            ],
            export.extension(),
        )
    }

    pub(super) fn missing_cv(&self, ui: &mut Ui) {
        let reason = match &self.w.profile.cv_file {
            Some(file) => tr_format!(
                "“{}” cannot be inserted directly as a Word file. Use the resume above as a draft.",
                "„{}“ wird als Word-Datei nicht direkt eingefügt. Übernimm den Lebenslauf oben als Entwurf.",
                file.name
            ),
            None if self.w.profile.cv.trim().is_empty() => tr!(
                "You can attach your resume separately.",
                "Du kannst den Lebenslauf separat beilegen."
            )
            .into(),
            None => tr!(
                "Use the resume above as a draft to include it in the packet.",
                "Übernimm den Lebenslauf oben als Entwurf, wenn er in die Mappe soll."
            )
            .into(),
        };
        ui.colored_label(
            ui.visuals().warn_fg_color,
            tr_format!(
                "Resume missing from packet. {reason}",
                "Lebenslauf fehlt in der Mappe. {reason}"
            ),
        );
    }

    pub(super) fn packet_summary(&self, ui: &mut Ui, e: &Entry) {
        let (names, bytes) = self.contents(e);
        ui.separator();
        design::section(ui, format!("{} · {}", e.job.title, e.employer_label()));
        // Read the file list and its recipient together. The approval below
        // covers both columns, including any warnings on either side.
        let columns = if ui.available_width() >= 760. { 2 } else { 1 };
        ui.columns(columns, |cols| {
            let ui = &mut cols[0];
            ui.spacing_mut().item_spacing.y = 5.;
            let file = self.output_name(e, &Export::Bundle);
            ui.label(design::bold(ui, tr_format!("PDF packet · {file}", "PDF-Mappe · {file}"), 17.).color(ACCENT));
            for (i, name) in names.iter().enumerate() {
                ui.label(format!("{}. {name}", i + 1));
            }
            if e.draft.trim().is_empty() && self.original_pdf().is_none() {
                self.missing_cv(ui);
            }
            if !self.w.profile.documents.iter().any(|f| e.documents.contains(&f.id)) {
                design::hint(ui, tr!("No attachments selected", "Keine Anlagen ausgewählt"));
            }
            if !e.ready.is_empty() {
                design::hint(ui, tr!("Checking items on the list does not attach files.", "Die Häkchen in der Prüfliste fügen keine Dateien hinzu."));
            }
            if bytes > documents::LARGE {
                ui.colored_label(ui.visuals().warn_fg_color, tr_format!("Selected PDFs already total {}. Some mailboxes and job boards have a 5 MB limit.", "Die ausgewählten PDF-Dateien haben bereits {}. Manche Postfächer und Portale erlauben höchstens 5 MB.", documents::size(bytes)));
            }
            let ui = &mut cols[columns - 1];
            ui.spacing_mut().item_spacing.y = 5.;
            let to = documents::recipient(e);
            if self.apply.defer_mail {
                design::hint(ui, tr!("Email stays saved as a draft. Approval covers only the selected documents.", "Die E-Mail bleibt als Entwurf gespeichert. Die Freigabe gilt nur für die ausgewählten Unterlagen."));
            } else if !to.is_empty() {
                ui.label(design::bold(ui, tr_format!("Email to {to}", "E-Mail an {to}"), 17.));
            } else if e.mail_draft.as_ref().is_some_and(|mail| !mail.to.trim().is_empty()) {
                ui.colored_label(ui.visuals().error_fg_color, tr!("Enter one valid email address or leave the field blank.", "Bitte eine einzelne gültige E-Mail-Adresse eintragen oder das Feld leer lassen."));
            } else {
                ui.label(design::bold(ui, tr!("No email address selected", "Keine E-Mail-Adresse gewählt"), 17.));
            }
            if e.mail_draft.is_some() && !self.apply.defer_mail {
                design::hint(ui, tr_format!("{} · Draft with PDF packet attached", "{} · Entwurf mit PDF-Mappe als Anhang", self.output_name(e, &Export::Mail)));
            }
        });
        design::paragraph(
            ui,
            tr!(
                "Approval allows saving on this device. JobFINDER does not send email.",
                "Die Freigabe erlaubt das Speichern auf diesem Gerät. JobFINDER versendet keine E-Mail."
            ),
        );
    }
}

#[test]
fn packet_and_recipient_fit_together_before_the_local_approval_notice() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let app = App::new(Store::open(dir.path())?, false)?;
    let mut entry = Entry {
        letter: "Guten Tag".into(),
        draft: "Erfahrung im Verkauf".into(),
        ..Default::default()
    };
    entry.job.company = "Beispiel".into();
    entry.job.title = "Verkauf".into();
    entry.job.details.email = "jobs@example.invalid".into();
    let ctx = egui::Context::default();
    style(&ctx);
    for width in [425., 1180.] {
        let input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(width, 590.),
            )),
            ..Default::default()
        };
        let out = ctx.run(input, |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| {
                design::surface(ui, |ui| app.packet_summary(ui, &entry));
            });
        });
        let bounds = |prefix: &str| {
            out.shapes
                .iter()
                .find_map(|s| match &s.shape {
                    egui::Shape::Text(t) if t.galley.text().starts_with(prefix) => {
                        let rect = t.visual_bounding_rect();
                        assert!(s.clip_rect.contains_rect(rect), "{prefix} · {width}");
                        Some(rect)
                    }
                    _ => None,
                })
                .unwrap_or_else(|| panic!("{prefix} · {width}"))
        };
        let packet = bounds("PDF-Mappe");
        let last = bounds("2. Lebenslauf (Entwurf)");
        let recipient = bounds("E-Mail an jobs@example.invalid");
        let permission = bounds("Die Freigabe erlaubt das Speichern auf diesem Gerät.");
        assert!(last.bottom().max(recipient.bottom()) < permission.top());
        if width == 425. {
            assert!(last.bottom() < recipient.top());
        } else {
            assert!(packet.right() < recipient.left());
            assert!(packet.y_range().intersects(recipient.y_range()));
        }
    }
    Ok(())
}
