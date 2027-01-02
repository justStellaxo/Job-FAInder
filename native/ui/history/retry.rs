use super::*;

/// Retrying a failed service can disclose today's search terms to a service
/// which has since been deselected. A one-off choice never changes the profile.
pub(super) struct Retry {
    index: usize,
    trigger: egui::Id,
    reveal: bool,
    sources: Vec<Source>,
    query: String,
    region: String,
}

fn external(source: &Source) -> bool {
    matches!(source.name.as_str(), "SearXNG" | "Adzuna")
}

fn recipients(ui: &mut Ui, profile: &Profile, sources: &[Source]) {
    if !sources.iter().any(external) {
        return;
    }
    let titles = sources::terms(&profile.query)
        .take(sources::TITLES)
        .collect::<Vec<_>>()
        .join(", ");
    if titles.is_empty() {
        design::hint(
            ui,
            tr!(
                "Enter a role on the Search page before retrying.",
                "Trage vor der Wiederholung auf der Suchseite eine Rolle ein."
            ),
        );
        return;
    }
    let details = |location: &str| {
        if location.trim().is_empty() {
            titles.clone()
        } else {
            format!("{titles} · {location}")
        }
    };
    if sources.iter().any(|s| s.name == "SearXNG") {
        design::hint(
            ui,
            tr_format!(
                "On retry, SearXNG forwards this to search engines · {}",
                "SearXNG gibt bei Wiederholung an Suchmaschinen weiter · {}",
                details(&profile.region)
            ),
        );
    }
    for source in sources.iter().filter(|s| s.name == "Adzuna") {
        let place = sources::places(&profile.region)
            .first()
            .copied()
            .unwrap_or_default();
        design::hint(
            ui,
            tr_format!(
                "On retry, {} receives your credentials and search details · {}",
                "{} erhält bei Wiederholung deine Zugangsdaten und Suchangaben · {}",
                source.label(),
                details(place)
            ),
        );
    }
}

impl State {
    pub(in crate::ui) fn cancel_retry(&mut self) {
        self.retry = None;
    }

    pub(super) fn retry(
        &mut self,
        ui: &mut Ui,
        profile: &Profile,
        index: usize,
        failed: &[Source],
        idle: bool,
    ) -> Option<Vec<Source>> {
        let all = ui.add_enabled(
            idle,
            egui::Button::new(tr!(
                "Retry missing sources with current profile",
                "Fehlende Quellen mit aktuellem Profil wiederholen"
            ))
            .wrap(),
        );
        let single = retry_one(ui, failed, idle);
        let picked = if all.clicked() {
            Some((failed.to_vec(), all.id))
        } else {
            single.map(|(source, id)| (vec![source], id))
        };
        let pending = self
            .retry
            .as_mut()
            .filter(|retry| retry.index == index && picked.is_none());
        if let Some(retry) = pending {
            let removed = retry
                .sources
                .iter()
                .filter(|s| external(s) && !profile.sources.contains(s))
                .map(Source::label)
                .collect::<Vec<_>>();
            if !idle
                || retry.query != profile.query
                || retry.region != profile.region
                || !retry.sources.iter().all(|s| failed.contains(s))
                || removed.is_empty()
            {
                self.cancel_retry();
                return None;
            }
            let warning = ui.label(
                design::bold(
                    ui,
                    tr_format!(
                        "Currently unselected · {}",
                        "Derzeit nicht ausgewählt · {}",
                        removed.join(", ")
                    ),
                    17.,
                )
                .color(ui.visuals().warn_fg_color),
            );
            announce(&warning, accesskit::Live::Polite);
            recipients(ui, profile, &retry.sources);
            design::hint(
                ui,
                tr!(
                    "Allow for this run only? Your selected sources won’t change.",
                    "Nur für diesen Lauf erlauben? Deine Quellenauswahl bleibt unverändert."
                ),
            );
            let mut answer = None;
            ui.horizontal_wrapped(|ui| {
                let cancel = ui.button(tr!("Don’t retry", "Nicht wiederholen"));
                if std::mem::take(&mut retry.reveal) {
                    cancel.request_focus();
                    cancel.scroll_to_me(None);
                }
                if cancel.clicked() {
                    ui.memory_mut(|m| m.request_focus(retry.trigger));
                    ui.ctx()
                        .request_discard("Return to the search retry button");
                    answer = Some(false);
                }
                if ui
                    .button(tr!("Retry once", "Einmalig wiederholen"))
                    .clicked()
                {
                    answer = Some(true);
                }
            });
            return answer.and_then(|allow| self.retry.take().filter(|_| allow).map(|p| p.sources));
        }
        recipients(ui, profile, failed);
        let (sources, trigger) = picked?;
        self.cancel_retry();
        if sources
            .iter()
            .any(|s| external(s) && !profile.sources.contains(s))
        {
            self.retry = Some(Retry {
                index,
                sources,
                trigger,
                reveal: true,
                query: profile.query.clone(),
                region: profile.region.clone(),
            });
            // Lay out the prompt before drawing the next frame so keyboard
            // focus can follow it even in a short, magnified window.
            ui.ctx().request_discard("Show search retry confirmation");
            None
        } else {
            Some(sources)
        }
    }
}

fn retry_one(ui: &mut Ui, failed: &[Source], idle: bool) -> Option<(Source, egui::Id)> {
    if failed.len() < 2 {
        return None;
    }
    let mut again = None;
    let mut buttons = |ui: &mut Ui| {
        ui.horizontal_wrapped(|ui| {
            for source in failed {
                let label = tr_format!("Retry {} only", "Nur {} wiederholen", source.label());
                let choice = ui.add_enabled(idle, egui::Button::new(label).wrap());
                if choice.clicked() {
                    again = Some((source.clone(), choice.id));
                }
            }
        });
    };
    if failed.len() <= 3 {
        buttons(ui);
    } else {
        ui.collapsing(
            tr!("Retry one source", "Einzelne Quelle wiederholen"),
            buttons,
        );
    }
    again
}
