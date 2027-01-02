//! Proof of applications per month and simple figures. Nothing is sent.

use super::details::{Section, sent};
use super::*;
use crate::store::{MONTHLY_REPORT as HEADER, table};
use std::collections::BTreeMap;

#[derive(Default)]
pub(super) struct State {
    /// "12/2026"; empty shows all months.
    month: String,
    /// The newest month is chosen once per profile.
    basis: i64,
    gap_page: usize,
    pub(super) opened: bool,
    editing: Option<Edit>,
}

/// Coalesce typing in one field into one history item, still saving every edit.
struct Edit {
    id: egui::Id,
    index: usize,
    before: String,
}

impl State {
    pub(super) fn leave_details(&mut self) {
        self.opened = false;
        self.editing = None;
    }

    pub(super) fn back_label(&self) -> Option<String> {
        self.opened.then(|| {
            if self.month.is_empty() {
                tr!("← Report · All months", "← Zum Nachweis · Alle Monate").into()
            } else {
                tr_format!("← Back to report · {}", "← Zum Nachweis · {}", self.month)
            }
        })
    }
}

/// An unclear submission is no application yet.
fn counts(e: &Entry) -> bool {
    sent(&e.status) && e.status != "Versand prüfen" && posting(e).source != "Demo"
}

fn month(e: &Entry) -> Option<String> {
    Some(details::date(&e.applied_on)?.format("%m/%Y").to_string())
}

/// A later refresh must not rewrite the posting the applicant actually answered.
pub(super) fn posting(e: &Entry) -> &Job {
    e.applied_job.as_ref().unwrap_or(&e.job)
}

fn original_company(e: &Entry) -> Option<&str> {
    posting(e).employer_name(e.board.as_ref())
}

fn company(e: &Entry) -> Option<&str> {
    match e.proof_company.trim() {
        "" => original_company(e),
        name => Some(name),
    }
}

fn title(e: &Entry) -> Option<&str> {
    match (e.proof_title.trim(), posting(e).title.trim()) {
        ("", "") if e.initiative => Some(tr!("Speculative application", "Initiativbewerbung")),
        ("", "") => None,
        ("", original) => Some(original),
        (value, _) => Some(value),
    }
}

/// Where the job was found. Empty if the user has to add it.
fn origin(e: &Entry) -> &str {
    if !e.origin.is_empty() {
        &e.origin
    } else if e.initiative {
        tr!("Direct outreach", "Eigeninitiative")
    } else if posting(e).source == "Manuell" {
        ""
    } else {
        crate::language::label(&posting(e).source)
    }
}

fn result(e: &Entry) -> &str {
    match e.status.as_str() {
        "Beworben" => tr!("No reply yet", "Noch keine Antwort"),
        status => crate::language::label(status),
    }
}

/// The first item in the hint is the first field reached when opening it.
fn missing_fields(e: &Entry) -> impl Iterator<Item = (&'static str, Section)> {
    [
        (
            tr!("Application date", "Bewerbungsdatum"),
            Section::ProofDate,
            details::date(&e.applied_on).is_none(),
        ),
        (
            tr!("Employer", "Arbeitgeber"),
            Section::ProofEmployer,
            company(e).is_none(),
        ),
        (
            tr!("Job", "Stelle"),
            Section::ProofTitle,
            title(e).is_none(),
        ),
        (
            tr!("Application method", "Bewerbungsweg"),
            Section::ProofChannel,
            e.channel.trim().is_empty(),
        ),
        (
            tr!("Listing", "Fundort"),
            Section::ProofOrigin,
            origin(e).trim().is_empty(),
        ),
    ]
    .into_iter()
    .filter_map(|(name, target, empty)| empty.then_some((name, target)))
}

fn missing(e: &Entry) -> Vec<&'static str> {
    missing_fields(e).map(|(name, _)| name).collect()
}

/// Applications of a month in order of their date.
fn chosen<'a>(w: &'a Workspace, wanted: &str) -> Vec<(&'a String, &'a Entry)> {
    let mut list: Vec<_> = w
        .entries
        .iter()
        .filter(|(_, e)| counts(e))
        .filter(|(_, e)| wanted.is_empty() || month(e).as_deref() == Some(wanted))
        .collect();
    list.sort_by_key(|(_, e)| (details::date(&e.applied_on), company(e)));
    list
}

fn cells(e: &Entry) -> [String; HEADER.len()] {
    let date = details::date(&e.applied_on);
    let job = posting(e);
    [
        date.map_or(String::new(), |d| d.format("%d.%m.%Y").to_string()),
        company(e)
            .unwrap_or(tr!("Not specified", "Keine Angabe"))
            .into(),
        title(e)
            .unwrap_or(tr!("Not specified", "Keine Angabe"))
            .into(),
        job.location.clone(),
        crate::language::label(&e.channel).into(),
        origin(e).into(),
        result(e).into(),
        crate::language::label(&job.source).into(),
        job.url.clone(),
        sources::export_credit(&job.source),
    ]
}

/// The same literal fields and record boundaries for Word and PDF.
fn report_fields(name: &str, wanted: &str, list: &[(&String, &Entry)]) -> Vec<cv::Block> {
    use cv::{Block, Layout, Style};
    use unicode_normalization::UnicodeNormalization;
    let field = |style, value: &str| Block {
        style,
        gap: style == Style::Body,
        text: value
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ")
            .nfc()
            .collect(),
        layout: Layout::Field,
    };
    let period = if wanted.is_empty() {
        tr!("all months", "alle Monate")
    } else {
        wanted
    };
    let mut fields = vec![field(
        Style::Heading(1),
        &tr_format!(
            "My applications, {period}",
            "Übersicht meiner Bewerbungen, {period}"
        ),
    )];
    if !name.trim().is_empty() {
        fields.push(field(Style::Body, name));
    }
    fields.push(field(
        Style::Body,
        &tr_format!("Count: {}", "Anzahl: {}", list.len()),
    ));
    fields.push(field(
        Style::Body,
        &tr_format!(
            "As of {}",
            "Stand: {}",
            chrono::Local::now().format("%d.%m.%Y")
        ),
    ));
    for (_, e) in list {
        let [date, company, title, rest @ ..] = cells(e);
        let date = if date.is_empty() {
            tr!("No date", "Ohne Datum")
        } else {
            &date
        };
        let start = fields.len();
        fields.push(field(Style::Heading(3), &format!("{date}, {title}")));
        fields.push(field(
            Style::Bullet,
            &tr_format!("Employer: {company}", "Arbeitgeber: {company}"),
        ));
        for (label, value) in HEADER[3..].iter().zip(&rest) {
            if !value.trim().is_empty() {
                fields.push(field(
                    Style::Bullet,
                    &format!("{}: {value}", crate::language::label(label)),
                ));
            }
        }
        let last = fields.len() - 1;
        for paragraph in &mut fields[start..last] {
            paragraph.layout = Layout::WithNextField;
        }
    }
    fields
}

#[derive(Default, Debug, PartialEq)]
struct Figures {
    applications: usize,
    answers: usize,
    interviews: usize,
}

/// Follow only status changes, never free text ending in an arrow and a status.
/// A correction back to the application or an earlier step resets its outcomes.
fn outcome(e: &Entry) -> (bool, bool) {
    let mut changes = Vec::new();
    for event in &e.activity {
        let undone = event.text.strip_prefix("Rückgängig: ");
        let Some((from, to)) = undone.unwrap_or(&event.text).split_once(" → ") else {
            continue;
        };
        if !STAGES.contains(&from) || !STAGES.contains(&to) {
            continue;
        }
        if undone.is_some() && changes.last() == Some(&(to, from)) {
            changes.pop();
        } else {
            changes.push((from, to));
        }
    }
    let mut result = (false, false);
    for status in changes
        .into_iter()
        .map(|(_, to)| to)
        .chain([e.status.as_str()])
    {
        match status {
            "Gespräch" => result = (true, true),
            "Absage" | "Angebot" => result.0 = true,
            "Beworben" | "Versand prüfen" | "Keine Antwort" => result = (false, false),
            other if !sent(other) => result = (false, false),
            _ => (),
        }
    }
    result
}

fn figures<'a>(list: impl Iterator<Item = (String, &'a Entry)>) -> BTreeMap<String, Figures> {
    let mut all: BTreeMap<String, Figures> = BTreeMap::new();
    for (group, e) in list {
        let f = all.entry(group).or_default();
        let (answer, interview) = outcome(e);
        f.applications += 1;
        f.answers += usize::from(answer);
        f.interviews += usize::from(interview);
    }
    all
}

fn supplement(
    ui: &mut Ui,
    e: &mut Entry,
    label: &str,
    value: fn(&mut Entry) -> &mut String,
    editing: &mut Option<Edit>,
) -> bool {
    let input = value(e);
    let mut text = std::borrow::Cow::Borrowed(input.as_str());
    let name = ui.label(design::bold(ui, label, 16.)).id;
    let response = ui
        .add(
            egui::TextEdit::singleline(&mut text)
                .id_salt(label)
                .margin(egui::Margin::symmetric(10, 7))
                .desired_width(f32::INFINITY),
        )
        .labelled_by(name);
    let changed = response.changed() && text.as_ref() != input.as_str();
    if changed {
        let next = text.into_owned();
        let after = next.trim().to_owned();
        let prior = std::mem::replace(input, next);
        let before = match editing.take() {
            Some(edit) if edit.id == response.id && edit.index + 1 == e.activity.len() => {
                e.activity.pop();
                edit.before
            }
            _ => prior.trim().to_owned(),
        };
        if before != after {
            *editing = Some(Edit {
                id: response.id,
                index: e.activity.len(),
                before: before.clone(),
            });
            let old = if before.is_empty() {
                tr!("unspecified", "ohne Angabe")
            } else {
                &before
            };
            let new = if after.is_empty() {
                tr!("unspecified", "ohne Angabe")
            } else {
                &after
            };
            details::log(
                e,
                tr_format!(
                    "{label} · from “{old}” to “{new}”",
                    "{label} · von „{old}“ auf „{new}“"
                ),
            );
        }
    }
    if !response.has_focus() && editing.as_ref().is_some_and(|edit| edit.id == response.id) {
        *editing = None;
    }
    changed
}

/// The ordinary application and the monthly proof edit the same saved fields.
/// Display them just once, beside the proof supplements when coming from there.
pub(super) fn application_fields(
    ui: &mut Ui,
    e: &mut Entry,
    request: Option<Section>,
    application: &str,
    undo: &mut Option<Undo>,
) -> bool {
    let mut changed = false;
    if sent(&e.status) {
        let columns = if ui.available_width() < 420. { 1 } else { 2 };
        ui.columns(columns, |cols| {
            changed |= Section::ProofDate.show(&mut cols[0], request, |ui| {
                let edited = keyed_field(
                    ui,
                    ("applied", application),
                    tr!("Applied on (YYYY-MM-DD)", "Beworben am (JJJJ-MM-TT)"),
                    &mut e.applied_on,
                );
                if edited
                    && let Some(previous) = undo
                    && previous.key == application
                {
                    previous.automatic_date = None;
                }
                edited
            });
            changed |= Section::ProofChannel.show(&mut cols[columns - 1], request, |ui| {
                keyed_field(
                    ui,
                    ("channel", application),
                    tr!(
                        "How you applied, e.g. email or job board",
                        "Bewerbungsweg, z. B. E-Mail oder Portal"
                    ),
                    &mut e.channel,
                )
            });
            changed |= Section::ProofOrigin.show(&mut cols[0], request, |ui| {
                keyed_field(
                    ui,
                    ("origin", application),
                    tr!(
                        "Source, e.g. job board, flyer or referral",
                        "Fundort, z. B. Portal, Aushang oder Empfehlung"
                    ),
                    &mut e.origin,
                )
            });
        });
    }
    if !e.applied_on.is_empty() && details::date(&e.applied_on).is_none() {
        ui.colored_label(
            Color32::DARK_RED,
            tr!(
                "Check application date, e.g. 2027-01-15.",
                "Bewerbungsdatum: Datum prüfen, z. B. 2027-01-15."
            ),
        );
    }
    changed
}

/// Keep the same fields as the export. Put the result beside the link
/// and keep long source credits and URLs in the wrapping description.
fn report_row(ui: &mut Ui, entry: &Entry) -> bool {
    let mut open = false;
    results::posting_row(ui, company(entry), |ui| {
        let [date, company, title, rest @ ..] = cells(entry);
        let date = if date.is_empty() {
            tr!("No date", "Ohne Datum")
        } else {
            &date
        };
        ui.horizontal_wrapped(|ui| {
            open = design::link(ui, &format!("{date} · {title} · {company}")).clicked();
            let tone = if matches!(entry.status.as_str(), "Angebot" | "Gespräch") {
                design::Tone::Success
            } else {
                design::Tone::Neutral
            };
            design::badge(
                ui,
                tr_format!("Result: {}", "Ergebnis: {}", result(entry)),
                tone,
            );
        });
        let info: Vec<_> = HEADER[3..]
            .iter()
            .zip(&rest)
            // The source is already displayed under “Fundort” when both
            // values match. Keep the two original columns in every export.
            .filter(|(label, value)| {
                **label != "Ergebnis"
                    && !value.trim().is_empty()
                    && !(**label == "Quelle" && value.as_str() == origin(entry))
            })
            .map(|(label, value)| format!("{}: {value}", crate::language::label(label)))
            .collect();
        if !info.is_empty() {
            design::explanation(ui, info.join("  ·  "));
        }
        if !entry.proof_title.trim().is_empty() || !entry.proof_company.trim().is_empty() {
            design::hint(
                ui,
                tr!(
                    "Includes your additions to the report.",
                    "Enthält eigene Ergänzungen für den Nachweis."
                ),
            );
        }
    });
    open
}

impl App {
    /// Called only on the exact application opened from the monthly proof.
    pub(super) fn proof_fields(&mut self, ui: &mut Ui, key: &str) -> Result<bool> {
        if !self.report.opened || self.detail.related.is_some() {
            return Ok(false);
        }
        let e = self.w.entries.get_mut(key).unwrap();
        if e.status == "Versand prüfen" {
            design::badge(
                ui,
                tr!("Submission unclear", "Versand ungeklärt"),
                design::Tone::Warning,
            );
            ui.label(tr!("Check your email or application portal for confirmation. Change status only when sure. Do not resubmit.", "Prüfe den Eingang im Postfach oder im Bewerbungsportal. Ändere den Status erst, wenn du sicher bist. Sende die Bewerbung nicht erneut."));
        }
        if !counts(e) {
            return Ok(false);
        }
        let employer = original_company(e).is_none() || !e.proof_company.is_empty();
        let role =
            (!e.initiative && posting(e).title.trim().is_empty()) || !e.proof_title.is_empty();
        let request = self.detail.request;
        let mut changed = false;
        ui.push_id(("proof", self.id, key), |ui| {
            ui.separator();
            design::section(ui, tr!("Report details", "Angaben für den Nachweis"));
            if employer || role {
                design::hint(ui, tr!("Company and job additions are saved in history. The original listing stays unchanged.", "Ergänzungen zu Firma und Stelle werden im Verlauf gespeichert. Die ursprüngliche Anzeige bleibt unverändert."));
            }
            if employer {
                changed |= Section::ProofEmployer.show(ui, request, |ui| {
                    supplement(ui, e, tr!("Employer on report", "Arbeitgeber im Nachweis"), |e| &mut e.proof_company, &mut self.report.editing)
                });
            }
            if role {
                changed |= Section::ProofTitle.show(ui, request, |ui| {
                    supplement(ui, e, tr!("Job title on report", "Stellentitel im Nachweis"), |e| &mut e.proof_title, &mut self.report.editing)
                });
            }
            changed |= application_fields(ui, e, request, key, &mut self.undo);
            ui.separator();
        });
        if changed {
            self.approved = false;
            self.save_typing(ui.ctx(), Some(key))?;
        }
        Ok(true)
    }

    pub(super) fn report(&mut self, ui: &mut Ui) -> Result<()> {
        design::title(ui, tr!("Application report", "Nachweis der Bewerbungen"));
        design::surface(ui, |ui| self.report_contents(ui))
    }

    fn report_contents(&mut self, ui: &mut Ui) -> Result<()> {
        const DISCLAIMER: &str = "Eigene Übersicht aus den Einträgen dieses Profils. Welche Form eine Behörde verlangt, bitte dort erfragen.";
        ui.spacing_mut().item_spacing.y = 6.;
        let mut months: Vec<_> = self
            .w
            .entries
            .values()
            .filter(|e| counts(e))
            .filter_map(|e| details::date(&e.applied_on))
            .map(|d| d.format("%Y%m %m/%Y").to_string())
            .collect();
        months.sort();
        months.dedup();
        let months: Vec<_> = months.iter().rev().map(|s| &s[7..]).collect();
        if self.report.basis != self.id {
            self.report = State {
                month: months.first().map_or(String::new(), |m| m.to_string()),
                basis: self.id,
                ..Default::default()
            };
        }
        // Undated applications and unclear submissions still need their own links.
        let empty = months.is_empty()
            && !self
                .w
                .entries
                .values()
                .any(|e| sent(&e.status) && posting(e).source != "Demo");
        if empty {
            self.report.month.clear();
            design::section(
                ui,
                tr!(
                    "No confirmed applications yet",
                    "Noch keine bestätigte Bewerbung"
                ),
            );
            design::paragraph(
                ui,
                tr!(
                    "Mark a submitted application as “Applied” to see it here.",
                    "Markiere eine versandte Bewerbung als „Beworben“. Dann erscheint sie hier."
                ),
            );
        } else {
            design::explanation(ui, crate::language::label(DISCLAIMER));
        }
        let mut applications = false;
        let previous = self.report.month.clone();
        let list = ui
            .horizontal_wrapped(|ui| {
                results::choice(
                    ui,
                    tr!("Month", "Monat"),
                    tr!("All months", "Alle Monate"),
                    &mut self.report.month,
                    months.into_iter(),
                );
                let list = chosen(&self.w, &self.report.month);
                if empty {
                    applications =
                        design::primary(ui, tr!("View applications", "Bewerbungen ansehen"));
                } else if !list.is_empty() {
                    ui.label(design::bold(
                        ui,
                        counted(
                            list.len(),
                            tr!("Application", "Bewerbung"),
                            tr!("Applications", "Bewerbungen"),
                        ),
                        20.,
                    ));
                }
                list
            })
            .inner;
        let wanted = &self.report.month;
        if *wanted != previous {
            self.report.gap_page = 0;
        }
        let mut open = None;
        let mut request = None;
        // Without a date an application belongs to no month and would go unnoticed.
        let gaps: Vec<_> = self
            .w
            .entries
            .iter()
            .filter(|(_, e)| counts(e))
            .filter(|(_, e)| wanted.is_empty() || month(e).is_none_or(|m| m == *wanted))
            .map(|(k, e)| (k, e, missing(e)))
            .filter(|(.., gaps)| !gaps.is_empty())
            .collect();
        let undated = if wanted.is_empty() {
            0
        } else {
            gaps.iter().filter(|(_, e, _)| month(e).is_none()).count()
        };
        if gaps.len() > undated {
            ui.label(
                design::bold(
                    ui,
                    tr!(
                        "Some report details are missing.",
                        "Der Nachweis enthält unvollständige Angaben."
                    ),
                    16.,
                )
                .color(ui.visuals().warn_fg_color),
            );
        }
        if undated > 0 {
            design::hint(
                ui,
                tr!(
                    "Applications without a valid date appear only under “All months”. Add dates below.",
                    "Bewerbungen ohne gültiges Datum erscheinen nur unter „Alle Monate“. Unten kannst du das Datum ergänzen."
                ),
            );
        }
        let unclear: Vec<_> = self
            .w
            .entries
            .iter()
            .filter(|(_, e)| e.status == "Versand prüfen" && posting(e).source != "Demo")
            .collect();
        if !unclear.is_empty() {
            let count = unclear.len();
            ui.colored_label(
                ui.visuals().warn_fg_color,
                tr_format!(
                    "{} with unconfirmed submission {} excluded.",
                    "{} mit ungeklärtem Versand {} nicht enthalten.",
                    counted(
                        count,
                        tr!("Application", "Bewerbung"),
                        tr!("Applications", "Bewerbungen")
                    ),
                    if count == 1 {
                        tr!("is", "ist")
                    } else {
                        tr!("are", "sind")
                    }
                ),
            );
        }
        let mut message = None;
        if !list.is_empty() {
            let file = tr_format!(
                "Applications-{}",
                "Bewerbungen-{}",
                wanted.replace('/', "-")
            );
            let file = file.trim_end_matches('-');
            ui.horizontal_wrapped(|ui| -> Result<()> {
                if ui
                    .button(tr!("Save as CSV", "Als Tabelle (CSV) speichern"))
                    .clicked()
                    && let Some(path) = self
                        .dialog
                        .clone()
                        .add_filter(tr!("CSV file", "CSV-Tabelle"), &["csv"])
                        .set_file_name(format!("{file}.csv"))
                        .save_file()
                {
                    data::write_csv(
                        &path,
                        &table(
                            HEADER.map(crate::language::label),
                            list.iter().map(|(_, e)| cells(e)),
                        ),
                    )?;
                    message = Some(tr!("Summary saved as CSV", "Übersicht als CSV gespeichert"));
                }
                for (label, kind, extension) in [
                    (tr!("Save as PDF", "Als PDF speichern"), "PDF", "pdf"),
                    (
                        tr!("Save as Word file", "Als Word-Datei speichern"),
                        "Word",
                        "docx",
                    ),
                ] {
                    if ui.button(label).clicked()
                        && let Some(path) = self
                            .dialog
                            .clone()
                            .add_filter(kind, &[extension])
                            .set_file_name(format!("{file}.{extension}"))
                            .save_file()
                    {
                        let c = &self.w.profile.contact;
                        let name = format!("{} {}", c.first, c.last);
                        let fields = report_fields(&name, wanted, &list);
                        cv::export_as(&path, extension, cv::Content::Report(fields))?;
                        message = Some(tr!("Summary saved", "Übersicht gespeichert"));
                    }
                }
                Ok(())
            })
            .inner?;
        }
        let demos = self
            .w
            .entries
            .values()
            .filter(|e| sent(&e.status) && posting(e).source == "Demo")
            .count();
        if demos > 0 {
            design::hint(
                ui,
                tr_format!(
                    "{} from the offline demo {} excluded from the report.",
                    "{} aus der Offline-Demo {} im Nachweis nicht mit.",
                    counted(
                        demos,
                        tr!("Example", "Beispiel"),
                        tr!("Examples", "Beispiele")
                    ),
                    if demos == 1 {
                        tr!("is", "zählt")
                    } else {
                        tr!("are", "zählen")
                    }
                ),
            );
        }
        if empty {
            design::explanation(ui, crate::language::label(DISCLAIMER));
            if applications {
                self.navigate(Page::Applications, true);
            }
            return Ok(());
        }
        if !unclear.is_empty() {
            ui.separator();
            // These have no confirmed month. Open the exact entry even when
            // another application to the same job has already been confirmed.
            let mut links = |ui: &mut Ui| {
                for (key, e) in &unclear {
                    let text = tr_format!(
                        "Check submission · {} · {} · {}",
                        "Versand prüfen · {} · {} · {}",
                        title(e).unwrap_or(tr!("No job title", "Ohne Stellentitel")),
                        company(e).unwrap_or(tr!("Not specified", "Keine Angabe")),
                        posting(e).source,
                    );
                    if design::link(ui, &text).clicked() {
                        open = Some((*key).clone());
                    }
                }
            };
            if unclear.len() == 1 {
                links(ui);
            } else {
                egui::CollapsingHeader::new(tr!("Check submission", "Versand prüfen"))
                    .id_salt(("unclear", self.id))
                    .show(ui, links);
            }
        }
        const PAGE: usize = 20;
        let pages = gaps.len().div_ceil(PAGE);
        let page = &mut self.report.gap_page;
        *page = (*page).min(pages.saturating_sub(1));
        if !gaps.is_empty() {
            ui.separator();
            ui.vertical(|ui| {
                design::section(
                    ui,
                    tr_format!(
                        "Details missing for {}",
                        "Angaben fehlen bei {}",
                        gaps.len()
                    ),
                );
                design::hint(
                    ui,
                    tr!(
                        "Choose an application to fill in the first missing detail.",
                        "Wähle eine Bewerbung, um die erste fehlende Angabe zu ergänzen."
                    ),
                );
                let focus_first = pages > 1
                    && ui
                        .horizontal_wrapped(|ui| {
                            page_controls(
                                ui,
                                page,
                                pages,
                                tr!("Previous notices", "Vorherige Hinweise"),
                                tr!("More notices", "Weitere Hinweise"),
                            )
                        })
                        .inner;
                for (i, (key, e, gaps)) in gaps.iter().skip(*page * PAGE).take(PAGE).enumerate() {
                    let text = format!(
                        "{} · {}: {}",
                        title(e).unwrap_or(tr!("No job title", "Ohne Stellentitel")),
                        company(e).unwrap_or(tr!("Not specified", "Keine Angabe")),
                        gaps.join(", ")
                    );
                    let link = design::link(ui, &text);
                    if focus_first && i == 0 {
                        link.request_focus();
                        link.scroll_to_me(None);
                    }
                    if link.clicked() {
                        request = missing_fields(e).next().map(|(_, target)| target);
                        open = Some((*key).clone());
                    }
                }
            });
        }
        if list.is_empty() && gaps.is_empty() && open.is_none() {
            ui.add_space(16.);
            if wanted.is_empty() {
                design::section(
                    ui,
                    tr!(
                        "No confirmed applications yet",
                        "Noch keine bestätigte Bewerbung"
                    ),
                );
                design::paragraph(
                    ui,
                    tr!(
                        "Mark a submitted application as “Applied” to see it here. Choose a month and save the summary for your records.",
                        "Sobald du eine versandte Bewerbung als „Beworben“ markierst, erscheint sie hier. Für den Nachweis kannst du dann einen Monat wählen und die Übersicht speichern."
                    ),
                );
            } else {
                design::section(
                    ui,
                    tr!(
                        "No confirmed applications this month.",
                        "In diesem Monat liegt keine bestätigte Bewerbung vor."
                    ),
                );
                design::hint(
                    ui,
                    tr!(
                        "Choose a different month or “All months”.",
                        "Wähle einen anderen Monat oder „Alle Monate“."
                    ),
                );
            }
            if design::primary(ui, tr!("View applications", "Bewerbungen ansehen")) {
                self.navigate(Page::Applications, true);
            }
            return Ok(());
        }
        if !list.is_empty() && (!gaps.is_empty() || !unclear.is_empty()) {
            ui.add_space(6.);
            design::section(ui, tr!("Applications included", "Enthaltene Bewerbungen"));
        }
        for (key, e) in &list {
            if report_row(ui, e) {
                open = Some((*key).clone());
            }
        }
        let all = chosen(&self.w, "");
        if !all.is_empty() {
            ui.separator();
            ui.horizontal_wrapped(|ui| {
                design::section(ui, tr!("Numbers", "Zahlen"));
                design::hint(ui, tr!("All months", "Alle Monate"));
            });
            design::explanation(
                ui,
                tr!(
                    "Based on status and history. Replies include interviews, offers and rejections. These figures cannot predict future outcomes.",
                    "Aus Status und Verlauf gezählt. Antworten sind Gespräch, Angebot oder Absage. Die Zahlen sagen nichts über künftige Bewerbungen aus."
                ),
            );
            let months = figures(all.iter().map(|(_, e)| {
                let day = details::date(&e.applied_on);
                (
                    day.map_or(tr!("no date", "ohne Datum").into(), |d| {
                        d.format("%Y-%m").to_string()
                    }),
                    *e,
                )
            }));
            let sources = figures(all.iter().map(|(_, e)| {
                let origin = origin(e);
                (
                    if origin.is_empty() {
                        tr!("no source", "ohne Fundort")
                    } else {
                        origin
                    }
                    .into(),
                    *e,
                )
            }));
            let columns = if ui.available_width() >= 820. { 2 } else { 1 };
            ui.columns(columns, |cols| {
                for (column, title, groups) in [
                    (0, tr!("Per month", "Je Monat"), months),
                    (columns - 1, tr!("Per listing", "Je Fundort"), sources),
                ] {
                    let ui = &mut cols[column];
                    ui.label(design::bold(ui, title, 17.));
                    for (group, f) in groups {
                        ui.label(format!(
                            "{group}: {} · {} · {}",
                            counted(
                                f.applications,
                                tr!("Application", "Bewerbung"),
                                tr!("Applications", "Bewerbungen")
                            ),
                            counted(
                                f.answers,
                                tr!("Reply", "Antwort"),
                                tr!("Replies", "Antworten")
                            ),
                            counted(
                                f.interviews,
                                tr!("Interview", "Gespräch"),
                                tr!("Interviews", "Gespräche")
                            )
                        ));
                    }
                }
            });
        }
        if let Some(message) = message {
            self.saved(message);
        }
        if open.is_some() {
            self.open_page(Page::Applications);
            self.select(open);
            self.report.opened = true;
            self.detail.request = request;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(title: &str, status: &str, day: &str) -> Entry {
        Entry {
            job: Job {
                title: title.into(),
                company: "Beispiel GmbH".into(),
                source: "Lever".into(),
                ..Default::default()
            },
            status: status.into(),
            applied_on: day.into(),
            channel: "E-Mail".into(),
            ..Default::default()
        }
    }

    fn workspace() -> Workspace {
        let mut w = Workspace::default();
        let mut manual = entry("Koch", "Absage", "2026-12-03");
        manual.job.source = "Manuell".into();
        manual.channel.clear();
        for text in ["Beworben → Gespräch", "Gespräch → Absage"] {
            manual.activity.push(Activity {
                time: "2026-12-10 10:00".into(),
                text: text.into(),
            });
        }
        let mut undone = entry("Gärtner", "Beworben", "2026-12-01");
        undone.origin = "Aushang".into();
        for text in ["Beworben → Gespräch", "Rückgängig: Gespräch → Beworben"] {
            undone.activity.push(Activity {
                time: "2026-12-10 10:00".into(),
                text: text.into(),
            });
        }
        for (key, e) in [
            ("a", manual),
            ("b", undone),
            ("c", entry("Alt", "Keine Antwort", "2026-11-30")),
            ("d", entry("Offen", "Versand prüfen", "2026-12-02")),
            ("e", entry("Gemerkt", "Merkliste", "")),
            ("f", entry("Ohne Tag", "Beworben", "")),
        ] {
            w.entries.insert(key.into(), e);
        }
        w
    }

    // Keep checking the original text representation alongside both file formats.
    fn document(name: &str, wanted: &str, list: &[(&String, &Entry)]) -> String {
        let mut out = String::new();
        for f in report_fields(name, wanted, list) {
            match f.style {
                cv::Style::Heading(1) => out.push_str(&format!("# {}\n\n", f.text)),
                cv::Style::Heading(_) => out.push_str(&format!("\n### {}\n\n", f.text)),
                cv::Style::Body => out.push_str(&format!("{}\n\n", f.text)),
                cv::Style::Bullet => out.push_str(&format!("- {}\n", f.text)),
            }
        }
        out
    }

    fn november(count: usize) -> Workspace {
        let mut w = Workspace::default();
        for n in 1..=count {
            let mut e = entry(&format!("Stelle {n:02}"), "Beworben", "2026-11-02");
            e.job.company = format!("Werk Köln {n:02}");
            e.job.location = "Berlin".into();
            e.channel = "Portal".into();
            e.origin = "Betriebsmesse".into();
            e.job.url = format!("https://example.invalid/job/{n:02}");
            e.job.source = "Manuell".into();
            w.entries.insert(format!("test{n:02}"), e);
        }
        w
    }

    fn november_export(w: &Workspace, extension: &str) -> Result<Vec<u8>> {
        let dir = tempfile::tempdir()?;
        let path = dir.path().join(format!("November.{extension}"));
        let fields = report_fields("Alex Beispiel", "11/2026", &chosen(w, "11/2026"));
        cv::export_as(&path, extension, cv::Content::Report(fields))?;
        Ok(std::fs::read(path)?)
    }

    #[test]
    fn monthly_pdf_keeps_the_employer_and_link_with_their_own_heading() -> Result<()> {
        let bytes = november_export(&november(45), "pdf")?;
        let pages: Vec<String> = pdf_extract::extract_text_from_mem_by_pages(&bytes)?
            .iter()
            .map(|p| p.split_whitespace().collect())
            .collect();
        assert!(pages.len() > 1 && pages.len() < 45);
        for n in 1..=45 {
            let title = format!("02.11.2026,Stelle{n:02}");
            let employer = format!("Arbeitgeber:WerkKöln{n:02}");
            let link = format!("https://example.invalid/job/{n:02}");
            for field in [&title, &employer, &link] {
                assert_eq!(
                    pages
                        .iter()
                        .map(|p| p.matches(field).count())
                        .sum::<usize>(),
                    1,
                    "{field}"
                );
            }
            let p = pages.iter().position(|p| p.contains(&title)).unwrap();
            assert!(
                pages[p].contains(&employer) && pages[p].contains(&link),
                "Bewerbung {n} auf Seite {} getrennt",
                p + 1
            );
        }
        Ok(())
    }

    #[test]
    fn monthly_pdf_keeps_all_lines_when_an_entry_exceeds_one_page() -> Result<()> {
        let mut w = november(2);
        w.entries.get_mut("test01").unwrap().origin =
            format!("{}Schluss", "Testwort ".repeat(1200));
        let bytes = november_export(&w, "pdf")?;
        let pages = pdf_extract::extract_text_from_mem_by_pages(&bytes)?;
        assert!(pages.len() >= 3);
        assert!(pages[0].contains("Stelle 01") && pages[0].contains("Testwort"));
        assert_eq!(pages.join("").matches("Testwort").count(), 1200);
        assert!(
            pages
                .iter()
                .all(|p| p.contains("Testwort") || p.contains("Schluss") || p.contains("job/"))
        );
        assert!(
            pages
                .iter()
                .any(|p| p.contains("Stelle 02") && p.contains("job/02"))
        );
        assert!(pages.join("").contains("Schluss"));
        Ok(())
    }

    #[test]
    fn monthly_word_keeps_each_record_together_without_linking_two_applications() -> Result<()> {
        use std::io::{Cursor, Read};
        let bytes = november_export(&november(2), "docx")?;
        let mut archive = zip::ZipArchive::new(Cursor::new(bytes))?;
        let mut xml = String::new();
        archive
            .by_name("word/document.xml")?
            .read_to_string(&mut xml)?;
        let entries: Vec<_> = xml
            .split("<w:p>")
            .skip_while(|p| !p.contains("Heading3"))
            .collect();
        assert_eq!(entries.len(), 16);
        for (i, fields) in entries.as_chunks::<8>().0.iter().enumerate() {
            let number = i + 1;
            assert!(fields[0].contains(&format!("Stelle {number:02}")));
            assert!(fields[1].contains(&format!("Arbeitgeber: Werk Köln {number:02}")));
            assert!(
                !fields[1].contains("w:before="),
                "Abstand zum eigenen Arbeitgeber"
            );
            assert!(fields[7].contains(&format!("job/{number:02}")));
            for (j, field) in fields.iter().enumerate() {
                assert!(field.contains("<w:keepLines/>"), "{field}");
                assert_eq!(field.contains("<w:keepNext/>"), j < 7, "{field}");
            }
        }
        Ok(())
    }

    #[test]
    fn monthly_report_preserves_literal_marks_in_titles_names_and_urls() -> Result<()> {
        let mut w = november(1);
        let e = w.entries.get_mut("test01").unwrap();
        e.job.company = "Studio **a+b**".into();
        e.job.title = "**Service** für Gäste".into();
        e.job.url = "https://example.invalid/**stelle**/01".into();
        for format in ["docx", "pdf"] {
            let dir = tempfile::tempdir()?;
            let path = dir.path().join(format!("November.{format}"));
            std::fs::write(&path, november_export(&w, format)?)?;
            let text = cv::read(&path)?;
            let job = &w.entries["test01"].job;
            for value in [&job.title, &job.company, &job.url] {
                assert!(text.contains(value), "{format}: {value}");
            }
        }
        Ok(())
    }

    #[test]
    fn a_csv_date_only_counts_for_an_application() -> Result<()> {
        let sheet = crate::store::Sheet::read(
            "Stelle;Firma;Datum;Status\nKoch;Meier;01.11.2020;Nicht beworben\nLabor;Meier;02.11.2020;Merkliste\nService;Meier;03.11.2020;\nPflege;Meier;04.11.2020;Versand prüfen".as_bytes(),
        )?;
        let mut w = Workspace::default();
        for row in &sheet.rows {
            let e = sheet.entry(row).unwrap();
            w.entries.insert(e.job.title.clone(), e);
        }
        let only_sent = chosen(&w, "11/2020");
        assert_eq!(only_sent.len(), 1);
        assert_eq!(only_sent[0].0, "Service");
        assert_eq!(cells(only_sent[0].1)[0], "03.11.2020");
        for key in ["Koch", "Labor"] {
            let e = w.entries.get_mut(key).unwrap();
            details::set_status(e, "Beworben");
            assert_eq!(e.applied_on, chrono::Local::now().date_naive().to_string());
            assert!(e.notes.contains(".11.2020"));
        }
        assert_eq!(chosen(&w, "11/2020").len(), 1);
        assert_eq!(chosen(&w, "").len(), 3);
        Ok(())
    }

    #[test]
    fn a_month_lists_applications_and_missing_details() {
        let w = workspace();
        let list = chosen(&w, "12/2026");
        let titles: Vec<_> = list.iter().map(|(_, e)| e.job.title.as_str()).collect();
        assert_eq!(titles, ["Gärtner", "Koch"]);
        assert_eq!(chosen(&w, "").len(), 4);
        assert_eq!(missing(&w.entries["a"]), ["Bewerbungsweg", "Fundort"]);
        assert_eq!(missing(&w.entries["f"]), ["Bewerbungsdatum"]);
        assert!(missing(&w.entries["b"]).is_empty());

        let text = document("Demo Beispiel", "12/2026", &list);
        assert!(text.contains("### 01.12.2026, Gärtner\n\n- Arbeitgeber: Beispiel GmbH\n"));
        assert!(text.contains("- Fundort: Aushang\n- Ergebnis: Noch keine Antwort\n"));
        let csv = table(HEADER, list.iter().map(|(_, e)| cells(e)));
        assert!(
            csv.contains("\"03.12.2026\";\"Beispiel GmbH\";\"Koch\";\"\";\"\";\"\";\"Absage\"")
        );
    }

    #[test]
    fn a_search_hint_is_not_an_addressee_or_an_employer_in_the_report() {
        let day = chrono::NaiveDate::from_ymd_opt(2026, 12, 1).unwrap();
        for (source, raw) in [
            ("Arbeitnow", "latest"),
            ("Adzuna", "Siehe Anzeige"),
            ("Jobalarm", "Siehe Anzeige (Mail von example.org)"),
            ("SearXNG", "example.org"),
            ("Websuche", "portal.example.org"),
            ("Manuell", "example.org"),
        ] {
            let mut e = entry("Koch", "Beworben", "2026-12-01");
            e.job.source = source.into();
            e.job.company = raw.into();
            e.job.url = "https://www.example.org/1".into();
            let letter = crate::documents::letter(&Default::default(), &e, day);
            assert!(letter.starts_with("[Name des Arbeitgebers]"), "{source}");
            e.applied_job = Some(e.job.clone());
            e.job.company = "Firma Nord".into();
            assert_eq!(cells(&e)[1], "Keine Angabe", "{source}");
            assert!(missing(&e).contains(&"Arbeitgeber"));
        }
    }

    #[test]
    fn an_unknown_board_id_is_not_an_employer_in_a_saved_application_or_csv() {
        let mut e = entry("Koch", "Beworben", "2026-12-01");
        e.board = Some(Source::new("Lever", "id-only"));
        e.job.source = "Lever".into();
        e.job.company = "id-only".into();
        assert!(!crate::store::csv([&e]).contains("id-only"));
        e.applied_job = Some(e.job.clone());
        e.job.company = "Aktueller Name".into();
        assert!(missing(&e).contains(&"Arbeitgeber"));
        assert_eq!(cells(&e)[1], "Keine Angabe");
        assert!(crate::store::csv([&e]).contains("Aktueller Name"));
        e.applied_job.as_mut().unwrap().company = "Damals GmbH".into();
        assert_eq!(cells(&e)[1], "Damals GmbH");
        assert!(!missing(&e).contains(&"Arbeitgeber"));
    }

    #[test]
    fn proof_flags_a_missing_title_except_for_an_initiative() {
        let mut e = entry(" ", "Beworben", "2026-12-01");
        assert_eq!(missing(&e), ["Stelle"]);
        assert_eq!(cells(&e)[2], "Keine Angabe");
        e.initiative = true;
        assert!(missing(&e).is_empty());
        assert_eq!(cells(&e)[2], "Initiativbewerbung");
    }

    #[test]
    fn corrected_interviews_and_answers_do_not_survive_in_figures() {
        let counts = |e: &Entry| {
            let f = figures(std::iter::once(("Test".to_owned(), e)));
            (f["Test"].answers, f["Test"].interviews)
        };
        for stage in ["Gespräch", "Angebot", "Absage"] {
            let mut e = entry("Koch", "Beworben", "2026-12-01");
            details::set_status(&mut e, stage);
            assert_eq!(counts(&e), (1, usize::from(stage == "Gespräch")));
            details::set_status(&mut e, "Beworben");
            assert_eq!(counts(&e), (0, 0), "{stage}");
            details::set_status(&mut e, "Absage");
            assert_eq!(counts(&e), (1, 0));
        }
        let mut e = entry("Koch", "Beworben", "2026-12-01");
        details::set_status(&mut e, "Gespräch");
        details::set_status(&mut e, "Angebot");
        assert_eq!(counts(&e), (1, 1));
        details::set_status(&mut e, "Merkliste");
        details::set_status(&mut e, "Beworben");
        details::log(
            &mut e,
            "Notiz vor dem Zurücknehmen: Beworben → Gespräch".into(),
        );
        assert_eq!(counts(&e), (0, 0));
    }

    #[test]
    fn public_service_credit_remains_in_proof_and_job_exports() {
        let mut w = workspace();
        let e = w.entries.get_mut("b").unwrap();
        e.job.source = "Karriere.NRW".into();
        e.job.url = "https://example.org/nrw/42".into();
        assert!(e.job.excerpt());
        let list = chosen(&w, "12/2026");
        let text = document("Test", "12/2026", &list);
        let proof = table(HEADER, list.iter().map(|(_, e)| cells(e)));
        let jobs = crate::store::csv(w.entries.values());
        for value in [
            "Karriere.NRW",
            "https://example.org/nrw/42",
            sources::NRW_CREDIT,
            "dl-de/by-2-0",
            sources::NRW_LICENSE,
            sources::NRW_DATASET,
        ] {
            for export in [&text, &proof, &jobs] {
                assert!(export.contains(value), "{value}");
            }
        }
        assert_eq!(text.matches("Quellenhinweis").count(), 1);
    }

    #[test]
    fn report_keeps_submission_source_and_url_beside_origin_in_every_format() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let mut w = Workspace::default();
        let mut e = entry("Köchin", "Beworben", "2026-12-01");
        e.origin = "Hinweis aus dem Team".into();
        e.job.source = "Remotive".into();
        e.job.url = "https://example.org/stelle/42".into();
        e.applied_job = Some(e.job.clone());
        e.job.source = "Anderes Board".into();
        e.job.url = "https://example.org/geaendert".into();
        e.job.title = "Nachträglich geändert".into();
        w.entries.insert("a".into(), e);
        let mut old = entry("Pflege", "Beworben", "2026-12-02");
        old.job.source = "Karriere.NRW".into();
        old.job.url = "https://example.org/nrw/42".into();
        w.entries.insert("b".into(), old);
        let list = chosen(&w, "12/2026");
        let csv = table(HEADER, list.iter().map(|(_, e)| cells(e)));
        assert!(csv.contains(r#""Quelle";"Originallink";"Quellenhinweis""#));
        assert!(csv.contains(r#""Hinweis aus dem Team";"Noch keine Antwort";"Remotive";"https://example.org/stelle/42""#));
        let text = document("Beispiel", "12/2026", &list);
        let mut outputs = vec![csv];
        for extension in ["pdf", "docx"] {
            let path = dir.path().join(format!("Bewerbungen.{extension}"));
            cv::export(&path, &text)?;
            outputs.push(cv::read(&path)?);
            let fields = report_fields("Beispiel", "12/2026", &list);
            cv::export_as(&path, extension, cv::Content::Report(fields))?;
            outputs.push(cv::read(&path)?);
        }
        for output in outputs {
            let joined: String = output.split_whitespace().collect();
            for expected in [
                "Köchin",
                "Hinweis aus dem Team",
                "Remotive",
                "https://example.org/stelle/42",
                "Karriere.NRW",
                "https://example.org/nrw/42",
                sources::NRW_CREDIT,
                sources::NRW_LICENSE,
                sources::NRW_DATASET,
            ] {
                let plain: String = expected.split_whitespace().collect();
                assert!(joined.contains(&plain), "{expected} fehlt in {output}");
            }
            assert!(!output.contains("Anderes Board") && !output.contains("geaendert"));
        }
        Ok(())
    }

    #[test]
    fn search_hints_and_missing_employers_can_be_supplemented_for_proof_only() {
        for (source, name) in [
            ("Jobalarm", "Siehe Anzeige (Mail von example.invalid)"),
            ("Websuche", "jobs.example.invalid"),
            ("SearXNG", "jobs.example.invalid"),
            ("Adzuna", "Siehe Anzeige"),
            ("Manuell", ""),
        ] {
            let mut e = entry("Koch", "Beworben", "2026-12-01");
            e.job.source = source.into();
            e.job.company = name.into();
            e.job.url = "https://www.jobs.example.invalid/123".into();
            e.applied_job = Some(e.job.clone());
            assert!(missing(&e).contains(&"Arbeitgeber"), "{source}");
            assert_eq!(cells(&e)[1], "Keine Angabe");
            e.proof_company = "Beispiel GmbH".into();
            assert_eq!(cells(&e)[1], "Beispiel GmbH");
            assert!(!missing(&e).contains(&"Arbeitgeber"));
            assert_eq!(e.job.company, name);
            assert_eq!(posting(&e), &e.job);
        }
        let mut genuine = entry("Koch", "Beworben", "2026-12-01");
        genuine.job.source = "Adzuna".into();
        assert_eq!(cells(&genuine)[1], "Beispiel GmbH");
    }

    #[test]
    fn proof_supplements_survive_restart_in_all_formats_but_not_a_new_application() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let mut app = App::new(Store::open(dir.path())?, false)?;
        app.new_name = "Nur Test".into();
        app.create()?;
        let mut e = entry("", "Beworben", "2026-12-01");
        e.job.company.clear();
        e.applied_job = Some(e.job.clone());
        e.proof_company = "Musterfirma".into();
        e.proof_title = "Küchenhilfe".into();
        e.job.company = "Neue Firma".into();
        e.job.title = "Nachträglich geändert".into();
        app.w.entries.insert("test".into(), e);
        app.save("test")?;
        drop(app);
        let mut app = App::new(Store::open(dir.path())?, false)?;
        let list = chosen(&app.w, "12/2026");
        assert_eq!(list.len(), 1);
        assert!(missing(list[0].1).is_empty());
        let mut outputs = vec![table(HEADER, list.iter().map(|(_, e)| cells(e)))];
        let text = document("Testprofil", "12/2026", &list);
        for extension in ["pdf", "docx"] {
            let path = dir.path().join(format!("Test.{extension}"));
            cv::export(&path, &text)?;
            outputs.push(cv::read(&path)?);
            let fields = report_fields("Testprofil", "12/2026", &list);
            cv::export_as(&path, extension, cv::Content::Report(fields))?;
            outputs.push(cv::read(&path)?);
        }
        for output in outputs {
            let plain: String = output.split_whitespace().collect();
            assert!(
                plain.contains("Musterfirma") && plain.contains("Küchenhilfe"),
                "{output}"
            );
            assert!(!plain.contains("NeueFirma") && !plain.contains("Nachträglich"));
        }
        let e = app.w.entries.get_mut("test").unwrap();
        details::set_status(e, "Gespräch");
        assert_eq!(cells(e)[1], "Musterfirma");
        details::set_status(e, "In Arbeit");
        details::set_status(e, "Beworben");
        assert!(e.proof_company.is_empty() && e.proof_title.is_empty());
        assert_eq!(cells(e)[1], "Neue Firma");
        assert!(
            e.activity
                .iter()
                .any(|a| a.text.contains("Musterfirma") && a.text.contains("Küchenhilfe"))
        );
        Ok(())
    }

    #[test]
    fn demo_snapshots_and_unclear_submissions_stay_out_of_proof_and_figures() {
        let mut w = Workspace::default();
        for (title, status, source) in [
            ("Probe", "Gespräch", "Demo"),
            ("Noch offen", "Versand prüfen", "Lever"),
            ("Verifiziert", "Beworben", "Lever"),
        ] {
            let mut e = entry(title, status, "2026-12-01");
            e.job.source = source.into();
            e.applied_job = Some(e.job.clone());
            e.job.source = "Andere Quelle".into();
            w.entries.insert(title.into(), e);
        }
        for period in ["", "12/2026"] {
            let list = chosen(&w, period);
            assert_eq!(list.len(), 1);
            let text = document("", period, &list);
            assert!(text.contains("Verifiziert"));
            assert!(!text.contains("Probe") && !text.contains("Noch offen"));
        }
        let all = figures(
            w.entries
                .values()
                .filter(|e| counts(e))
                .map(|e| ("alle".into(), e)),
        );
        assert_eq!(
            all["alle"],
            Figures {
                applications: 1,
                answers: 0,
                interviews: 0
            }
        );
    }

    #[test]
    fn figures_use_the_history_without_undone_steps() {
        let w = workspace();
        let all = figures(w.entries.values().filter(|e| counts(e)).map(|e| {
            let day = details::date(&e.applied_on);
            (
                day.map_or(String::new(), |d| d.format("%Y-%m").to_string()),
                e,
            )
        }));
        let of = |applications, answers, interviews| Figures {
            applications,
            answers,
            interviews,
        };
        assert_eq!(all["2026-12"], of(2, 1, 1));
        assert_eq!(all["2026-11"], of(1, 0, 0));
        assert_eq!(all[""], of(1, 0, 0));
    }

    #[test]
    fn printable_document_is_readable_and_page_draws() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let mut app = App::new(Store::open(dir.path())?, false)?;
        app.new_name = "Test".into();
        app.create()?;
        app.w.entries = workspace().entries;
        app.w.entries.get_mut("b").unwrap().job.url = "https://example.org/1".into();
        let path = dir.path().join("Bewerbungen.docx");
        cv::export(&path, &document("", "", &chosen(&app.w, "")))?;
        let text = cv::read(&path)?;
        assert!(text.contains("Ohne Datum, Ohne Tag") && text.contains("Bewerbungsweg: E-Mail"));
        let fields = report_fields("", "", &chosen(&app.w, ""));
        cv::export_as(&path, "docx", cv::Content::Report(fields))?;
        let report = cv::read(&path)?;
        assert_eq!(report, text);

        let ctx = egui::Context::default();
        style(&ctx);
        let mut shown = String::new();
        for _ in 0..2 {
            let out = ctx.run(egui::RawInput::default(), |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| app.report(ui).unwrap());
            });
            shown = out
                .shapes
                .iter()
                .filter_map(|s| match &s.shape {
                    egui::Shape::Text(t) => Some(t.galley.text().to_owned() + "\n"),
                    _ => None,
                })
                .collect();
        }
        assert_eq!(app.report.month, "12/2026");
        for part in [
            "Eigene Übersicht aus den Einträgen dieses Profils.",
            "Welche Form eine Behörde verlangt, bitte dort erfragen.",
            "2 Bewerbungen\n",
            "Angaben fehlen bei 2\n",
            "1 Bewerbung mit ungeklärtem Versand ist nicht enthalten",
            "01.12.2026 · Gärtner",
            "Fundort: Aushang",
            "Quelle: Lever",
            "Originallink: https://example.org/1",
            "2026-12: 2 Bewerbungen · 1 Antwort · 1 Gespräch",
            "Aushang: 1 Bewerbung",
        ] {
            assert!(shown.contains(part), "{part} {shown}");
        }
        assert!(!shown.contains("30.11.2026"));
        Ok(())
    }
}
