//! Keep another profile's application separate even when both open the
//! very same form. Recheck the persistent association at each write.
use super::*;
use crate::store::FormOwner;

pub(super) struct Review {
    address: String,
    current: Option<Target>,
    revision: (u64, Option<i64>),
    owner: FormOwner,
}

impl App {
    pub(super) fn review_lock(
        &mut self,
        ui: &mut Ui,
        key: &str,
        address: &str,
        current: Option<Target>,
    ) -> Result<bool> {
        self.assist.checked = false;
        let revision = self.db.workspace_revision();
        if self.assist.release.as_ref().is_none_or(|r| {
            r.address != address
                || r.current != current
                || r.revision != revision
                || revision.1.is_none()
        }) {
            self.assist.invalidate();
            let owner = self.db.form_owner(self.id, key, address)?;
            self.assist.release = Some(Review {
                address: address.into(),
                current,
                revision,
                owner,
            });
        }
        let review = self.assist.release.as_ref().unwrap();
        match &review.owner {
            FormOwner::Here => return Ok(true),
            FormOwner::Other(profile, original) => {
                let profile = *profile;
                let name = self
                    .profiles
                    .iter()
                    .find(|(id, _)| *id == profile)
                    .map_or("anderem Profil", |(_, name)| name.as_str());
                design::badge(ui, "Formular bereits verwendet", design::Tone::Warning);
                design::paragraph(
                    ui,
                    format!(
                        "Die Versandsperre gehört zu einer anderen Bewerbung im Profil „{name}“. Prüfe dort den Versand. Diese Stelle bleibt unverändert."
                    ),
                );
                if ui
                    .add_enabled(
                        !self.busy(),
                        egui::Button::new("Ursprüngliche Bewerbung öffnen"),
                    )
                    .clicked()
                {
                    let original = original.clone();
                    if profile != self.id {
                        self.save_all()?;
                        self.switch(profile)?;
                    }
                    ensure!(
                        self.w.entries.contains_key(&original),
                        "Bitte die Bewerbung im ursprünglichen Profil öffnen."
                    );
                    self.open_page(Page::Applications);
                    self.select(Some(original));
                    return Ok(false);
                }
            }
            FormOwner::Ambiguous => {
                design::paragraph(
                    ui,
                    "Mehrere Bewerbungen verweisen auf dasselbe Formular. Die Sperre bleibt bestehen. Prüfe den Eingang im Portal und die Bewerbungen in allen Profilen.",
                );
            }
            FormOwner::Missing => {
                check_delivery(ui, false);
                return Ok(false);
            }
            FormOwner::Unassigned => {
                design::badge(ui, "Versandsperre ohne Zuordnung", design::Tone::Warning);
                design::paragraph(
                    ui,
                    "Die Sperre gilt für alle Profile. Nach einem Import, einer Wiederherstellung oder einer Profillöschung kann die ursprüngliche Bewerbung fehlen. Prüfe alle Profile, das Postfach und das Portal. Bei Unsicherheit die Sperre beibehalten.",
                );
                design::hint(ui, address);
                ui.checkbox(
                    &mut self.assist.unsent,
                    "Alle Profile geprüft. Über dieses Formular wurde keine Bewerbung abgesendet.",
                );
                if ui
                    .add_enabled(
                        self.assist.unsent,
                        egui::Button::new("Sperre für alle Profile aufheben"),
                    )
                    .clicked()
                {
                    self.db.clear_unassigned_form(address)?;
                    self.assist.invalidate();
                    self.saved("Versandsperre für alle Profile aufgehoben. Den Status bei Bedarf oben korrigieren.");
                }
                return Ok(false);
            }
        }
        ui.add_enabled(false, egui::Button::new("Sperre aufheben"));
        Ok(false)
    }
}
