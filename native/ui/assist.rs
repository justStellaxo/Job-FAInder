//! Visible browser: fill in one application form, submit only on an explicit click.

use super::details::*;
use super::*;

/// Inputs of the form assistant that are not saved with the entry.
#[derive(Default)]
pub(super) struct State {}

impl App {
    pub(super) fn assist(&mut self, ui: &mut Ui, key: &str) -> Result<()> {
        let columns = if ui.available_width() < 420. { 1 } else { 2 };
        let e = self.w.entries.get_mut(key).unwrap();
        if !verified(e) || !matches!(e.status.as_str(), "Neu" | "Merkliste" | "In Arbeit") {
            ui.small("Bewerbung über die Originalanzeige abschließen. Danach den Status hier aktualisieren.");
            return Ok(());
        }
        ui.separator();
        ui.strong("Einzelbewerbung im sichtbaren Browser");
        ui.label(format!("{}   /   {}", e.job.title, e.job.company));
        ui.label(&e.job.url);
        ui.label("Auch beim Ausfüllen können Kontakt und Dokument bereits an den Anbieter gehen. Jeder Start sperrt eine erneute Assistenz für dieses Ziel.");
        ui.columns(columns, |cols| {
            field(&mut cols[0], "Vorname", &mut self.contact.first);
            field(&mut cols[columns - 1], "Nachname", &mut self.contact.last);
            field(&mut cols[0], "E-Mail", &mut self.contact.email);
            field(&mut cols[columns - 1], "Telefon", &mut self.contact.phone);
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
            // The reservation below must not happen without a start.
            self.task_free()?;
            let e = self.w.entries.get_mut(key).unwrap();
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
            // The prefix lets the next start delete the copy if the app ends early.
            let temp = tempfile::Builder::new()
                .prefix(browser::PROFILE)
                .tempdir()?;
            let file = temp.path().join("Lebenslauf.docx");
            cv::export(&file, &e.draft)?;
            let url = e.job.url.clone();
            let mut contact = self.contact.clone();
            contact.expected_title = e.job.title.clone();
            let mut copy = e.clone();
            hand_over(&mut copy, send);
            self.db.reserve(self.id, key, &mut copy)?;
            *e = copy;
            self.undo = None;
            self.approved = false;
            self.launch_firm(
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
