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
                    .map_or(tr!("another profile", "anderem Profil"), |(_, name)| {
                        name.as_str()
                    });
                design::badge(
                    ui,
                    tr!("Form already used", "Formular bereits verwendet"),
                    design::Tone::Warning,
                );
                design::paragraph(
                    ui,
                    tr_format!(
                        "This block belongs to another application in profile “{name}”. Check submission there. This job remains unchanged.",
                        "Die Versandsperre gehört zu einer anderen Bewerbung im Profil „{name}“. Prüfe dort den Versand. Diese Stelle bleibt unverändert."
                    ),
                );
                if ui
                    .add_enabled(
                        !self.busy(),
                        egui::Button::new(tr!(
                            "Open original application",
                            "Ursprüngliche Bewerbung öffnen"
                        )),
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
                        tr!(
                            "Open the application in the original profile.",
                            "Bitte die Bewerbung im ursprünglichen Profil öffnen."
                        )
                    );
                    self.open_page(Page::Applications);
                    self.select(Some(original));
                    return Ok(false);
                }
            }
            FormOwner::Ambiguous => {
                design::paragraph(
                    ui,
                    tr!(
                        "Multiple applications link to the same form. Submission remains blocked. Check the portal and all profiles for confirmation.",
                        "Mehrere Bewerbungen verweisen auf dasselbe Formular. Die Sperre bleibt bestehen. Prüfe den Eingang im Portal und die Bewerbungen in allen Profilen."
                    ),
                );
            }
            FormOwner::Missing => {
                check_delivery(ui, false);
                return Ok(false);
            }
            FormOwner::Unassigned => {
                design::badge(
                    ui,
                    tr!("Unmatched submission block", "Versandsperre ohne Zuordnung"),
                    design::Tone::Warning,
                );
                design::paragraph(
                    ui,
                    tr!(
                        "Submission is blocked for all profiles. Importing, restoring or deleting profiles may remove the original application. Check all profiles, your inbox and the portal. Keep the block if unsure.",
                        "Die Sperre gilt für alle Profile. Nach einem Import, einer Wiederherstellung oder einer Profillöschung kann die ursprüngliche Bewerbung fehlen. Prüfe alle Profile, das Postfach und das Portal. Bei Unsicherheit die Sperre beibehalten."
                    ),
                );
                design::hint(ui, address);
                ui.checkbox(
                    &mut self.assist.unsent,
                    tr!("All profiles checked. No application was submitted using this form.", "Alle Profile geprüft. Über dieses Formular wurde keine Bewerbung abgesendet."),
                );
                if ui
                    .add_enabled(
                        self.assist.unsent,
                        egui::Button::new(tr!(
                            "Unblock for all profiles",
                            "Sperre für alle Profile aufheben"
                        )),
                    )
                    .clicked()
                {
                    self.db.clear_unassigned_form(address)?;
                    self.assist.invalidate();
                    self.saved(tr!("Submission unblocked for all profiles. Correct the status above if needed.", "Versandsperre für alle Profile aufgehoben. Den Status bei Bedarf oben korrigieren."));
                }
                return Ok(false);
            }
        }
        ui.add_enabled(false, egui::Button::new(tr!("Unblock", "Sperre aufheben")));
        Ok(false)
    }
}
