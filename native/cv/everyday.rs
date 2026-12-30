//! Ordinary CV lines from different occupations. Invented examples only.
//! They check whole classes of wording, not one particular report.

use super::{comparison, sentence_end, skill_passages};
use crate::{
    documents::evidence,
    model::{Entry, Profile},
};

fn open_checks(cv: &str, claim: &str) -> usize {
    let profile = Profile {
        cv: cv.into(),
        ..Default::default()
    };
    let entry = Entry {
        letter: claim.into(),
        ..Default::default()
    };
    evidence(&entry, &profile, chrono::Local::now().date_naive())
        .statements
        .iter()
        .map(|s| s.confirmations.len())
        .sum()
}

fn known(cv: &str) -> Vec<String> {
    skill_passages(cv, &[])
        .known
        .into_iter()
        .map(|(name, _)| name)
        .collect()
}

fn all_own(cases: &[(&str, &[&str])]) {
    let wrong: Vec<_> = cases
        .iter()
        .filter(|(cv, expected)| known(cv) != *expected)
        .map(|(cv, _)| format!("{cv:?} -> {:?}", known(cv)))
        .collect();
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

fn none_own(cases: &[&str]) {
    let wrong: Vec<_> = cases
        .iter()
        .filter(|cv| !known(cv).is_empty())
        .map(|cv| format!("{cv:?} -> {:?}", known(cv)))
        .collect();
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

#[test]
fn words_that_resemble_a_goal_are_ordinary_experience() {
    all_own(&[
        (
            "Machine Learning mit Python",
            &["Machine Learning", "Python"],
        ),
        ("Deep Learning", &["Deep Learning"]),
        ("E-Learning-Kurse mit PowerPoint erstellt", &["PowerPoint"]),
        (
            "Beratung von Interessenten, Pflege der Daten in Salesforce",
            &["Salesforce"],
        ),
        (
            "Interessenvertretung im Betriebsrat, Arbeitsrecht",
            &["Arbeitsrecht"],
        ),
        ("Ausbildung von Lernenden im Schweißen", &["Schweißen"]),
        ("Planen von Touren mit SAP", &["SAP"]),
        (
            "Planer für Großküchen, Zeichnungen in AutoCAD",
            &["AutoCAD"],
        ),
        ("Ziele im Vertrieb regelmäßig übertroffen", &["Vertrieb"]),
        (
            "Vorhaben mit Budget geleitet, Controlling",
            &["Controlling"],
        ),
        ("Achieved all sales goals, reports in Excel", &["Excel"]),
    ]);
}

#[test]
fn one_bullet_never_changes_the_meaning_of_the_next() {
    all_own(&[
        (
            "- Mein Ziel war ein sauberes Lager\n- Bestandsführung in SAP\n- Listen in Excel",
            &["SAP", "Excel"],
        ),
        (
            "• Suche nach Fachkräften für Stellen im Haus\n• Lohnabrechnung mit DATEV",
            &["Lohnabrechnung", "DATEV"],
        ),
    ]);
    // A bullet that announces a list still applies to it.
    none_own(&["- Ich möchte lernen:\n- SAP\n- Excel"]);
}

#[test]
fn examples_duties_and_machine_settings_remain_the_authors_work() {
    all_own(&[
        (
            "Gute Kenntnisse in Büroprogrammen, wie Excel und PowerPoint",
            &["Excel", "PowerPoint"],
        ),
        (
            "Umgang mit Programmen, wie z. B. Excel und SAP.",
            &["Excel", "SAP"],
        ),
        (
            "Dazu gehört auch die Vorbereitung zur Lohnabrechnung mit DATEV",
            &["Lohnabrechnung", "DATEV"],
        ),
        (
            "Angehörige über die Pflege informiert, Dokumentation in SAP",
            &["SAP"],
        ),
        (
            "Einstellen der CNC-Maschinen und Einarbeiten neuer Mitarbeiter",
            &["CNC"],
        ),
        (
            "CNC-Maschinen eingestellt und Mitarbeiter eingewiesen",
            &["CNC"],
        ),
        (
            "Mitarbeiter eingewiesen und CNC-Anlagen eingestellt",
            &["CNC"],
        ),
        ("Unterlagen von Mitarbeitern in DATEV geprüft", &["DATEV"]),
    ]);
    none_own(&[
        "Ich habe gesehen, wie Kollegen mit SAP arbeiten.",
        "Ich habe gelernt, wie SAP funktioniert.",
        "Ich habe von SAP gehört.",
        "Ich habe mich über SAP informiert.",
        "Mitarbeiter mit SAP-Kenntnissen eingestellt",
    ]);
}

#[test]
fn a_desired_position_is_not_a_past_one() {
    none_own(&[
        "Ich strebe eine Tätigkeit im Vertrieb an.",
        "Angestrebte Position: Teamleitung mit Personalverantwortung",
        "Wunschposition: Sachbearbeitung im Controlling",
        "Gesuchte Stelle: Mitarbeit im Vertrieb",
        "Gewünschter Einsatzbereich: Logistik",
        "Ich suche eine neue Herausforderung im Vertrieb.",
        "Auf der Suche nach einer Anstellung im Controlling",
        "Berufliches Ziel: Vertrieb",
        "Looking for a position in Controlling.",
        "Seeking a role in Controlling",
        "Ich suche eine neue\nStelle im Vertrieb.",
        "Einstieg in den Vertrieb gesucht",
        "Ich wäre gern im Vertrieb tätig.",
        "Ich hoffe auf eine Stelle im Vertrieb.",
        "Wunsch: Vertrieb",
        "Offen für Aufgaben im Vertrieb",
    ]);
    all_own(&[
        ("Suche nach Fehlern in SQL-Abfragen", &["SQL"]),
        ("Weiterbildung Excel\nTouren geplant", &["Excel"]),
    ]);
}

#[test]
fn willingness_and_booked_training_are_not_yet_a_skill() {
    none_own(&[
        "Ich bin bereit, mich in SAP einzuarbeiten.",
        "Ich arbeite mich gern in SAP ein.",
        "Bereitschaft zur Weiterbildung in SAP",
        "Weiterbildung in SAP geplant",
        "Ich habe vor, einen SAP-Kurs zu machen.",
    ]);
    all_own(&[
        ("Ich habe mich in SAP eingearbeitet.", &["SAP"]),
        ("Weiterbildung in SAP abgeschlossen", &["SAP"]),
        ("Touren mit SAP geplant", &["SAP"]),
        ("Ich habe vor Ort mit SAP gearbeitet.", &["SAP"]),
    ]);
}

#[test]
fn missing_or_unknown_skills_are_denials_in_everyday_wording() {
    let lines = [
        "Mir fehlt Erfahrung mit SAP.",
        "Mir fehlt leider noch jede Praxis mit SAP.",
        "Mir fehlen Kenntnisse in Excel und SAP.",
        "Mit SAP bin ich nicht vertraut.",
        "SAP ist mir unbekannt.",
        "Von SAP habe ich keine Ahnung.",
        "SAP: nein",
        "Ich hatte bisher keinen Kontakt mit SAP.",
        "Mit SAP hatte ich bisher nichts zu tun.",
        "Erfahrung mit SAP habe ich keine.",
        "Ich habe keinerlei Erfahrung mit SAP.",
        "Kenntnisse in SAP fehlen mir noch.",
        "SAP: keine Vorkenntnisse",
        "Mit SAP kenne ich mich nicht aus.",
    ];
    none_own(&lines);
    for line in lines {
        let cv = format!("Ich buche Waren in SAP.\n\n{line}");
        assert_eq!(comparison(&cv, "SAP").conflicting, ["SAP"], "{line}");
    }
    all_own(&[
        ("Mit SAP habe ich keine Probleme.", &["SAP"]),
        ("Es fehlte nie an Aufträgen, Buchung in SAP", &["SAP"]),
    ]);
}

#[test]
fn work_done_by_somebody_else_is_not_mine_in_either_word_order() {
    none_own(&[
        "Meine Kollegen übernahmen die Lohnabrechnung.",
        "Die Lohnabrechnung erledigte ein externer Dienstleister.",
        "Das Schweißen übernahm mein Kollege.",
        "Mein Bruder arbeitet mit SAP.",
        "Unser Betrieb hat SAP eingeführt.",
        "Unser Steuerberater erstellte die Lohnabrechnung.",
        "Meine Mitarbeiter haben die Lohnabrechnung gemacht.",
    ]);
    all_own(&[
        ("Ich übernahm die Lohnabrechnung.", &["Lohnabrechnung"]),
        ("Die Kundendatenbank entwickelt, SQL", &["SQL"]),
        (
            "Die Lohnabrechnung übernahm ich von einem Kollegen.",
            &["Lohnabrechnung"],
        ),
    ]);
}

#[test]
fn a_replaced_tool_or_the_job_of_a_colleague_is_only_a_mention() {
    let mentions = [
        ("Statt SAP habe ich Excel genutzt.", "SAP", &["Excel"][..]),
        ("Excel statt SAP genutzt", "SAP", &["Excel"]),
        ("Anstelle von SAP nutzte ich Excel.", "SAP", &["Excel"]),
        ("Anstatt mit SAP arbeite ich mit Excel.", "SAP", &["Excel"]),
        ("Used Excel instead of SAP", "SAP", &["Excel"]),
        ("Zusammenarbeit mit SAP-Beratern", "SAP", &[]),
        (
            "Enge Zusammenarbeit mit externen SAP-Beratern, Pflege der Daten in Excel",
            "SAP",
            &["Excel"],
        ),
        ("Abstimmung mit dem SAP-Team", "SAP", &[]),
        ("Schnittstelle zur SAP-Abteilung", "SAP", &[]),
        (
            "Ich arbeite eng mit Java-Entwicklern zusammen.",
            "Java",
            &[],
        ),
        ("Mit SAP-Beratern zusammengearbeitet", "SAP", &[]),
    ];
    for (cv, foreign, own) in mentions {
        assert_eq!(known(cv), own, "{cv}");
        let found = comparison(cv, foreign);
        assert_eq!(found.mentioned, [foreign], "{cv}");
        assert!(found.evidence.is_empty(), "{cv}");
        // Not using it in one place does not contradict using it elsewhere.
        let both = format!("{cv}\n\nIch buche Waren in {foreign}.");
        let found = comparison(&both, foreign);
        assert_eq!(found.matched, [foreign], "{cv}");
        assert_eq!(found.evidence, [format!("Ich buche Waren in {foreign}.")]);
        assert_eq!(open_checks(cv, &format!("Ich nutze {foreign}.")), 1, "{cv}");
    }
    all_own(&[
        ("SAP statt Excel eingeführt", &["SAP"]),
        ("SAP-Berater bei einem Handelshaus", &["SAP"]),
        ("Tätigkeit als SAP-Berater", &["SAP"]),
        ("Java-Entwickler im Team mit fünf Personen", &["Java"]),
        ("Zusammenarbeit mit dem Einkauf in SAP", &["SAP"]),
        ("Zusammenarbeit mit Kunden über SAP", &["SAP"]),
        ("Mit SAP-Kenntnissen den Einkauf unterstützt", &["SAP"]),
        ("Leitung des SAP-Teams", &["SAP"]),
    ]);
}

#[test]
fn a_replaced_tool_neither_confirms_an_own_entry_nor_lifts_a_limitation() {
    // A word entered by hand that is not in the dictionary.
    let confirmed = ["Korbflechten".to_owned()];
    for cv in [
        "Statt Korbflechten Seilerei unterrichtet",
        "Zusammenarbeit mit Korbflechten-Dienstleistern",
    ] {
        let found = skill_passages(cv, &confirmed);
        assert!(found.known.is_empty(), "{cv}");
        assert_eq!(found.mentioned, confirmed, "{cv}");
    }
    let found = skill_passages("Korbflechten statt Seilerei unterrichtet", &confirmed);
    assert_eq!(found.known.len(), 1);
    // The only real source is a basic course. The other line changes nothing.
    let basic = "Grundkenntnisse in SAP";
    for cv in [
        basic.to_owned(),
        format!("Excel statt SAP genutzt\n\n{basic}"),
        format!("{basic}\n\nZusammenarbeit mit SAP-Beratern"),
    ] {
        assert_eq!(open_checks(&cv, "Ich nutze SAP."), 1, "{cv}");
    }
    assert_eq!(
        open_checks(
            &format!("{basic}\n\nWareneingang in SAP gebucht"),
            "Ich nutze SAP."
        ),
        0
    );
}

#[test]
fn abbreviations_and_dates_do_not_end_a_sentence() {
    for text in [
        "mind. 3 Jahre",
        "max. 10 Stunden",
        "seit dem 15. März 2020",
        "ca. 20 Std. pro Woche",
        "Führerschein Kl. B",
        "2 Mio. Euro",
    ] {
        let at = text.rfind('.').unwrap();
        assert!(!sentence_end(text, at), "{text}");
    }
    for text in [
        "Ich nutze SAP. Danach",
        "seit 2020. Danach",
        "Klasse 10. Ich",
    ] {
        let at = text.rfind('.').unwrap();
        assert!(sentence_end(text, at), "{text}");
    }
}

#[test]
fn a_new_letter_asks_about_missing_experience_but_not_about_attested_work() {
    for cv in [
        "Mir fehlt Erfahrung mit SAP.",
        "SAP ist mir unbekannt.",
        "Angestrebte Position: Sachbearbeitung mit SAP",
        "Ich arbeite mich gern in SAP ein.",
    ] {
        assert_eq!(open_checks(cv, "Ich nutze SAP."), 1, "{cv}");
    }
    for cv in [
        "- Planen von Touren\n- Wareneingang mit SAP",
        "- Beratung von Interessenten\n- Pflege der Stammdaten in SAP",
        "Büroprogramme, wie Excel und SAP",
    ] {
        assert_eq!(open_checks(cv, "Ich nutze SAP."), 0, "{cv}");
    }
}

#[test]
fn a_very_long_line_is_checked_in_reasonable_time() {
    let line = "CNC-Maschinen eingestellt und Mitarbeiter eingewiesen, wie Excel, ".repeat(3000);
    let start = std::time::Instant::now();
    skill_passages(&line, &[]);
    assert!(start.elapsed().as_secs() < 20, "{:?}", start.elapsed());
}

#[test]
fn own_work_after_a_recruiting_clause_counts_but_the_recruited_skill_never_does() {
    all_own(&[
        (
            "Ich habe Entwickler mit SQL-Erfahrung gesucht, Rust nutze ich täglich.",
            &["Rust"],
        ),
        (
            "Ich habe Entwickler mit\nSQL-Erfahrung gesucht, Rust nutze ich täglich.",
            &["Rust"],
        ),
        (
            "Ich suchte Bewerber mit SAP-Kenntnissen; mit Excel arbeite ich seit fünf Jahren.",
            &["Excel"],
        ),
        (
            "Ich habe Entwickler mit Java-Erfahrung eingestellt, ich nutze selbst Rust und SQL.",
            &["Rust", "SQL"],
        ),
        (
            "Dolmetscher für Polnisch gesucht, Englisch spreche ich fließend.",
            &["Englisch"],
        ),
        (
            "Mitarbeiter mit CNC-Erfahrung eingestellt, das Schweißen übernahm ich selbst.",
            &["Schweißen"],
        ),
        (
            "Fachkräfte mit SAP-Erfahrung rekrutiert, mit Salesforce habe ich täglich gearbeitet.",
            &["Salesforce"],
        ),
        (
            "- Mitarbeiter mit SAP-Kenntnissen eingestellt, Lohnabrechnung mit DATEV",
            &["Lohnabrechnung", "DATEV"],
        ),
        (
            "Mitarbeiter mit Excel-Kenntnissen eingestellt, Wareneingang in SAP gebucht.",
            &["SAP"],
        ),
        (
            "Pflege der Stammdaten in Excel, Mitarbeiter mit SQL-Kenntnissen eingestellt, Löhne mit DATEV abgerechnet",
            &["Excel", "DATEV"],
        ),
        (
            "- 2019 – 2022: Mitarbeiter mit SAP-Kenntnissen eingestellt, Tourenplanung mit Excel, Rust",
            &["Excel"],
        ),
        (
            "Bewerber mit SAP-Erfahrung gesucht, die Lohnabrechnung erstelle ich mit DATEV",
            &["Lohnabrechnung", "DATEV"],
        ),
        (
            "Mitarbeiter mit Excel-Erfahrung gesucht, die Waren buche ich täglich in SAP",
            &["SAP"],
        ),
        (
            "Verkäufer als Mitarbeiter gesucht, täglich arbeite ich mit Salesforce",
            &["Salesforce"],
        ),
        // The same skill can be both recruited and used.
        (
            "Entwickler mit Rust-Erfahrung gesucht, Rust nutze ich täglich.",
            &["Rust"],
        ),
    ]);
    none_own(&[
        // A list goes on with what the others were expected to know.
        "Bewerber mit SQL-Erfahrung gesucht, Rust, Python",
        "Bewerber mit SQL-Erfahrung gesucht, Lohnabrechnung mit DATEV",
        "Bewerber mit SQL-Erfahrung eingestellt, Rust, Python",
        "Mitarbeiter mit SQL-Erfahrung eingestellt, Kenntnisse in Rust",
        "Mitarbeiter mit SQL-Erfahrung eingestellt, Schwerpunkt Rust",
        "Mitarbeiter mit SQL-Erfahrung eingestellt, Lohnabrechnung mit DATEV erforderlich",
        "Mitarbeiter mit SQL-Erfahrung eingestellt, Lohnabrechnung mit DATEV, beides war Pflicht",
        "Mitarbeiter für zwei Bereiche eingestellt, Lohnabrechnung mit DATEV",
        "Bewerber mit Erfahrung im Lager, Lohnabrechnung mit DATEV, Excel gesucht",
        // Somebody else does the work.
        "Entwickler eingestellt, die Rust nutzen",
        "Entwickler eingestellt, mit denen ich Rust einführte",
        "Entwickler eingestellt, Rust nutzen sie täglich",
        "Entwickler eingestellt, Rust nutzt das Team",
        "Entwickler eingestellt, Rust nutze ich und SQL der Kunde",
        "Mitarbeiter eingestellt, in SAP geschult",
        "Mitarbeiter eingestellt, vorher mit SAP gearbeitet",
        "Mitarbeiter eingestellt, Löhne vom Steuerberater mit DATEV abgerechnet",
        "Der Chef hat Mitarbeiter eingestellt, Löhne mit DATEV abgerechnet",
        "Mitarbeiter wurden eingestellt, Löhne mit DATEV abgerechnet",
        "Bewerber interviewt, Rust nutze ich täglich, sagte einer",
        "Bewerber interviewt: Excel nutze ich, Rust nutze ich täglich",
        "Bewerber interviewt, Antwort: Rust nutze ich täglich",
        "Bewerber interviewt, „Rust nutze ich täglich“",
        "Mitarbeiter eingestellt, SAP pflegt der Dienstleister",
        "Entwickler gesucht, Rust und Python im Team",
        "Entwickler gesucht, wichtig war Rust, ich nutze es kaum",
        // A subject of the selection, a plan or a denial.
        "Entwickler gesucht, Rust nutze ich, Python war Pflicht",
        "Entwickler gesucht, Rust nutze ich noch nie",
        "Entwickler gesucht, nächstes Jahr nutze ich Rust",
        "Entwickler gesucht, falls ich Rust nutze",
        "Entwickler gesucht; Bald nutze ich Rust",
        "Entwickler gesucht; Vielleicht nutze ich Rust",
        "Entwickler gesucht; Kein Rust nutze ich",
        "Entwickler gesucht; Ab Januar nutze ich Rust",
        "Entwickler gesucht, in Kürze nutze ich Rust",
        "Entwickler gesucht, in Zukunft arbeite ich mit Rust",
        "Entwickler gesucht, mit Glück nutze ich Rust",
        "Entwickler gesucht, Rust nutze ich in Zukunft",
        "Entwickler gesucht, Rust nutze ich in 2028",
        "Entwickler gesucht; Demnächst arbeite ich mit Rust",
        "Entwickler gesucht; Hoffentlich nutze ich Rust",
        "Entwickler gesucht, Rust nutze ich in der Theorie",
        "Entwickler gesucht, Rust habe ich vorausgesetzt",
        "Mitarbeiter eingestellt, Weiterbildung in SAP",
        "Mitarbeiter eingestellt, Vertrieb, Controlling",
        "Entwickler gesucht, Rust nutze ich als Suchbegriff",
        "Entwickler gesucht, SQL-Kenntnisse nutze ich zur Vorauswahl",
        "Entwickler gesucht, Rust nutze ich nicht",
        "Entwickler gesucht, Rust nutze ich bald",
        "Entwickler gesucht, Rust nutzte ich gern",
        "Entwickler gesucht, in Rust arbeite ich mich ein",
        "Entwickler gesucht, Rust nutze ich täglich?",
        "Ich möchte Entwickler einstellen, Rust nutze ich täglich.",
        "Ich habe über SQL gelesen, Rust, Python",
    ]);
    assert_eq!(
        comparison(
            "Ich habe Entwickler mit SQL-Erfahrung gesucht, Rust nutze ich täglich.",
            "SQL und Rust"
        )
        .mentioned,
        ["SQL"]
    );
}

#[test]
fn a_new_letter_accepts_own_work_after_recruiting_but_asks_about_the_recruited_skill() {
    let cv = "Ich habe Entwickler mit SQL-Erfahrung gesucht, Rust nutze ich täglich.";
    assert_eq!(open_checks(cv, "Ich nutze Rust."), 0);
    assert_eq!(open_checks(cv, "Ich nutze SQL."), 1);
    let cv = "Mitarbeiter mit SAP-Kenntnissen eingestellt, Lohnabrechnung mit DATEV";
    assert_eq!(open_checks(cv, "Ich nutze DATEV."), 0);
    assert_eq!(open_checks(cv, "Ich nutze SAP."), 1);
    let cv = "Bewerber mit SQL-Erfahrung gesucht, Rust, Python";
    assert_eq!(open_checks(cv, "Ich nutze Rust."), 1);
}

#[test]
fn a_replaced_tool_is_only_a_mention_even_with_an_adjective_or_a_genitive() {
    for (cv, foreign, own) in [
        (
            "Lagerbestand in Excel statt im alten SAP geführt",
            "SAP",
            &["Excel"][..],
        ),
        (
            "Anstelle des bisherigen SAP-Systems Excel eingeführt",
            "SAP",
            &["Excel"],
        ),
        ("Anstelle SAP nutzte ich Excel", "SAP", &["Excel"]),
        (
            "Zeiterfassung mit SAP statt wie bisher mit Excel",
            "Excel",
            &["SAP"],
        ),
        (
            "Roboteranlage statt manuellem Schweißen bedient",
            "Schweißen",
            &[],
        ),
        (
            "Used Salesforce instead of the old HubSpot",
            "HubSpot",
            &["Salesforce"],
        ),
    ] {
        assert_eq!(known(cv), own, "{cv}");
        assert_eq!(comparison(cv, foreign).mentioned, [foreign], "{cv}");
    }
    all_own(&[
        ("SQL statt Excel und Python statt VBA", &["SQL", "Python"]),
        ("Statt nur Excel auch SAP eingesetzt", &["Excel", "SAP"]),
        ("Anstelle eines Kollegen SAP betreut", &["SAP"]),
        ("Statt in Teilzeit in Vollzeit SAP betreut", &["SAP"]),
        ("Schulungen fanden monatlich statt, Übung in SAP", &["SAP"]),
    ]);
}

#[test]
fn working_beside_specialists_is_no_own_skill_in_any_usual_wording() {
    for (cv, foreign, own) in [
        (
            "Gemeinsam mit SAP-Entwicklern Schnittstellen in ABAP programmiert",
            "SAP",
            &["ABAP"][..],
        ),
        ("Zusammen mit SAP-Beratern Abläufe aufgenommen", "SAP", &[]),
        ("Mit SAP-Beratern gearbeitet", "SAP", &[]),
        ("Abstimmung mit Küche, Einkauf und SAP-Team", "SAP", &[]),
        ("Zusammenarbeit mit 3 SAP-Beratern", "SAP", &[]),
        ("Zusammenarbeit mit SAP-FI-Beratern", "SAP", &[]),
        ("Austausch mit SAP MM-Beratern", "SAP", &[]),
        ("Zusammenarbeit mit dem SAP-Beraterteam", "SAP", &[]),
        ("Abstimmung mit dem SAP-Expertenteam", "SAP", &[]),
        ("Absprachen mit der SAP-Teamleitung", "SAP", &[]),
        ("Rücksprache mit dem DATEV-Support", "DATEV", &[]),
        ("Kommunikation mit Java/SQL-Entwicklern", "Java", &[]),
        ("Kommunikation mit Java/SQL-Entwicklern", "SQL", &[]),
    ] {
        assert_eq!(known(cv), own, "{cv}");
        assert_eq!(comparison(cv, foreign).mentioned, [foreign], "{cv}");
    }
}

#[test]
fn work_with_a_tool_is_not_mistaken_for_colleagues() {
    all_own(&[
        ("Mit Excel Teampläne für die Station abgestimmt", &["Excel"]),
        ("Mit Excel Team-Dienstpläne abgestimmt", &["Excel"]),
        ("Mit SAP Partnerdaten abgestimmt", &["SAP"]),
        ("Mit SAP im Team gearbeitet", &["SAP"]),
        ("Kommunikation mit Kunden und SAP-Administration", &["SAP"]),
        // The next entry or bullet says nothing about the previous one.
        ("Schnittstelle zu SAP\n\nEntwickler bei Muster", &["SAP"]),
        ("Schnittstelle zu SAP\nEntwickler bei Muster", &["SAP"]),
        (
            "- Projekte mit Java-Entwicklern umgesetzt\n- Termine abgestimmt",
            &["Java"],
        ),
    ]);
}

#[test]
fn a_replaced_custom_skill_does_not_lift_a_limitation() {
    let basic = "Grundkenntnisse in Korbflechten";
    for (other, open) in [
        ("Seilerei statt Korbflechten unterrichtet", 1),
        ("Zusammenarbeit mit Korbflechten-Dienstleistern", 1),
        ("Korbflechten unterrichtet", 0),
    ] {
        let profile = Profile {
            cv: format!("{basic}\n\n{other}"),
            confirmed: vec!["Korbflechten".into()],
            ..Default::default()
        };
        let entry = Entry {
            letter: "Ich nutze Korbflechten.".into(),
            ..Default::default()
        };
        let found = evidence(&entry, &profile, chrono::Local::now().date_naive());
        let asked: usize = found.statements.iter().map(|s| s.confirmations.len()).sum();
        assert_eq!(asked, open, "{other}");
    }
}

#[test]
fn a_long_line_about_colleagues_is_checked_in_reasonable_time() {
    // The search for "zusammen" once read the rest of the line at each hit.
    let line = "mit SAP-Beratern ".repeat(12_000);
    let start = std::time::Instant::now();
    skill_passages(&line, &[]);
    assert!(start.elapsed().as_secs() < 20, "{:?}", start.elapsed());
    // Cutting the text must respect multi-byte characters.
    for pad in 0..4 {
        let line = format!("{}{}", "x".repeat(pad), "mit SAP-Team ß“🦀ä".repeat(60));
        skill_passages(&line, &[]);
    }
}

#[test]
fn notes_after_recruiting_never_count_the_work_of_a_named_person() {
    none_own(&[
        "Mitarbeiter eingestellt, Steuerbüro Löhne mit DATEV abgerechnet",
        "Mitarbeiter eingestellt, Frau Öztürk Löhne mit DATEV abgerechnet",
        "Bewerber interviewt, Rust nutze ich täglich, so seine Worte",
        "Entwickler gesucht, Rust nutze ich täglich, hieß es",
    ]);
    all_own(&[(
        "Mitarbeiter eingestellt, Löhne mit DATEV abgerechnet",
        &["DATEV"],
    )]);
}
