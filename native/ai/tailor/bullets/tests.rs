//! Ordinary CV bullets from different occupations. Invented examples only.
//! Every tempting change below reads well and shares its words with the
//! original, so a comparison of words alone would let it through.

use crate::ai::tailor::{Proposal, checked};
use anyhow::Result;
use serde_json::json;
use std::sync::atomic::AtomicBool;

fn suggest(job: &str, cv: &str, from: &str, to: &str) -> Result<Proposal> {
    let reply = json!({"edits":[{"job_quote":job,"cv_quote":from,"rewrite":to}]});
    checked(&reply.to_string(), job, cv, &AtomicBool::new(false))
}

/// A bullet of a job that ended years ago, next to an unrelated one.
fn finished(line: &str) -> String {
    format!("03/2015 – 06/2018 Beispielwerk, Bremen\n• Schränke lackiert\n• {line}\n")
}

fn accept_all(cv: impl Fn(&str) -> String, cases: &[(&str, &str, &str)]) {
    let wrong: Vec<_> = cases
        .iter()
        .filter(|(job, from, to)| {
            let cv = cv(from);
            !suggest(job, &cv, from, to).is_ok_and(|p| p.draft == cv.replace(from, to))
        })
        .map(|(_, from, to)| format!("{from} -> {to}"))
        .collect();
    assert!(wrong.is_empty(), "rejected:\n{}", wrong.join("\n"));
}

fn reject_all(cv: impl Fn(&str) -> String, cases: &[(&str, &str, &str)]) {
    let wrong: Vec<_> = cases
        .iter()
        .filter(|(job, from, to)| {
            // Do not rely on a posting that happens to be unrelated.
            let today = chrono::Local::now().date_naive();
            suggest(job, &cv(from), from, to).is_ok()
                || super::same_bullet(&cv(from), from, to, job, today)
        })
        .map(|(_, from, to)| format!("{from} -> {to}"))
        .collect();
    assert!(wrong.is_empty(), "accepted:\n{}", wrong.join("\n"));
}

fn bullet(line: &str) -> String {
    format!("• {line}")
}

#[test]
fn independent_parts_of_a_list_can_change_places() {
    accept_all(
        bullet,
        &[
            (
                "Sie prüfen Rechnungen.",
                "Angebote erstellt und Rechnungen geprüft",
                "Rechnungen geprüft und Angebote erstellt",
            ),
            (
                "Sie beraten Kunden.",
                "Waren verkauft, Regale eingeräumt und Kunden beraten",
                "Kunden beraten, Waren verkauft und Regale eingeräumt",
            ),
            (
                "Sie bearbeiten eingehende Rechnungen.",
                "Angebote erstellt und eingehende Rechnungen bearbeitet",
                "Eingehende Rechnungen bearbeitet und Angebote erstellt",
            ),
            (
                "Sie warten Maschinen.",
                "Material sortiert sowie Maschinen im Lager gewartet",
                "Maschinen im Lager gewartet und Material sortiert",
            ),
            (
                "Sie beraten Lieferanten.",
                "Kunden und Lieferanten beraten",
                "Lieferanten und Kunden beraten",
            ),
            (
                "Sie erfassen Lieferscheine.",
                "Rechnungen und Lieferscheine in SAP erfasst",
                "Lieferscheine und Rechnungen in SAP erfasst",
            ),
            (
                "Sie prüfen Rechnungen.",
                "Erstellung von Angeboten und Prüfung von Rechnungen",
                "Prüfung von Rechnungen und Erstellung von Angeboten",
            ),
            (
                "Sie bedienen Kunden.",
                "Regale einräumen und Kunden bedienen",
                "Kunden bedienen und Regale einräumen",
            ),
            (
                "Sie prüfen Rechnungen.",
                "Buchte Wareneingänge und prüfte Rechnungen",
                "Prüfte Rechnungen und buchte Wareneingänge",
            ),
            // The role stays with its own object.
            (
                "Sie kontrollieren Lieferungen.",
                "Teamleitung unterstützt und Lieferungen kontrolliert",
                "Lieferungen kontrolliert und Teamleitung unterstützt",
            ),
        ],
    );
}

#[test]
fn shared_words_and_dependent_parts_keep_their_order() {
    reject_all(
        finished,
        &[
            // The second verb has no object of its own.
            (
                "Sie buchen Wareneingänge in SAP.",
                "Wareneingang geprüft und in SAP gebucht",
                "In SAP gebucht und Wareneingang geprüft",
            ),
            (
                "Sie prüfen Angebote.",
                "Angebote erstellt und geprüft",
                "Geprüft und Angebote erstellt",
            ),
            // A verb must stay with the noun it describes.
            (
                "Sie prüfen Angebote.",
                "Angebote erstellt und Rechnungen geprüft",
                "Angebote geprüft und Rechnungen erstellt",
            ),
            (
                "Sie leiten Projekte.",
                "Teams unterstützt und Projekte geleitet",
                "Teams geleitet und Projekte unterstützt",
            ),
            (
                "Sie erstellen Rechnungen in SAP.",
                "Angebote in SAP erstellt und Rechnungen geprüft",
                "Rechnungen in SAP geprüft und Angebote erstellt",
            ),
            // The condition in front applies to both parts or only to one.
            (
                "Sie prüfen Rechnungen.",
                "In SAP Angebote erstellt und Rechnungen geprüft",
                "Rechnungen geprüft und in SAP Angebote erstellt",
            ),
            (
                "Sie prüfen Rechnungen.",
                "Im Praktikum Angebote erstellt und Rechnungen geprüft",
                "Rechnungen geprüft und im Praktikum Angebote erstellt",
            ),
            (
                "Sie prüfen Rechnungen.",
                "Angebote unter Anleitung erstellt und Rechnungen geprüft",
                "Rechnungen geprüft und Angebote unter Anleitung erstellt",
            ),
            (
                "Sie beraten Lieferanten.",
                "Neue Kunden und Lieferanten beraten",
                "Lieferanten und neue Kunden beraten",
            ),
            (
                "Sie beraten Lieferanten.",
                "Kunden und Lieferanten im Ausland beraten",
                "Lieferanten und Kunden im Ausland beraten",
            ),
            (
                "Sie prüfen Rechnungen.",
                "Erstellung von Angeboten in SAP und Prüfung von Rechnungen",
                "Prüfung von Rechnungen und Erstellung von Angeboten in SAP",
            ),
            (
                "Sie beraten Lieferanten.",
                "Telefonische Betreuung von Kunden und Beratung von Lieferanten",
                "Beratung von Lieferanten und telefonische Betreuung von Kunden",
            ),
            (
                "Sie erstellen Angebote.",
                "Unterstützung bei der Prüfung von Rechnungen und Erstellung von Angeboten",
                "Erstellung von Angeboten und Unterstützung bei der Prüfung von Rechnungen",
            ),
            (
                "Sie prüfen Rechnungen.",
                "Kunden beraten und deren Rechnungen geprüft",
                "Deren Rechnungen geprüft und Kunden beraten",
            ),
            (
                "Sie beraten Kunden.",
                "Verkauf von Backwaren und Beratung",
                "Verkauf von Beratung und Backwaren",
            ),
            (
                "Sie prüfen Buchungen.",
                "Prüfung von Rechnungen und Buchungen",
                "Prüfung von Buchungen und Rechnungen",
            ),
            (
                "Sie prüfen Rechnungen.",
                "Rechnungen geprüft oder Angebote erstellt",
                "Angebote erstellt oder Rechnungen geprüft",
            ),
            (
                "Sie prüfen Rechnungen.",
                "Angebote erstellt, danach Rechnungen geprüft",
                "Rechnungen geprüft, danach Angebote erstellt",
            ),
            // Nothing may be added, dropped or linked in another way.
            (
                "Sie prüfen Rechnungen.",
                "Angebote erstellt und Rechnungen geprüft",
                "Rechnungen geprüft",
            ),
            (
                "Sie prüfen Rechnungen.",
                "Angebote erstellt und Rechnungen geprüft",
                "Rechnungen geprüft, Angebote erstellt und Kunden beraten",
            ),
            (
                "Sie prüfen Rechnungen.",
                "Angebote erstellt und Rechnungen geprüft",
                "Rechnungen für Angebote geprüft und erstellt",
            ),
            (
                "Sie prüfen Rechnungen.",
                "Angebote erstellt und Rechnungen geprüft",
                "Rechnungen geprüft und Angebote erstellen",
            ),
            (
                "Sie prüfen Rechnungen.",
                "Angebote, Lieferscheine und Rechnungen geprüft",
                "Rechnungen und Angebote, Lieferscheine geprüft",
            ),
        ],
    );
}

#[test]
fn an_intact_tool_place_or_medium_can_move_within_its_activity() {
    accept_all(
        bullet,
        &[
            (
                "Kenntnisse in SAP sind erforderlich.",
                "Wareneingang in SAP gebucht",
                "In SAP Wareneingang gebucht",
            ),
            (
                "Sie erstellen Berichte mit Excel.",
                "Mit Excel Berichte erstellt",
                "Berichte mit Excel erstellt",
            ),
            (
                "Sie beraten Kunden am Telefon.",
                "Kunden am Telefon beraten",
                "Am Telefon Kunden beraten",
            ),
            (
                "Sie beraten Kunden am Telefon.",
                "Kunden telefonisch beraten",
                "Kunden am Telefon beraten",
            ),
            (
                "Sie betreuen Kunden am Telefon.",
                "Betreuung von Kunden am Telefon",
                "Telefonische Betreuung von Kunden",
            ),
            (
                "Sie warten Maschinen in der Werkstatt.",
                "In der Werkstatt Maschinen gewartet",
                "Maschinen in der Werkstatt gewartet",
            ),
            (
                "Sie betreuen die Ausleihe.",
                "Die Ausleihe betreut",
                "Betreute die Ausleihe",
            ),
            (
                "Sie betreuen die Ausleihe.",
                "Betreute die Ausleihe",
                "Die Ausleihe betreut",
            ),
            (
                "Sie prüfen Rechnungen.",
                "Eingehende Rechnungen geprüft",
                "Prüfte eingehende Rechnungen",
            ),
            (
                "Sie erstellen Angebote.",
                "Erstellen von Angeboten",
                "Erstellung von Angeboten",
            ),
        ],
    );
}

#[test]
fn moving_a_phrase_must_not_change_what_it_describes() {
    reject_all(
        finished,
        &[
            (
                "Sie betreuen Patienten mit Demenz.",
                "Patienten mit Demenz betreut",
                "Mit Demenz Patienten betreut",
            ),
            (
                "Sie begleiten Jugendliche in der Ausbildung.",
                "In der Ausbildung Jugendliche betreut",
                "Jugendliche in der Ausbildung betreut",
            ),
            // A course about a program is not a course planned with it.
            (
                "Sie organisieren Schulungen in SAP.",
                "Schulungen in SAP organisiert",
                "In SAP Schulungen organisiert",
            ),
            (
                "Sie dokumentieren Fehler in SAP.",
                "Fehler in SAP dokumentiert",
                "In SAP Fehler dokumentiert",
            ),
            (
                "Sie bearbeiten Beschwerden am Telefon.",
                "Beschwerden am Telefon bearbeitet",
                "Am Telefon Beschwerden bearbeitet",
            ),
            // The posting does not name this tool.
            (
                "Sie erstellen Berichte.",
                "Berichte in Excel erstellt",
                "In Excel Berichte erstellt",
            ),
            // Another tool, medium or place.
            (
                "Sie buchen Wareneingänge in SAP.",
                "Wareneingang mit Excel gebucht",
                "Wareneingang in SAP gebucht",
            ),
            (
                "Sie beraten Kunden am Telefon.",
                "Kunden im Laden beraten",
                "Kunden am Telefon beraten",
            ),
            (
                "Sie beraten Kunden im Laden.",
                "Kunden im Laden beraten",
                "Im Laden Kunden beraten",
            ),
            // Reads like a description of the reports.
            (
                "Sie erstellen Berichte.",
                "Berichte erstellt",
                "Erstellte Berichte",
            ),
            (
                "Sie erstellen Berichte.",
                "Erstellte Berichte",
                "Berichte erstellt",
            ),
        ],
    );
}

#[test]
fn a_noun_and_a_participle_can_be_exchanged_in_a_finished_job() {
    let cases = [
        (
            "Sie betreuen Kunden.",
            "Betreuung von Kunden",
            "Kunden betreut",
        ),
        (
            "Sie betreuen Kunden am Telefon.",
            "Betreuung von Kunden am Telefon",
            "Kunden am Telefon betreut",
        ),
        (
            "Sie erstellen Angebote.",
            "Erstellung von Angeboten",
            "Angebote erstellt",
        ),
        (
            "Sie erstellen Angebote.",
            "Angebote erstellt",
            "Erstellung von Angeboten",
        ),
        (
            "Sie prüfen eingehende Rechnungen.",
            "Prüfung eingehender Rechnungen",
            "Eingehende Rechnungen geprüft",
        ),
        (
            "Sie pflegen die Stammdaten.",
            "Pflege der Stammdaten",
            "Die Stammdaten gepflegt",
        ),
        (
            "Sie buchen den Wareneingang.",
            "Buchung des Wareneingangs",
            "Den Wareneingang gebucht",
        ),
        (
            "Sie betreuen Kunden im Verkauf.",
            "Betreuung von Kunden im Verkauf",
            "Kunden im Verkauf betreut",
        ),
        (
            "Sie prüfen Rechnungen.",
            "Erstellung von Angeboten und Prüfung von Rechnungen",
            "Rechnungen geprüft und Angebote erstellt",
        ),
        (
            "Sie betreuen Patienten mit Demenz.",
            "Betreuung von Patienten mit Demenz",
            "Patienten mit Demenz betreut",
        ),
        (
            "Sie erstellen Berichte in Excel.",
            "Erstellung von Berichten in Excel",
            "Berichte in Excel erstellt",
        ),
    ];
    accept_all(finished, &cases);
    // Without a finished period the noun leaves open whether it still applies.
    reject_all(bullet, &cases);
    for header in [
        "03/2015 – heute Beispielwerk",
        "Seit 2015 Beispielwerk",
        "2015 – Beispielwerk",
        "2015 – 2099 Beispielwerk",
        "2015 – 31.12.2099 Beispielwerk",
        "03/2015 – 06/2018 Beispielwerk, seit 07/2018 als Schichtleitung",
        "03/2015 – 06/2018 und 01/2019 – 02/2020 Beispielwerk",
        "Beispielwerk",
        "2015 – 2018 Beispielwerk\nUnterstützung bei:",
        "2015 – 2018 Beispielwerk\nKenntnisse:",
        "2015 – 2018 Weiterbildung Büromanagement",
        "2015 – 2018 Ausbildung im Büro, Beispielwerk",
        "2015 – 2018 Beispielwerk\n",
    ] {
        reject_all(|line| format!("{header}\n• {line}"), &cases);
    }
    for header in [
        "2015 – 2018 Beispielwerk",
        "Beispielwerk, Bremen\nMärz 2015 – Juni 2018",
        "01.03.2015 bis 30.06.2018 Verkäufer\nAufgaben:",
        "1. März 2015 – 30. Juni 2018 Verkäufer",
    ] {
        accept_all(|line| format!("{header}\n• {line}"), &cases);
    }
}

#[test]
fn the_period_of_another_job_says_nothing_about_this_one() {
    let job = "Sie betreuen Kunden.";
    let (from, to) = ("Betreuung von Kunden", "Kunden betreut");
    for cv in [
        // The dates stand below each job.
        "Lager, Musterfirma\n• Regale lackiert\n2015 – 2018\nVerkauf, Beispielmarkt\n• Betreuung von Kunden\nseit 2019",
        "2015 – 2018 Musterfirma\n• Regale lackiert\n\nseit 2019 Beispielmarkt\n• Betreuung von Kunden",
        "2015 – 2018 Musterfirma\n• Regale lackiert\n\n• Betreuung von Kunden",
        // Contents of a course are not work that was done.
        "Weiterbildung\n\n2015 – 2018 Beispielakademie\n• Betreuung von Kunden",
        "Berufserfahrung\n\n2019 – 2021 Musterfirma\n• Regale lackiert\n\nSchulungen und Kurse\n\n2015 – 2018 Beispielhaus\n• Betreuung von Kunden",
        // An item above qualifies the items below it.
        "2015 – 2018 Musterfirma\n• Unterstützung bei:\n• Betreuung von Kunden",
        "2015 – 2018 Musterfirma\n• Unterstützung im Verkauf\n  - Betreuung von Kunden",
    ] {
        assert!(suggest(job, cv, from, to).is_err(), "{cv}");
    }
    for cv in [
        "2019 – 2021 Musterfirma\n• Regale lackiert\n2015 – 2018 Beispielmarkt\n• Betreuung von Kunden",
        "Ausbildung\n2010 – 2013 Beispielschule\n\nBerufserfahrung\n\n2015 – 2018 Beispielmarkt\n• Betreuung von Kunden",
    ] {
        let proposal = suggest(job, cv, from, to);
        assert!(
            proposal.is_ok_and(|p| p.draft == cv.replace(from, to)),
            "{cv}"
        );
    }
}

#[test]
fn an_exchange_never_changes_number_time_role_or_level() {
    reject_all(
        finished,
        &[
            // One shop or one customer must not become several.
            (
                "Sie betreuen Filialen.",
                "Filiale betreut",
                "Betreuung von Filialen",
            ),
            (
                "Sie warten Maschinen.",
                "Die Maschine gewartet",
                "Wartung von Maschinen",
            ),
            (
                "Sie betreuen Kunden.",
                "Betreuung des Kunden",
                "Kunden betreut",
            ),
            (
                "Sie betreuen Kunden.",
                "Den Kunden betreut",
                "Kunden betreut",
            ),
            (
                "Sie betreuen Kunden.",
                "Kunden betreut",
                "Betreuung der Kunden",
            ),
            (
                "Sie betreuen Kunden.",
                "Kunden betreut",
                "Die Kunden betreut",
            ),
            (
                "Sie betreuen Kunden.",
                "Kunden betreut",
                "Alle Kunden betreut",
            ),
            // Time and duration.
            (
                "Sie erstellen Angebote.",
                "Angebote erstellt",
                "Angebote erstellen",
            ),
            ("Sie betreuen Kunden.", "Kunden betreut", "Betreue Kunden"),
            (
                "Sie betreuen Kunden.",
                "Kunden betreut",
                "Laufende Betreuung von Kunden",
            ),
            (
                "Sie betreuen Kunden.",
                "Kunden betreut",
                "Langjährige Betreuung von Kunden",
            ),
            (
                "Sie betreuen Kunden.",
                "Kunden betreut",
                "Ich betreue Kunden",
            ),
            // Role and level.
            (
                "Sie übernehmen die Teamleitung im Lager.",
                "Unterstützung der Teamleitung im Lager",
                "Teamleitung im Lager übernommen",
            ),
            (
                "Sie leiten Projekte.",
                "Projekte koordiniert",
                "Projekte geleitet",
            ),
            (
                "Sie leiten Projekte.",
                "Mitarbeit in Projekten",
                "Projekte geleitet",
            ),
            (
                "Sie betreuen Kunden.",
                "Betreuung von Kunden",
                "Kunden eigenverantwortlich betreut",
            ),
            (
                "Sie betreuen Kunden.",
                "Mithilfe bei der Betreuung von Kunden",
                "Kunden betreut",
            ),
            (
                "Sie betreuen Kunden.",
                "Gelegentlich Kunden betreut",
                "Kunden betreut",
            ),
            (
                "Sie pflegen Patienten.",
                "Patienten unter Anleitung gepflegt",
                "Patienten gepflegt",
            ),
            (
                "Sie pflegen Patienten.",
                "Patienten unter Anleitung gepflegt",
                "Pflege von Patienten unter Anleitung",
            ),
            (
                "Sie betreuen Kunden im Praktikum.",
                "Kunden im Praktikum betreut",
                "Betreuung von Kunden im Praktikum",
            ),
            // "By colleagues" or "of colleagues".
            (
                "Sie prüfen Berichte.",
                "Berichte von Kollegen geprüft",
                "Prüfung von Berichten von Kollegen",
            ),
            // With patience or patient people.
            (
                "Sie betreuen Kinder.",
                "Kinder mit Geduld betreut",
                "Betreuung von Kindern mit Geduld",
            ),
            // The noun can name whoever held the exam or the course.
            (
                "Sie prüfen Rechnungen für die Handwerkskammer.",
                "Prüfung der Handwerkskammer",
                "Die Handwerkskammer geprüft",
            ),
            (
                "Sie schulen Lieferanten.",
                "Schulung von Lieferanten",
                "Lieferanten geschult",
            ),
            (
                "Sie schulen externe Anbieter.",
                "Schulung externer Anbieter",
                "Externe Anbieter geschult",
            ),
            (
                "Sie beraten Musterfirma.",
                "Beratung von Musterfirma",
                "Musterfirma beraten",
            ),
            // Neighbouring but different activities.
            (
                "Sie prüfen Rechnungen.",
                "Rechnungen erfasst",
                "Rechnungen geprüft",
            ),
            (
                "Sie warten Maschinen.",
                "Reinigung von Maschinen",
                "Maschinen gewartet",
            ),
            (
                "Sie betreuen Kunden.",
                "Kunden betreuen lassen",
                "Kunden betreut",
            ),
            (
                "Sie betreuen Kunden.",
                "Kunden nicht betreut",
                "Kunden betreut",
            ),
            (
                "Sie erstellen Angebote.",
                "Vorlagen für Angebote erstellt",
                "Angebote für Vorlagen erstellt",
            ),
        ],
    );
}

#[test]
fn lines_that_are_not_an_activity_stay_untouched() {
    reject_all(
        finished,
        &[
            ("Kenntnisse in SAP.", "SAP, Excel, Word", "Excel, SAP, Word"),
            (
                "Kenntnisse in SAP.",
                "Kenntnisse in SAP und Excel",
                "Kenntnisse in Excel und SAP",
            ),
            (
                "Verkauf und Kasse.",
                "Kasse, Verkauf und Beratung",
                "Verkauf, Beratung und Kasse",
            ),
            (
                "Verkäufer für Bremen.",
                "Verkäufer bei Beispielmarkt",
                "Bei Beispielmarkt Verkäufer",
            ),
            (
                "Sie betreuen Kunden.",
                "2015 bis 2018 Betreuung von Kunden",
                "2015 bis 2018 Kunden betreut",
            ),
            (
                "Sie betreuen Kunden.",
                "Betreuung von 20 Kunden",
                "20 Kunden betreut",
            ),
            (
                "Sie betreuen Kunden.",
                "Aufgaben: Betreuung von Kunden",
                "Aufgaben: Kunden betreut",
            ),
            (
                "Sie pflegen Kontakte.",
                "Betreuung von Kontakten der Beispiel GmbH",
                "Kontakte der Beispiel GmbH betreut",
            ),
        ],
    );
    // Even the harmless exchange of order needs a complete line of its own.
    let job = "Sie prüfen Rechnungen.";
    let from = "Angebote erstellt und Rechnungen geprüft";
    let to = "Rechnungen geprüft und Angebote erstellt";
    for cv in [
        // Headings, wrapped lines and items that qualify each other.
        format!("{from}\n• Ablage sortiert"),
        format!("{from}\n\n• Ablage sortiert"),
        format!("• Zusammen mit der Kollegin\n  {from}"),
        format!("Zusammen mit der Kollegin\n{from}"),
        format!("Musterfirma, Bremen\n{from}"),
        format!("• Hilfe für\n• {from}"),
        format!("• {from}\n  und versendet"),
        format!("• {from}\n• und versendet"),
        format!("• {from}\n  - nur als Vertretung"),
        format!("• {from}\nlassen"),
        format!("• {from}\n• {from}"),
        format!("• {to}\n• {from}"),
        // Goals, denials and other people's work.
        format!("Lernziele\n• {from}"),
        format!("Keine Erfahrung mit:\n• {from}"),
        format!("Aufgaben der Kollegin:\n• {from}"),
        format!("Ich möchte lernen:\n• Ablage\n• {from}"),
    ] {
        assert!(suggest(job, &cv, from, to).is_err(), "{cv}");
    }
    for cv in [
        from.to_owned(),
        format!("Berufserfahrung\n• Ablage sortiert\n• {from}\n• Post verteilt"),
        format!("2015 – heute Beispielwerk\r\n- {from}\r\n\r\nSprachen\r\nDeutsch"),
        format!("Ablage sortiert.\n\n{from}.\n"),
    ] {
        let from = if cv.contains(&format!("{from}.")) {
            format!("{from}.")
        } else {
            from.to_owned()
        };
        let proposal = suggest(job, &cv, &from, to);
        assert!(
            proposal.is_ok_and(|p| p.draft == cv.replace(&from, to)),
            "{cv}"
        );
    }
}

#[test]
fn bullet_changes_remain_individual_choices() {
    let cv = "2015 – 2018 Beispielwerk\n• Betreuung von Kunden\n• Angebote erstellt und Rechnungen geprüft\n";
    let job = "Sie betreuen Kunden. Sie prüfen Rechnungen.";
    let reply = json!({"edits":[
        {"job_quote":"Sie prüfen Rechnungen.","cv_quote":"Angebote erstellt und Rechnungen geprüft",
         "rewrite":"Rechnungen geprüft und Angebote erstellt"},
        {"job_quote":"Sie betreuen Kunden.","cv_quote":"Betreuung von Kunden",
         "rewrite":"Kunden eigenverantwortlich betreut"},
    ]});
    let mixed = checked(&reply.to_string(), job, cv, &AtomicBool::new(false)).unwrap();
    assert_eq!((mixed.changes.len(), mixed.omitted), (1, 1));
    let reply = reply.to_string().replace(" eigenverantwortlich", "");
    let both = checked(&reply, job, cv, &AtomicBool::new(false)).unwrap();
    assert_eq!((both.changes.len(), both.omitted), (2, 0));
    assert!(both.changes.iter().all(|change| !change.shortened));
    assert_eq!(
        both.selected(cv, &[true, false]).unwrap(),
        cv.replace("Betreuung von Kunden", "Kunden betreut")
    );
    assert!(both.selected(cv, &[false, false]).is_err());
}

#[test]
fn a_very_long_line_is_compared_in_reasonable_time() {
    let from = vec!["Angebote erstellt"; 25].join(", ");
    let to = format!("{from}, Kunden betreut");
    let start = std::time::Instant::now();
    assert!(suggest("Sie erstellen Angebote.", &from, &from, &to).is_err());
    assert!(start.elapsed().as_secs() < 5, "{:?}", start.elapsed());
}

#[test]
fn bullets_from_many_occupations_can_be_reworded() {
    accept_all(
        finished,
        &[
            (
                "Sie verpacken Pakete.",
                "Waren kommissioniert und Pakete verpackt",
                "Pakete verpackt und Waren kommissioniert",
            ),
            (
                "Sie beraten Kunden.",
                "Kasse geführt, Regale eingeräumt und Kunden beraten",
                "Kunden beraten, Kasse geführt und Regale eingeräumt",
            ),
            (
                "Sie verkaufen Backwaren.",
                "Verkauf von Backwaren",
                "Backwaren verkauft",
            ),
            (
                "Sie pflegen Bestände in SAP.",
                "Pflege der Bestände in SAP",
                "Die Bestände in SAP gepflegt",
            ),
            (
                "Sie prüfen Lieferscheine.",
                "Waren an Kunden ausgeliefert und Lieferscheine geprüft",
                "Lieferscheine geprüft und Waren an Kunden ausgeliefert",
            ),
            (
                "Sie vereinbaren Termine.",
                "Vereinbarung von Terminen",
                "Termine vereinbart",
            ),
            (
                "Sie bearbeiten eingehende Anträge.",
                "Bearbeitung der eingehenden Anträge",
                "Die eingehenden Anträge bearbeitet",
            ),
            (
                "Sie erstellen Berichte in Excel.",
                "Statistische Berichte in Excel erstellt",
                "Erstellung von statistischen Berichten in Excel",
            ),
            (
                "Sie werten Kundendaten mit Excel aus.",
                "Kundendaten mit Excel ausgewertet",
                "Mit Excel Kundendaten ausgewertet",
            ),
            (
                "Sie erfassen Belege in DATEV.",
                "Belege in DATEV erfasst",
                "In DATEV Belege erfasst",
            ),
            (
                "Sie reparieren Geräte.",
                "Reparatur defekter Geräte",
                "Defekte Geräte repariert",
            ),
            (
                "Sie montieren Bauteile im Werk.",
                "Bauteile im Werk montiert",
                "Im Werk Bauteile montiert",
            ),
            (
                "Sie verlegen Kabel.",
                "Schaltschränke montiert und Kabel verlegt",
                "Kabel verlegt und Schaltschränke montiert",
            ),
            (
                "Sie warten Anlagen.",
                "Wartung der Anlagen",
                "Anlagen gewartet",
            ),
            (
                "Sie versorgen Patienten.",
                "Versorgung von Patienten",
                "Patienten versorgt",
            ),
            (
                "Sie betreuen Kinder.",
                "Betreuung von Kindern mit Förderbedarf",
                "Kinder mit Förderbedarf betreut",
            ),
            (
                "Sie bereiten Speisen zu.",
                "Tische gereinigt und Speisen zubereitet",
                "Speisen zubereitet und Tische gereinigt",
            ),
            (
                "Sie betreuen Gäste.",
                "Getränke serviert und Gäste betreut",
                "Gäste betreut und Getränke serviert",
            ),
            (
                "Sie entwickeln Software.",
                "Entwicklung von Software",
                "Software entwickelt",
            ),
            (
                "Sie dokumentieren Schnittstellen.",
                "Server installiert, Netzwerke konfiguriert und Schnittstellen dokumentiert",
                "Schnittstellen dokumentiert, Server installiert, Netzwerke konfiguriert",
            ),
            (
                "Sie gestalten Broschüren.",
                "Gestaltung von Broschüren für Kunden",
                "Broschüren für Kunden gestaltet",
            ),
            (
                "Sie übersetzen Texte.",
                "Übersetzung technischer Texte",
                "Technische Texte übersetzt",
            ),
            (
                "Sie schulen Mitarbeiter.",
                "Schulung von Mitarbeitern",
                "Mitarbeiter geschult",
            ),
            (
                "Sie buchen Reisen.",
                "Buchen von Reisen und Vereinbaren von Terminen",
                "Vereinbarung von Terminen und Buchung von Reisen",
            ),
        ],
    );
}

#[test]
fn tempting_changes_in_many_occupations_are_rejected() {
    let cases = [
        // A smaller share of the work must not become all of it.
        (
            "Sie warten Anlagen.",
            "Assistenz bei der Wartung von Anlagen",
            "Anlagen gewartet",
        ),
        (
            "Sie erstellen Angebote.",
            "Zuarbeit für die Erstellung von Angeboten",
            "Angebote erstellt",
        ),
        (
            "Sie leiten das Lager.",
            "Vertretung der Lagerleitung",
            "Lagerleitung übernommen",
        ),
        (
            "Sie führen Teams.",
            "Teams begleitet und Schulungen organisiert",
            "Teams geführt und Schulungen organisiert",
        ),
        (
            "Sie entwickeln Software.",
            "Software getestet",
            "Software entwickelt",
        ),
        (
            "Sie verantworten den Einkauf.",
            "Bestellungen im Einkauf erfasst",
            "Einkauf verantwortet und Bestellungen erfasst",
        ),
        (
            "Sie beraten Kunden.",
            "Kunden an Kollegen vermittelt",
            "Kunden beraten",
        ),
        (
            "Sie unterrichten Klassen.",
            "Lehrkräfte beim Unterrichten von Klassen unterstützt",
            "Klassen unterrichtet",
        ),
        (
            "Sie reparieren Geräte.",
            "Reparatur von Geräten beauftragt",
            "Geräte repariert",
        ),
        (
            "Sie reparieren Geräte.",
            "Reparatur von Geräten durch Fachbetriebe",
            "Geräte repariert",
        ),
        (
            "Sie reparieren Geräte.",
            "Geräte durch Fachbetriebe repariert",
            "Reparatur von Geräten durch Fachbetriebe",
        ),
        (
            "Sie organisieren Messen.",
            "Organisation von Messen begleitet",
            "Messen organisiert",
        ),
        // Level, amount and restriction.
        (
            "Sie pflegen Bewohner.",
            "Bewohner teilweise gepflegt",
            "Bewohner gepflegt",
        ),
        (
            "Sie bedienen Maschinen.",
            "Maschinen nach Einweisung bedient",
            "Maschinen bedient",
        ),
        (
            "Sie schweißen Rohre.",
            "Einfache Rohre geschweißt",
            "Rohre geschweißt",
        ),
        (
            "Sie warten Anlagen.",
            "Kleine Anlagen gewartet",
            "Anlagen gewartet",
        ),
        (
            "Sie warten Anlagen.",
            "Anlagen gewartet",
            "Anlagen fachgerecht gewartet",
        ),
        (
            "Sie beraten Kunden.",
            "Kunden beraten",
            "Kunden umfassend beraten",
        ),
        (
            "Sie verkaufen Waren.",
            "Waren verkauft",
            "Waren erfolgreich verkauft",
        ),
        (
            "Sie erstellen Berichte.",
            "Interne Berichte erstellt",
            "Berichte erstellt",
        ),
        (
            "Sie erstellen Berichte.",
            "Berichte erstellt",
            "Interne Berichte erstellt",
        ),
        (
            "Sie erstellen Berichte.",
            "Interne Berichte erstellt",
            "Erstellung externer Berichte",
        ),
        (
            "Sie bearbeiten Aufträge.",
            "Interne Aufträge bearbeitet",
            "Externe Aufträge bearbeitet",
        ),
        (
            "Sie betreuen Projekte.",
            "Projekt betreut",
            "Projekte betreut",
        ),
        (
            "Sie betreuen Kunden.",
            "Kundin betreut",
            "Betreuung von Kundinnen",
        ),
        (
            "Sie gestalten Kataloge.",
            "Den Katalog gestaltet",
            "Gestaltung von Katalogen",
        ),
        (
            "Sie betreuen das Lager.",
            "Betreuung des Lagers",
            "Lager betreut",
        ),
        // Time.
        (
            "Sie prüfen Rechnungen.",
            "Rechnungen geprüft",
            "Prüfe Rechnungen",
        ),
        (
            "Sie prüfen Rechnungen.",
            "Rechnungen geprüft",
            "Derzeit Rechnungen geprüft",
        ),
        (
            "Sie schulen Mitarbeiter.",
            "Mitarbeiter geschult",
            "Mitarbeiter regelmäßig geschult",
        ),
        ("Sie planen Touren.", "Touren geplant", "Planung von Touren"),
        (
            "Sie organisieren Schulungen.",
            "Schulung zum Schweißer",
            "Zum Schweißer geschult",
        ),
        // Another person, object or tool.
        (
            "Sie betreuen Eltern.",
            "Kinder von Eltern betreut",
            "Eltern von Kindern betreut",
        ),
        (
            "Sie beraten Kunden.",
            "Kunden der Filiale beraten",
            "Filiale der Kunden beraten",
        ),
        (
            "Sie liefern an Kunden.",
            "Waren von Kunden ausgeliefert",
            "Waren an Kunden ausgeliefert",
        ),
        (
            "Sie installieren Server.",
            "Server für Netzwerke installiert",
            "Netzwerke für Server installiert",
        ),
        (
            "Sie erfassen Belege in SAP.",
            "Belege in DATEV erfasst",
            "Belege in SAP erfasst",
        ),
        (
            "Sie erstellen Tabellen in Excel.",
            "Tabellen erstellt",
            "Tabellen in Excel erstellt",
        ),
        (
            "Sie erstellen Tabellen in Excel.",
            "Tabellen in Excel erstellt",
            "Tabellen erstellt",
        ),
        (
            "Sie schulen Mitarbeiter in Excel.",
            "Mitarbeiter in Excel geschult",
            "In Excel Mitarbeiter geschult",
        ),
        (
            "Sie testen Software mit Python.",
            "Entwicklung von Software mit Python",
            "Mit Python Software entwickelt",
        ),
        (
            "Sie reinigen Räume.",
            "Räume gereinigt und desinfiziert",
            "Desinfiziert und Räume gereinigt",
        ),
        (
            "Sie betreuen Kinder.",
            "Kinder betreut und Eltern beraten",
            "Eltern betreut und Kinder beraten",
        ),
        (
            "Sie kochen Speisen.",
            "Speisen zubereitet, serviert und Tische gereinigt",
            "Tische gereinigt, Speisen serviert und zubereitet",
        ),
        (
            "Sie erstellen Pläne.",
            "Kunden Angebote erstellt",
            "Angebote erstellt und Kunden beraten",
        ),
        (
            "Sie verkaufen Schmuck.",
            "Uhren- und Schmuckteile verkauft",
            "Schmuckteile und Uhren verkauft",
        ),
        (
            "Sie verkaufen Waren.",
            "Nichts verkauft und Waren sortiert",
            "Waren sortiert und Nichts verkauft",
        ),
        (
            "Sie montieren Möbel.",
            "Selbst gebaute Möbel montiert",
            "Möbel selbst montiert",
        ),
        (
            "Sie prüfen Rechnungen.",
            "Rechnungen geprüft und freigegeben",
            "Freigegeben und Rechnungen geprüft",
        ),
    ];
    reject_all(finished, &cases);
    reject_all(bullet, &cases);
}
