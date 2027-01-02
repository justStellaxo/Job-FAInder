//! The applicant copies visible text. No clipboard polling, navigation to a
//! profile service, or database write until the user accepts the preview.

use super::*;
use crate::cv::profile_text::{self, Preview};

pub(in crate::ui) struct Paste {
    owner: i64,
    raw: String,
    review: Option<Review>,
    editing_raw: bool,
    focus: bool,
    problem: String,
}

struct Review {
    preview: Preview,
    name: String,
    auto_name: bool,
    take_contact: bool,
    take_role: bool,
    take_place: bool,
}

impl Paste {
    pub(in crate::ui) fn has_input(&self) -> bool {
        !self.raw.trim().is_empty() || self.review.is_some()
    }
}

impl Review {
    /// A corrected address can contain the old one as a substring. Re-read
    /// the actual header and require another choice for changed fields.
    /// Keep the edited text itself verbatim.
    fn refresh(&mut self) {
        let p = &mut self.preview;
        let (contact, headline, location) = profile_text::parse(&p.text)
            .map(|latest| (latest.contact, latest.headline, latest.location))
            .unwrap_or_default();
        if p.contact != contact {
            self.take_contact = false;
            if self.auto_name {
                self.name = format!("{} {}", contact.first, contact.last)
                    .trim()
                    .to_owned();
            }
            p.contact = contact;
        }
        if p.headline != headline {
            self.take_role = false;
            p.headline = headline;
        }
        if p.location != location {
            self.take_place = false;
            p.location = location;
        }
    }
}

enum Step {
    Wait,
    Preview,
    Edit,
    Accept(Box<Profile>),
    Cancel,
}

fn suggested_role(heading: &str) -> &str {
    let title = heading
        .strip_prefix("Angestellt, ")
        .or_else(|| heading.strip_prefix("Selbstständig, "))
        .unwrap_or(heading);
    let role = [" bei ", " at ", " | ", " · ", " – ", " • "]
        .into_iter()
        .fold(title, |s, mark| s.split_once(mark).map_or(s, |(t, _)| t))
        .trim();
    if role.contains(['@', ':', '/', ',', ';']) || role.chars().count() > 80 {
        return "";
    }
    role
}

fn suggested_place(location: &str) -> &str {
    let town = location.split(',').next().unwrap_or("").trim();
    // A qualified city such as Halle, NRW must not become an ambiguous one.
    let Some(place) = geo::canonical(location) else {
        return "";
    };
    if geo::canonical(town).as_ref() == Some(&place) {
        town
    } else if geo::targets(location).len() == 1 {
        location
    } else {
        ""
    }
}

fn offer_contact(before: &Contact, proposed: &Contact, text: &str) -> Option<(Contact, String)> {
    if [
        (&before.first, &proposed.first),
        (&before.last, &proposed.last),
    ]
    .iter()
    .any(|(old, new)| !old.trim().is_empty() && !new.trim().is_empty() && fold(old) != fold(new))
    {
        return None;
    }
    let mut next = before.clone();
    let mut additions = Vec::new();
    for (field, value) in [
        (&mut next.first, &proposed.first),
        (&mut next.last, &proposed.last),
        (&mut next.street, &proposed.street),
        (&mut next.city, &proposed.city),
        (&mut next.email, &proposed.email),
        (&mut next.phone, &proposed.phone),
        (&mut next.website, &proposed.website),
    ] {
        if field.trim().is_empty() && !value.is_empty() && text.contains(value.as_str()) {
            field.clone_from(value);
            additions.push(value.as_str());
        }
    }
    (!additions.is_empty()).then(|| (next, additions.join(" · ")))
}

/// Keep both the input and the actions within reach even after pasting
/// several screens of text. Each stage has its own cursor and undo history.
fn editor(ui: &mut Ui, label: &str, text: &mut String, focus: &mut bool) -> egui::Response {
    let top = ui.cursor().top();
    let height = (ui.clip_rect().height() * 0.39).clamp(110., 315.);
    let editor = egui::ScrollArea::vertical()
        .drag_to_scroll(false)
        .max_height(height)
        .id_salt(("profile-text", label))
        .show(ui, |ui| {
            let rows = (height / ui.text_style_height(&egui::TextStyle::Body)) as usize;
            text_area_output(ui, label, text, rows.saturating_sub(3).max(3))
        });
    describe_scroll(ui.ctx(), editor.id, label);
    let r = editor.inner.response;
    if std::mem::take(focus) {
        r.request_focus();
        let start = egui::Rect::from_min_size(egui::pos2(r.rect.left(), top), egui::vec2(1., 64.));
        ui.scroll_to_rect(start, None);
    }
    r
}

impl Paste {
    fn input(&mut self, ui: &mut Ui) -> Step {
        design::explanation(
            ui,
            if cfg!(target_os = "macos") {
                tr!(
                    "Open your LinkedIn, XING or Greenhouse profile. Expand every section. Copy the page with ⌘A and ⌘C, then paste here with ⌘V.",
                    "Öffne dein Profil bei LinkedIn, XING oder Greenhouse. Blende alle Abschnitte ein. Mit ⌘A und ⌘C kopierst du die Seite, hier fügst du sie mit ⌘V ein."
                )
            } else {
                tr!(
                    "Open your LinkedIn, XING or Greenhouse profile. Expand every section. Copy the page with Ctrl+A and Ctrl+C, then paste here with Ctrl+V.",
                    "Öffne dein Profil bei LinkedIn, XING oder Greenhouse. Blende alle Abschnitte ein. Mit Strg+A und Strg+C kopierst du die Seite, hier fügst du sie mit Strg+V ein."
                )
            },
        );
        let edited = editor(
            ui,
            tr!("Profile text", "Profiltext"),
            &mut self.raw,
            &mut self.focus,
        )
        .changed();
        if edited {
            self.review = None;
            self.problem.clear();
        } else if self.review.is_some() {
            design::hint(
                ui,
                tr!(
                    "Editing the source text replaces the existing preview and your corrections.",
                    "Änderst du den Ursprungstext, wird die bisherige Vorschau mit deinen Korrekturen ersetzt."
                ),
            );
        }
        let pasted =
            edited && ui.input(|i| i.events.iter().any(|e| matches!(e, egui::Event::Paste(_))));
        let mut step = if pasted { Step::Preview } else { Step::Wait };
        ui.horizontal_wrapped(|ui| {
            if primary(ui, tr!("Preview", "Vorschau")) {
                step = Step::Preview;
            }
            if ui.button(tr!("Cancel", "Abbrechen")).clicked() {
                step = Step::Cancel;
            }
        });
        design::hint(
            ui,
            tr!(
                "You can paste your own resume text. It stays on this computer. Avoid login details or other people’s profiles.",
                "Auch eigener Lebenslauftext ist möglich. Der Text bleibt hier auf dem Rechner. Bitte keine Anmeldedaten oder fremden Profile einfügen."
            ),
        );
        step
    }

    fn prepare(&mut self, name: &str) -> Result<()> {
        if self.review.is_some() {
            self.editing_raw = false;
            self.focus = true;
            return Ok(());
        }
        let preview = profile_text::parse(&self.raw)?;
        self.editing_raw = false;
        let auto_name = name.trim().is_empty();
        let c = &preview.contact;
        let name = if auto_name {
            format!("{} {}", c.first, c.last).trim().to_owned()
        } else {
            name.trim().to_owned()
        };
        self.review = Some(Review {
            preview,
            name,
            auto_name,
            take_contact: false,
            take_place: false,
            take_role: false,
        });
        self.focus = true;
        self.problem.clear();
        Ok(())
    }

    fn render(&mut self, ui: &mut Ui, profile: &Profile, busy: bool) -> Step {
        if self.editing_raw {
            return self.input(ui);
        }
        let review = self.review.as_mut().expect("prepared preview");
        let first = self.owner == 0;
        let p = &mut review.preview;
        design::explanation(
            ui,
            tr_format!(
                "Skipped {} lines. Remove incorrect or unrelated details. Importing the resume confirms its contents.",
                "{} Zeilen ausgelassen. Entferne fremde oder falsche Angaben. Der übernommene Lebenslauf gilt als von dir bestätigt.",
                p.excluded
            ),
        );
        if editor(
            ui,
            tr!("Review resume text", "Lebenslauftext prüfen"),
            &mut p.text,
            &mut self.focus,
        )
        .changed()
        {
            self.problem.clear();
            review.refresh();
        }
        let p = &review.preview;
        if first && field(ui, tr!("Profile name", "Profilname"), &mut review.name) {
            review.auto_name = false;
            self.problem.clear();
        }
        let contact = offer_contact(&profile.contact, &p.contact, &p.text);
        if let Some((_, label)) = &contact {
            ui.checkbox(
                &mut review.take_contact,
                tr_format!("Add contact · {label}", "Kontakt ergänzen · {label}"),
            );
        } else {
            review.take_contact = false;
        }
        let role = suggested_role(&p.headline);
        let place = suggested_place(&p.location);
        if profile.schedule.hours > 0 {
            design::hint(
                ui,
                tr!(
                    "Your scheduled search stays the same.",
                    "Deine geplante Suche bleibt unverändert."
                ),
            );
        }
        if profile.schedule.hours == 0
            && profile.query.trim().is_empty()
            && !role.is_empty()
            && p.text.contains(role)
        {
            ui.checkbox(
                &mut review.take_role,
                tr_format!("Use search role · {role}", "Suchrolle übernehmen · {role}"),
            );
        } else {
            review.take_role = false;
        }
        if profile.schedule.hours == 0
            && profile.region.trim().is_empty()
            && !place.is_empty()
            && p.text.contains(place)
        {
            ui.checkbox(
                &mut review.take_place,
                tr_format!(
                    "Use search location · {place}",
                    "Suchort übernehmen · {place}"
                ),
            );
        } else {
            review.take_place = false;
        }
        let action = if first {
            tr!(
                "Create profile with resume",
                "Profil mit Lebenslauf anlegen"
            )
        } else if !profile.cv.is_empty() || profile.cv_file.is_some() {
            design::paragraph(
                ui,
                tr!(
                    "Replaces your resume and original file. Keeps existing skills, drafts, attachments and submitted versions.",
                    "Ersetzt den Lebenslauf und die zugehörige Originaldatei. Bisherige Kenntnisse, Entwürfe, Anlagen und versandte Fassungen bleiben erhalten."
                ),
            );
            tr!("Replace resume with text", "Lebenslauf durch Text ersetzen")
        } else {
            tr!("Use as resume", "Als Lebenslauf übernehmen")
        };
        if busy {
            design::hint(
                ui,
                tr!(
                    "Text stays here until the current task finishes.",
                    "Der Text bleibt hier, bis die laufende Aufgabe abgeschlossen ist."
                ),
            );
        }
        ui.horizontal_wrapped(|ui| {
            if ui.add_enabled_ui(!busy, |ui| primary(ui, action)).inner {
                let mut next = Box::new(profile.clone());
                next.cv = p.text.trim().into();
                if first {
                    next.name = review.name.trim().into();
                }
                if review.take_contact
                    && let Some((contact, _)) = contact
                {
                    next.contact = contact;
                }
                if review.take_role {
                    next.query = role.into();
                }
                if review.take_place {
                    next.region = place.into();
                }
                if review.take_role || review.take_place {
                    next.focus_search(review.take_place);
                }
                return Step::Accept(next);
            }
            if ui.button(tr!("Edit input", "Eingabe bearbeiten")).clicked() {
                return Step::Edit;
            }
            if ui.button(tr!("Discard", "Verwerfen")).clicked() {
                return Step::Cancel;
            }
            Step::Wait
        })
        .inner
    }
}

impl App {
    pub(in crate::ui) fn profile_text_button(&mut self, ui: &mut Ui) -> bool {
        if !ui
            .add_enabled(
                self.pending.is_none(),
                egui::Button::new(tr!("Paste profile", "Profil einfügen")),
            )
            .on_hover_text(tr!(
                "Review text copied from LinkedIn, XING or Greenhouse",
                "Kopierten Text von LinkedIn, XING oder Greenhouse prüfen"
            ))
            .clicked()
        {
            return false;
        }
        self.profile_text = Some(Box::new(Paste {
            owner: self.id,
            raw: String::new(),
            review: None,
            editing_raw: true,
            focus: true,
            problem: String::new(),
        }));
        self.forget_editors = true;
        true
    }

    pub(in crate::ui) fn profile_text_page(&mut self, ui: &mut Ui) -> Result<()> {
        let mut input = self.profile_text.take().expect("active profile import");
        ensure!(
            input.owner == self.id,
            tr!(
                "This preview belongs to another profile.",
                "Die Vorschau gehört zu einem anderen Profil."
            )
        );
        if !input.editing_raw
            && let Some(review) = &input.review
        {
            design::title(
                ui,
                &tr_format!("{} · Preview", "{} · Vorschau", review.preview.source),
            );
        } else {
            design::title(ui, tr!("Paste profile", "Profil einfügen"));
        }
        let step = design::surface(ui, |ui| input.render(ui, &self.w.profile, self.busy()));
        let result = match step {
            Step::Wait => Ok(()),
            Step::Edit => {
                input.editing_raw = true;
                input.problem.clear();
                input.focus = true;
                self.forget_editors = true;
                Ok(())
            }
            Step::Preview => input.prepare(&self.new_name),
            Step::Accept(profile) => match self.accept_profile_text(*profile) {
                Ok(()) => return Ok(()),
                Err(err) => Err(err),
            },
            Step::Cancel => {
                self.forget_editors = true;
                self.focus_content = Some(PageFocus::First);
                return Ok(());
            }
        };
        if let Err(error) = result {
            input.problem = error.to_string();
        }
        if !input.problem.is_empty() {
            let alert = ui.colored_label(ui.visuals().error_fg_color, &input.problem);
            ui.ctx()
                .accesskit_node_builder(alert.id, |node| node.set_live(accesskit::Live::Assertive));
        }
        self.profile_text = Some(input);
        Ok(())
    }

    fn accept_profile_text(&mut self, profile: Profile) -> Result<()> {
        self.settled()?;
        profile_text::validate(&profile.cv)?;
        if self.id == 0 {
            let id = self.db.create(&profile)?;
            self.switch(id)?;
            self.reminders.show_others = false;
        } else {
            let changed =
                profile.query != self.w.profile.query || profile.region != self.w.profile.region;
            self.db
                .replace_profile_cv(self.id, &mut self.w, profile, None)?;
            if changed {
                self.view.reset_results();
            }
        }
        self.cv_replaced();
        self.saved(tr!("Profile text imported", "Profiltext übernommen"));
        self.focus_content = Some(PageFocus::First);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn suggesting_a_city_preserves_the_country_and_needed_qualifiers() {
        for (text, expected) in [
            ("Vienna, VA, USA", ""),
            ("Wien, USA", ""),
            ("Vienna, Austria", "Vienna"),
            ("Köln, Deutschland", "Köln"),
            ("Halle, NRW", "Halle, NRW"),
            ("Frankfurt", ""),
        ] {
            assert_eq!(suggested_place(text), expected, "{text}");
        }
    }
}
