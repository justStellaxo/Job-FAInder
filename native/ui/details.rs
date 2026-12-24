use super::*;
use chrono::{Local, NaiveDate, Utc};

fn verified(e: &Entry) -> bool {
    let Some(source) = &e.board else { return false };
    let Some(url) = web_url(&e.job.url) else {
        return false;
    };
    let Some(tenant) = url.path_segments().and_then(|mut it| it.next()) else {
        return false;
    };
    let provider = match url.host_str().unwrap_or_default() {
        "boards.greenhouse.io" | "job-boards.greenhouse.io" | "job-boards.eu.greenhouse.io" => {
            "greenhouse"
        }
        "jobs.lever.co" | "jobs.eu.lever.co" => "lever",
        "jobs.ashbyhq.com" => "ashby",
        _ => return false,
    };
    let Some(posting) = url
        .path_segments()
        .and_then(|mut segments| segments.nth(if provider == "greenhouse" { 2 } else { 1 }))
    else {
        return false;
    };
    let expected = format!("{}:{}:{}", source.name, source.board, posting);
    browser::supported(&e.job.url)
        && e.job.id.eq_ignore_ascii_case(&expected)
        && source.name.eq_ignore_ascii_case(provider)
        && !tenant.is_empty()
        && tenant.eq_ignore_ascii_case(&source.board)
}

#[test]
fn form_must_match_the_board_and_its_posting() {
    let mut e = Entry {
        board: Some(Source::new("Greenhouse", "example")),
        ..Default::default()
    };
    e.job.url = "https://job-boards.greenhouse.io/example/jobs/123".into();
    e.job.id = "Greenhouse:example:123".into();
    assert!(verified(&e));
    e.job.id = "Greenhouse:example:124".into();
    assert!(!verified(&e));
    e.job.id = "Greenhouse:other:123".into();
    assert!(!verified(&e));
}

fn sent(status: &str) -> bool {
    matches!(
        status,
        "Versand prüfen"
            | "Beworben"
            | "Gespräch"
            | "Angebot"
            | "Absage"
            | "Zurückgezogen"
            | "Keine Antwort"
    )
}

pub(super) fn date(text: &str) -> Option<NaiveDate> {
    NaiveDate::parse_from_str(text.trim(), "%Y-%m-%d").ok()
}

fn now() -> String {
    Local::now().format("%Y-%m-%d %H:%M").to_string()
}

fn log(e: &mut Entry, text: String) {
    e.activity.push(Activity { time: now(), text });
}

fn set_status(e: &mut Entry, status: &str) {
    log(e, format!("{} → {status}", e.status));
    e.status = status.into();
    if status == "Beworben" && e.applied_on.is_empty() {
        e.applied_on = Local::now().date_naive().to_string();
    }
}

pub(super) fn revert(e: &mut Entry, status: String, notes: String) -> Result<()> {
    ensure!(
        !sent(&e.status) || sent(&status),
        "„{}“ bleibt bestehen. Eine versandte Bewerbung lässt sich hier nicht zurückholen.",
        e.status
    );
    log(e, format!("Rückgängig: {} → {status}", e.status));
    if e.notes != notes && !e.notes.is_empty() {
        log(e, format!("Notiz vor dem Zurücknehmen: {}", e.notes));
    }
    e.status = status;
    e.notes = notes;
    Ok(())
}

/// Keep what left the app, later edits of the draft do not change it.
fn keep_version(e: &mut Entry, label: &str) {
    log(e, label.into());
    e.versions.push(Version {
        time: now(),
        label: label.into(),
        text: e.draft.clone(),
    });
}

fn ics(e: &Entry, key: &str, day: NaiveDate) -> String {
    use std::hash::{DefaultHasher, Hash, Hasher};
    let mut uid = DefaultHasher::new();
    key.hash(&mut uid);
    let text = |s: &str| {
        s.replace('\\', "\\\\")
            .replace(';', "\\;")
            .replace(',', "\\,")
            .replace("\r\n", "\\n")
            .replace(['\r', '\n'], "\\n")
    };
    let mut out = String::new();
    for line in [
        "BEGIN:VCALENDAR".into(),
        "VERSION:2.0".into(),
        "PRODID:-//JobFINDER//DE".into(),
        "BEGIN:VEVENT".into(),
        format!("UID:{:016x}@jobfinder", uid.finish()),
        format!("DTSTAMP:{}", Utc::now().format("%Y%m%dT%H%M%SZ")),
        format!("DTSTART;VALUE=DATE:{}", day.format("%Y%m%d")),
        format!(
            "SUMMARY:{}",
            text(&format!(
                "Wiedervorlage: {} · {}",
                e.job.title, e.job.company
            ))
        ),
        format!(
            "DESCRIPTION:{}",
            text(&format!("Status: {}\n{}", e.status, e.job.url))
        ),
        "END:VEVENT".into(),
        "END:VCALENDAR".into(),
    ] {
        // RFC 5545 limits a line to 75 octets, continuation lines start with a space.
        let mut width = 0;
        for c in str::chars(&line) {
            if width + c.len_utf8() > 75 {
                out.push_str("\r\n ");
                width = 1;
            }
            out.push(c);
            width += c.len_utf8();
        }
        out.push_str("\r\n");
    }
    out
}

/// The browser result is unknown at this point, so neither label claims a submission.
fn hand_over(e: &mut Entry, send: bool) {
    keep_version(
        e,
        if send {
            "Für Browserassistenz bereitgestellt · Absenden freigegeben"
        } else {
            "Für Browserassistenz bereitgestellt · nur ausfüllen"
        },
    );
    log(e, format!("{} → Versand prüfen", e.status));
    if e.channel.is_empty() {
        e.channel = "Browserassistenz".into();
    }
}

#[test]
fn handed_over_version_is_unchanged_and_deleted_with_the_cv() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let mut db = Store::open(dir.path())?;
    let mut w = Workspace::default();
    w.profile.name = "Test".into();
    w.profile.cv = "Rust".into();
    let id = db.create(&w.profile)?;
    let key = w.add(demo().remove(0), None).unwrap();
    let e = w.entries.get_mut(&key).unwrap();
    e.job.url = "https://jobs.lever.co/test/1".into();
    e.draft = "Fassung 1".into();
    let mut copy = e.clone();
    hand_over(&mut copy, false);
    db.reserve(id, &key, &mut copy)?;
    copy.draft = "Fassung 2".into();
    *e = copy;
    db.save_entry(id, &key, e)?;
    let e = &db.load(id)?.entries[&key];
    assert_eq!(e.versions[0].text, "Fassung 1");
    assert_eq!(e.activity[1].text, "Neu → Versand prüfen");
    assert_eq!(
        (e.status.as_str(), e.applied_on.as_str()),
        ("Versand prüfen", "")
    );
    db.clear_cv(id, &mut w)?;
    let e = &db.load(id)?.entries[&key];
    assert!(e.versions.is_empty() && w.entries[&key].versions.is_empty());
    assert_eq!(e.activity.len(), 2);
    Ok(())
}

#[test]
fn calendar_file_is_escaped_and_folded() {
    let mut e = Entry::default();
    e.job.title =
        "Pflege; Büro, Außendienst mit einem ausgesprochen langen Titel für Umlaute äöü".into();
    e.job.url = "https://example.org/1".into();
    e.status = "Beworben".into();
    assert!(date("2027-02-30").is_none());
    let text = ics(&e, "k", date("2027-01-15").unwrap());
    assert!(
        text.split("\r\n")
            .all(|line| line.len() <= 75 && !line.contains('\n'))
    );
    let joined = text.replace("\r\n ", "");
    assert!(joined.contains("\r\nDTSTART;VALUE=DATE:20270115\r\n"));
    assert!(joined.contains("Pflege\\; Büro\\, Außendienst"));
    assert!(joined.contains("Status: Beworben\\nhttps://example.org/1\r\n"));
    assert!(text.ends_with("END:VEVENT\r\nEND:VCALENDAR\r\n"));
}

impl App {
    pub(super) fn decide(&mut self, key: &str, status: &str) -> Result<()> {
        let e = self.w.entries.get_mut(key).unwrap();
        // Neither sending nor correcting a sent application can be undone by one key.
        self.undo = (sent(&e.status) == sent(status)).then(|| Undo {
            key: key.into(),
            status: e.status.clone(),
            notes: e.notes.clone(),
        });
        set_status(e, status);
        self.status = format!("{}: {status}", e.job.title);
        self.approved = false;
        self.correction = None;
        self.save(key)
    }

    pub(super) fn details(&mut self, ui: &mut Ui, key: &str) -> Result<()> {
        let back = ui.button("← Zur Liste");
        if std::mem::take(&mut self.focus_details)
            && ui.input(|i| i.pointer.time_since_last_click() > 0.5)
        {
            back.request_focus();
        }
        if back.clicked() {
            self.select(None);
            return Ok(());
        }
        let e = self.w.entries.get_mut(key).unwrap();
        ui.heading(&e.job.title);
        ui.strong(format!(
            "{}   /   {}   /   {}",
            e.job.company, e.job.location, e.job.source
        ));
        ui.colored_label(
            ACCENT,
            format!(
                "Passung zum Profil: {} %   ·   {}",
                e.score,
                e.reasons.join("   ·   ")
            ),
        );
        let summary = e.job.details.summary();
        if !summary.is_empty() {
            ui.label(summary);
        }
        if !e.first_seen.is_empty() {
            ui.small(format!(
                "Hier erfasst: {}  ·  Zuletzt geladen: {}",
                e.first_seen, e.last_seen
            ));
        }
        if web_url(&e.job.url).is_some() {
            as_link(ui.hyperlink_to("Originalanzeige öffnen", &e.job.url));
        }
        if e.board.as_ref().is_some_and(|s| s.name == "SearXNG") {
            ui.label("Webtreffer · Ausschreibung und Arbeitgeber direkt auf der Zielseite prüfen.");
        }
        let mut decision = None;
        let mut advance = false;
        ui.horizontal_wrapped(|ui| {
            let mut stage = e.status.as_str();
            let combo = egui::ComboBox::from_id_salt("review")
                .selected_text(stage)
                .show_ui(ui, |ui| {
                    for &name in STAGES {
                        ui.selectable_value(&mut stage, name, name);
                    }
                    reveal_focus(ui);
                });
            describe_combo(&combo.response, "Status", &e.status);
            if stage != e.status {
                if sent(&e.status) && !sent(stage) {
                    self.correction = Some(stage.into());
                } else {
                    self.correction = None;
                    decision = Some(stage.to_owned());
                }
            }
            if e.status == "Neu" {
                let zone = ui.add_sized(
                    [180., 32.],
                    egui::Label::new("← Hier wischen →").sense(egui::Sense::DRAG),
                );
                if zone.drag_started()
                    && let Some(start) = ui.input(|i| i.pointer.press_origin())
                {
                    ui.data_mut(|data| data.insert_temp(zone.id, start));
                }
                if zone.drag_stopped()
                    && let Some(start) = ui.data_mut(|data| data.remove_temp::<egui::Pos2>(zone.id))
                    && let Some(end) = ui.input(|i| i.pointer.latest_pos())
                {
                    let delta = end - start;
                    if delta.x.abs() >= 75. && delta.x.abs() > 2. * delta.y.abs() {
                        decision = Some(
                            if delta.x > 0. {
                                "Merkliste"
                            } else {
                                "Ignoriert"
                            }
                            .into(),
                        );
                        advance = true;
                    }
                }
                for (label, status, key) in [
                    ("← Ignorieren", "Ignoriert", Key::I),
                    ("Merken →", "Merkliste", Key::M),
                ] {
                    if ui.button(label).clicked()
                        || ui.is_enabled() && shortcut(ui.ctx(), Modifiers::ALT, key)
                    {
                        decision = Some(status.into());
                        advance = true;
                    }
                }
                ui.small(format!(
                    "Alt+I ignorieren · Alt+M merken · {UNDO_KEY} rückgängig"
                ));
            }
            if e.status == "Ignoriert" && ui.button("Wiederherstellen").clicked() {
                decision = Some("Neu".into());
            }
        });
        if let Some(stage) = self.correction.clone() {
            ui.strong(format!("Status auf „{stage}“ korrigieren?"));
            ui.label("Das zieht keine versandte Bewerbung zurück. Eine Sperre der Browserassistenz bleibt bestehen. Der Wechsel steht im Verlauf.");
            ui.horizontal_wrapped(|ui| {
                if ui.button("Status korrigieren").clicked() {
                    decision = Some(stage);
                }
                if ui.button("Status beibehalten").clicked() {
                    self.correction = None;
                }
            });
        }
        let mut changed = text_area(ui, "Notizen", &mut e.notes, 3);
        let columns = if ui.available_width() < 420. { 1 } else { 2 };
        ui.columns(columns, |cols| {
            changed |= field(&mut cols[0], "Wiedervorlage (JJJJ-MM-TT)", &mut e.follow_up);
        });
        let follow_up = date(&e.follow_up);
        let mut calendar = None;
        if let Some(day) = follow_up
            && ui.button("Wiedervorlage als Kalenderdatei (ICS)").clicked()
        {
            calendar = Some(ics(e, key, day));
        }
        if sent(&e.status) {
            ui.columns(columns, |cols| {
                changed |= field(&mut cols[0], "Beworben am (JJJJ-MM-TT)", &mut e.applied_on);
                changed |= field(
                    &mut cols[columns - 1],
                    "Bewerbungsweg, z. B. E-Mail oder Portal",
                    &mut e.channel,
                );
            });
        }
        for (name, value) in [
            ("Wiedervorlage", &e.follow_up),
            ("Bewerbungsdatum", &e.applied_on),
        ] {
            if !value.is_empty() && date(value).is_none() {
                ui.colored_label(
                    Color32::DARK_RED,
                    format!("{name}: Datum prüfen, z. B. 2027-01-15."),
                );
            }
        }
        if !e.activity.is_empty() {
            egui::CollapsingHeader::new(format!("Verlauf · {}", e.activity.len()))
                .id_salt("activity")
                .show(ui, |ui| {
                    for item in e.activity.iter().rev() {
                        ui.label(format!("{}  ·  {}", item.time, item.text));
                    }
                });
        }
        if !e.versions.is_empty() {
            let title = format!(
                "Exportierte und übergebene Fassungen · {}",
                e.versions.len()
            );
            egui::CollapsingHeader::new(title)
                .id_salt("versions")
                .show(ui, |ui| {
                    ui.small("Unveränderte Kopien. Sie werden mit dem Lebenslauf gelöscht.");
                    for (i, item) in e.versions.iter().enumerate().rev() {
                        egui::CollapsingHeader::new(format!("{}  ·  {}", item.time, item.label))
                            .id_salt(i)
                            .show(ui, |ui| {
                                if ui.button("Text kopieren").clicked() {
                                    ui.ctx().copy_text(item.text.clone());
                                }
                                ui.label(&item.text);
                            });
                    }
                });
        }
        if changed {
            self.approved = false;
            self.save(key)?;
        }
        if let Some(status) = decision {
            self.decide(key, &status)?;
        }
        if let Some(text) = calendar
            && let Some(path) = rfd::FileDialog::new()
                .set_file_name("Wiedervorlage.ics")
                .save_file()
        {
            std::fs::write(path, text)?;
            self.status = "Kalenderdatei gespeichert".into();
        }
        if advance {
            let f = &self.filter;
            let matcher = f.matcher();
            let next = self
                .w
                .entries
                .iter()
                .filter(|(k, e)| {
                    e.status == "Neu"
                        && (f.stage.is_empty() || f.stage == e.status)
                        && matcher.includes(&e.job)
                        && f.run
                            .is_none_or(|n| self.w.runs[n].keys.binary_search(k).is_ok())
                })
                .max_by_key(|(_, e)| e.score)
                .map(|(k, _)| k.clone());
            self.select(next);
            return Ok(());
        }
        let e = self.w.entries.get_mut(key).unwrap();
        egui::CollapsingHeader::new("Stellenbeschreibung")
            .default_open(true)
            .show(ui, |ui| ui.label(&e.job.description));
        if !e.job.company.is_empty() && e.job.source != "Demo" {
            if ui.button("Firmennamen mit SearXNG recherchieren").clicked() {
                let (url, company) = (self.local_url.clone(), e.job.company.clone());
                self.launch("Firmenrecherche …", move || {
                    Event::Research(crate::search::research(&url, &company))
                });
                return Ok(());
            }
            for item in &e.research {
                if web_url(&item.url).is_some() {
                    as_link(ui.hyperlink_to(&item.title, &item.url));
                    ui.small(&item.snippet);
                }
            }
        }
        let text = e.job.text();
        let cv = &self.w.profile.cv;
        if !self.token.is_empty() {
            ui.separator();
            ui.strong("Einzelanalyse · OpenAI");
            ui.label("Sendet die Stellenanzeige an api.openai.com. Die Antwort ist eine ungeprüfte Einschätzung.");
            if !cv.is_empty() {
                ui.checkbox(
                    &mut self.include_cv,
                    "Auch den vollständigen CV-Text einschließlich Kontaktdaten an OpenAI senden",
                );
            }
            if ui.button("Kostenpflichtige Analyse anfragen").clicked() {
                let (token, model, job, cv) = (
                    self.token.clone(),
                    self.model.clone(),
                    text.clone(),
                    self.include_cv.then(|| cv.clone()),
                );
                self.include_cv = false;
                self.launch("Analysiere …", move || {
                    Event::Message(ai::analyze(&token, &model, &job, cv.as_deref()))
                });
                return Ok(());
            }
        }
        if !self.answer.is_empty() {
            ui.group(|ui| {
                ui.label(&self.answer);
            });
        }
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
        let e = self.w.entries.get_mut(key).unwrap();
        if e.draft.trim().is_empty() {
            return Ok(());
        }
        ui.checkbox(
            &mut self.approved,
            "Ich habe den Entwurf und seine Aussagen für diese Stelle geprüft.",
        );
        if !self.approved {
            return Ok(());
        }
        let mut export = None;
        ui.horizontal_wrapped(|ui| {
            for (name, ext) in [("Word", "docx"), ("Markdown", "md"), ("Text", "txt")] {
                if ui.button(format!("{name} exportieren")).clicked() {
                    export = Some((name, ext));
                }
            }
        });
        if let Some((name, ext)) = export
            && let Some(path) = rfd::FileDialog::new()
                .set_file_name(format!("Lebenslauf.{ext}"))
                .save_file()
        {
            cv::export(&path, &e.draft)?;
            keep_version(e, &format!("{name}-Export"));
            self.save(key)?;
            self.status = "Entwurf exportiert".into();
            return Ok(());
        }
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
            self.launch(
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
