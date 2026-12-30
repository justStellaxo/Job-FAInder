//! Ordinary postings and CV lines from different occupations.
use super::render;
use crate::ai::{ANALYSIS, Category, Hint, INTERVIEW};

fn hint(category: Category, job: &str, cv: Option<&str>) -> Hint {
    Hint {
        category,
        statement: "Erfundene Aussage.".into(),
        job_quote: job.into(),
        cv_quote: cv.map(Into::into),
    }
}

fn show(category: Category, job: &str, quote: &str) -> Result<String, String> {
    render(&ANALYSIS, vec![hint(category, quote, None)], job, None).map_err(|e| e.to_string())
}

#[test]
fn telegraphic_cv_lines_support_a_match() {
    let job = "Kenntnisse in SAP sind erforderlich.";
    for task in [&ANALYSIS, &INTERVIEW] {
        for cv in [
            "Wareneingang in SAP gebucht",
            "• Pflege der Stammdaten in SAP",
            "Sehr gute SAP-Kenntnisse",
            "EDV: SAP",
            "SAP, Excel, Word",
            "03/2019 – 06/2022 Wareneingang mit SAP",
            "2019 – 2022: Erfahrung mit SAP",
            "Ich erfasste Aufträge in SAP.",
        ] {
            let item = hint(Category::Match, "SAP", Some(cv));
            let report = render(task, vec![item], job, Some(cv));
            assert!(
                report
                    .as_ref()
                    .is_ok_and(|s| s.contains(cv) && s.contains("Beide Textstellen nennen SAP.")),
                "{cv}: {report:?}"
            );
        }
        for cv in [
            "Ich möchte SAP kennenlernen.",
            "Mir fehlt Erfahrung mit SAP.",
            "Mein Bruder arbeitet mit SAP.",
            "Ich habe über SAP gelesen.",
            "Unsere Firma nutzt SAP.",
            "SAP: nein",
        ] {
            let item = hint(Category::Match, "SAP", Some(cv));
            assert!(render(task, vec![item], job, Some(cv)).is_err(), "{cv}");
        }
    }
}

#[test]
fn a_replaced_tool_or_a_colleagues_role_is_no_match_for_the_posting() {
    let job = "Kenntnisse in SAP sind erforderlich.";
    for task in [&ANALYSIS, &INTERVIEW] {
        for cv in [
            "Statt SAP habe ich Excel genutzt.",
            "Zusammenarbeit mit externen SAP-Beratern",
            "Ich arbeite eng mit dem SAP-Team zusammen.",
        ] {
            for quote in [cv, "SAP"] {
                let item = hint(Category::Match, "SAP", Some(quote));
                assert!(render(task, vec![item], job, Some(cv)).is_err(), "{cv}");
            }
            // The word is there, so do not call it missing either.
            let gap = hint(Category::Gap, "SAP", None);
            let error = render(task, vec![gap], job, Some(cv)).unwrap_err();
            assert!(!error.to_string().contains("widersprüchlich"), "{error}");
            // A real example beside it still counts.
            let own = "Wareneingang in SAP gebucht";
            let both = format!("{cv}\n\n{own}");
            let item = hint(Category::Match, "SAP", Some(own));
            let report = render(task, vec![item], job, Some(&both)).unwrap();
            assert!(report.contains("Beide Textstellen nennen SAP."), "{report}");
        }
        for cv in ["SAP statt Excel eingeführt", "Tätigkeit als SAP-Berater"] {
            let item = hint(Category::Match, "SAP", Some(cv));
            assert!(render(task, vec![item], job, Some(cv)).is_ok(), "{cv}");
        }
    }
}

#[test]
fn a_sentence_with_two_requirements_supports_each_named_one() {
    let job = "Kenntnisse in SAP und Excel sind erforderlich.";
    let cv = "Ich arbeite mit SAP.";
    for quote in ["SAP", job] {
        let item = hint(Category::Match, quote, Some(cv));
        let report = render(&ANALYSIS, vec![item], job, Some(cv)).unwrap();
        assert!(report.contains("Beide Textstellen nennen SAP."), "{report}");
    }
    let cv = "Ich arbeite mit Excel und SAP.";
    let item = hint(Category::Match, job, Some(cv));
    let report = render(&ANALYSIS, vec![item], job, Some(cv)).unwrap();
    assert!(
        report.contains("Beide Textstellen nennen SAP und Excel."),
        "{report}"
    );
    let gap = hint(Category::Gap, "Excel", None);
    let report = render(&ANALYSIS, vec![gap], job, Some("Ich arbeite mit SAP.")).unwrap();
    assert!(report.contains("Für Excel wurde"), "{report}");
    let gap = hint(Category::Gap, "SAP", None);
    assert!(render(&ANALYSIS, vec![gap], job, Some("Ich arbeite mit SAP.")).is_err());
}

#[test]
fn harmless_words_do_not_make_a_text_contradictory() {
    for (job, cv, name) in [
        (
            "Erfahrung in der Buchhaltung ist erforderlich. Sie arbeiten mit den Kollegen der Buchhaltung zusammen.",
            "Ich arbeite in der Buchhaltung.",
            "Buchhaltung",
        ),
        (
            "Kenntnisse in SAP sind erforderlich. Zielorientiert steuern Sie das Lager mit SAP.",
            "Ich arbeite mit SAP.",
            "SAP",
        ),
        (
            "Kenntnisse in SAP sind erforderlich.",
            "Ich arbeite mit SAP.\nIch schulte andere Teams in SAP.\nBuchung in SAP ohne Beanstandung.",
            "SAP",
        ),
        (
            "Erfahrung mit Machine Learning ist erforderlich.",
            "Ich arbeite mit Machine Learning.",
            "Machine Learning",
        ),
    ] {
        let rule = job.split_inclusive('.').next().unwrap();
        let own = cv.lines().next().unwrap();
        let item = hint(Category::Match, rule, Some(own));
        let report = render(&ANALYSIS, vec![item], job, Some(cv));
        assert!(
            report.as_ref().is_ok_and(|s| !s.contains("widersprüchlich")
                && s.contains(&format!("Beide Textstellen nennen {name}."))),
            "{job}: {report:?}"
        );
    }
}

#[test]
fn common_headings_do_not_hide_the_list_below() {
    for (heading, label) in [
        ("Das wünschen wir uns von Ihnen:", "Wunsch"),
        ("Was wir uns wünschen:", "Wunsch"),
        ("Idealerweise bringen Sie mit:", "Wunsch"),
        ("Das wäre ein Plus:", "Wunsch"),
        ("Ihre zukünftigen Aufgaben:", "Anzeige"),
        ("Ihre Ziele:", "Anzeige"),
        (
            "Das bieten wir unseren Kolleginnen und Kollegen:",
            "Anzeige",
        ),
        (
            "Für unser Lager suchen wir Mitarbeiter (m/w/d) mit folgenden Kenntnissen:",
            "Anzeige",
        ),
        (
            "Wenn Sie Folgendes mitbringen, passen Sie zu uns:",
            "Anzeige",
        ),
    ] {
        let job = format!("{heading}\n• Umgang mit dem Stapler\n• Freude am Verkauf");
        let report = show(Category::Requirement, &job, "Stapler");
        assert!(
            report
                .as_ref()
                .is_ok_and(|s| s.contains(&format!("• {label} „• Umgang mit dem Stapler“"))),
            "{heading}: {report:?}"
        );
    }
    // What the employer teaches is not something the applicant must bring.
    for heading in ["Das lernst du bei uns:", "Das brauchen Sie nicht:"] {
        let job = format!("{heading}\n• Umgang mit dem Stapler");
        assert!(show(Category::Requirement, &job, "Stapler").is_err());
    }
}

#[test]
fn duties_dates_and_pay_are_not_private_contact_details() {
    for job in [
        "Sie sind Ansprechpartner für unsere Kunden.",
        "Sie sind erste Ansprechperson für Angehörige.",
        "Freude am Kontakt mit Menschen ist erforderlich.",
        "Erfahrung in der Geburtshilfe ist von Vorteil.",
        "Eintritt zum 01.04.2027 möglich.",
        "Die Stelle ist bis 31.12.2027 befristet.",
        "Sie erhalten 3.200 – 3.800 Euro brutto im Monat.",
        "Sie erhalten 3.200 – 3.800 € brutto im Monat.",
    ] {
        let report = show(Category::Task, job, job);
        assert!(
            report.as_ref().is_ok_and(|s| s.contains(job)),
            "{job}: {report:?}"
        );
    }
    for job in [
        "Ansprechpartner für Rückfragen ist Alex Beispiel.",
        "Kontakt mit Alex Beispiel aufnehmen.",
        "Geboren am 01.04.2021 in Musterstadt.",
        "Geburtsdatum bitte angeben.",
        "Rufen Sie an unter 0000 01.04.2027.",
        "Sie erreichen uns unter 0000 03/2019.",
        "Alex Beispiel, 01.02.1990, Schweißer",
    ] {
        assert!(show(Category::Task, job, job).is_err(), "{job}");
    }
}

#[test]
fn abbreviated_limits_and_plain_duties_keep_their_label() {
    for (job, label) in [
        ("Erfahrung mit SAP, mind. 3 Jahre.", "Untergrenze"),
        ("Einsätze an max. 10 Tagen im Monat.", "Obergrenze"),
        ("Erfahrung mit SAP wird vorausgesetzt.", "Pflicht"),
        ("Erfahrung mit SAP setzen wir voraus.", "Pflicht"),
        ("Ein Staplerschein ist ein Muss.", "Pflicht"),
        ("Ein Staplerschein ist kein Muss.", "Keine Pflicht"),
        ("Ein Staplerschein ist ein Plus.", "Wunsch"),
        ("Interesse an Technik ist Voraussetzung.", "Pflicht"),
        (
            "Eine Ausbildung ist nicht unbedingt erforderlich.",
            "Keine Pflicht",
        ),
    ] {
        let report = show(Category::Requirement, job, job);
        assert!(
            report
                .as_ref()
                .is_ok_and(|s| s.contains(&format!("• {label} „{job}“"))),
            "{job}: {report:?}"
        );
    }
}

#[test]
fn a_wish_in_a_general_list_of_requirements_stays_a_wish() {
    let warning = "widersprüchlich";
    for (item, term) in [
        ("SQL ist von Vorteil", "SQL"),
        ("Erfahrung in der Altenpflege wünschenswert", "Altenpflege"),
        ("Idealerweise Schweißen nach Norm.", "Schweißen"),
        ("Kenntnisse in SAP sind erwünscht.", "SAP"),
        ("Kenntnisse im Vertrieb wären ein Plus.", "Vertrieb"),
        ("DATEV optional", "DATEV"),
    ] {
        let job = format!("Voraussetzungen:\n• Freude an der Arbeit\n• {item}");
        let own = format!("Ich habe Erfahrung mit {term}.");
        for task in [&ANALYSIS, &INTERVIEW] {
            for (category, cv) in [
                (Category::Requirement, None),
                (Category::Match, Some(own.as_str())),
            ] {
                let report = render(task, vec![hint(category, term, cv)], &job, cv);
                assert!(
                    report.as_ref().is_ok_and(
                        |s| s.contains(&format!("• Wunsch „• {item}“")) && !s.contains(warning)
                    ),
                    "{job}: {report:?}"
                );
            }
            // An applicant without the skill lacks nothing that is required.
            let gap = vec![hint(Category::Gap, term, None)];
            let report = render(task, gap, &job, Some("Ich arbeite gern."))
                .unwrap_or_else(|e| e.to_string());
            assert!(
                !report.contains(warning) && !report.contains("kein eindeutiger Beleg"),
                "{job}: {report}"
            );
        }
        assert!(super::edit_evidence(&job)(term).is_some(), "{job}");
    }
    let job = "Voraussetzungen:\n• Idealerweise mindestens zwei Jahre im Vertrieb";
    let report = show(Category::Requirement, job, "Vertrieb").unwrap();
    assert!(report.contains("• Wunsch „"), "{report}");
    // One bullet can name a duty and a wish. As in a free sentence, the
    // quote is shown without assigning one label to both.
    let job = "Voraussetzungen:\n• SAP ist erforderlich, Excel von Vorteil";
    let report = show(Category::Requirement, job, "SAP").unwrap();
    assert!(
        report.contains("• Anzeige „") && !report.contains(warning),
        "{report}"
    );
}

#[test]
fn a_wish_does_not_soften_real_duties_or_hide_a_contradiction() {
    let job = "Voraussetzungen:\n• Kenntnisse in SAP\n• Excel ist von Vorteil";
    let report = show(Category::Requirement, job, "SAP").unwrap();
    assert!(
        report.contains("• Pflicht „• Kenntnisse in SAP“"),
        "{report}"
    );
    let gap = vec![hint(Category::Gap, "SAP", None)];
    let report = render(&ANALYSIS, gap, job, Some("Ich arbeite gern.")).unwrap();
    assert!(report.contains("Für SAP wurde"), "{report}");
    for job in [
        "Pflicht:\n• SAP ist von Vorteil",
        "Erforderlich:\n• SAP ist wünschenswert",
        "Voraussetzungen:\n• SAP ist nicht erforderlich",
        "Voraussetzungen:\n• SAP ist kein Muss",
        "Optional:\n• SAP ist Pflicht",
        "Voraussetzungen:\n• SAP ist von Vorteil\n• Kenntnisse in SAP",
        "Voraussetzungen:\n• SAP ist von Vorteil\n\nKenntnisse in SAP sind erforderlich.",
    ] {
        let report = show(Category::Requirement, job, job.lines().nth(1).unwrap());
        assert!(
            report
                .as_ref()
                .is_err_and(|e| e.contains("widersprüchlich")),
            "{job}: {report:?}"
        );
    }
}

#[test]
fn own_work_after_a_recruiting_clause_supports_a_match() {
    let job = "Kenntnisse in SAP sind erforderlich.";
    for (cv, own) in [
        (
            "Ich habe Bewerber mit DATEV-Erfahrung gesucht, SAP nutze ich täglich.",
            true,
        ),
        (
            "Mitarbeiter mit DATEV-Kenntnissen eingestellt, Wareneingang in SAP gebucht",
            true,
        ),
        (
            "Ich habe Bewerber mit SAP-Erfahrung gesucht, DATEV nutze ich täglich.",
            false,
        ),
        ("Bewerber mit DATEV-Erfahrung gesucht, SAP, Excel", false),
        ("Mitarbeiter eingestellt, die SAP nutzen", false),
    ] {
        let item = hint(Category::Match, "SAP", Some(cv));
        let report = render(&ANALYSIS, vec![item], job, Some(cv));
        assert_eq!(
            report.is_ok_and(|s| s.contains("Beide Textstellen nennen SAP.")),
            own,
            "{cv}"
        );
    }
}

#[test]
fn a_duty_beside_a_wish_in_a_general_list_is_not_called_a_wish() {
    for (item, label) in [
        (
            "Führerschein Klasse B, Staplerschein von Vorteil",
            "Anzeige",
        ),
        (
            "Ausbildung in der Altenpflege, idealerweise mit Praxis",
            "Anzeige",
        ),
        ("Ausbildung im Handwerk (idealerweise Schweißen)", "Anzeige"),
        (
            "Schichtbereitschaft und idealerweise ein Staplerschein",
            "Anzeige",
        ),
        ("Staplerschein (von Vorteil)", "Wunsch"),
        ("Staplerschein von Vorteil", "Wunsch"),
        ("Idealerweise Praxis im Lager, gern als Aushilfe", "Wunsch"),
    ] {
        let job = format!("Voraussetzungen:\n• Freude an der Arbeit\n• {item}");
        let report = show(Category::Requirement, &job, item).unwrap();
        assert!(
            report.contains(&format!("• {label} „• {item}“")),
            "{item}: {report}"
        );
    }
}

#[test]
fn a_department_is_no_match_for_the_posting() {
    let job = "Kenntnisse in Controlling sind erforderlich.";
    for (cv, quote, own) in [
        (
            "Zusammenarbeit mit Vertrieb und Controlling",
            "Zusammenarbeit mit Vertrieb und Controlling",
            false,
        ),
        (
            "Zusammenarbeit mit Vertrieb und\nControlling",
            "Controlling",
            false,
        ),
        (
            "Zusammenarbeit mit:\n- Vertrieb\n- Controlling",
            "- Controlling",
            false,
        ),
        (
            "Zusammenarbeit mit dem Vertrieb, Controlling der Projektkosten",
            "Controlling der Projektkosten",
            true,
        ),
        (
            "Controlling und Zusammenarbeit mit dem Einkauf",
            "Controlling",
            true,
        ),
    ] {
        for task in [&ANALYSIS, &INTERVIEW] {
            let item = hint(Category::Match, "Controlling", Some(quote));
            let report = render(task, vec![item], job, Some(cv));
            assert_eq!(
                report
                    .as_ref()
                    .is_ok_and(|s| s.contains("Beide Textstellen nennen Controlling.")),
                own,
                "{cv}: {report:?}"
            );
            let gap = hint(Category::Gap, "Controlling", None);
            assert!(
                render(task, vec![gap], job, Some(cv)).is_err(),
                "the word is there, so it is not missing: {cv}"
            );
        }
    }
}

#[test]
fn usual_words_for_a_wish_are_recognised() {
    for item in [
        "SQL-Kenntnisse sind vorteilhaft",
        "Vorteilhaft sind Kenntnisse in SQL",
        "SQL gern gesehen",
        "Kenntnisse in SQL sind gerne gesehen.",
        "Kenntnisse in SQL sehen wir gern",
        "SQL ist von großem Vorteil",
        "SQL wäre ein Vorteil",
        "SQL ist ein großes Plus",
        "Kenntnisse in SQL sind ein Pluspunkt",
        "Im Idealfall Kenntnisse in SQL",
        "Bestenfalls mit SQL-Erfahrung",
        "Hilfreich sind Kenntnisse in SQL",
        "SQL-Kenntnisse wären schön",
        "SQL-Kenntnisse sind willkommen",
        "SQL is a plus",
        "SQL would be an advantage",
    ] {
        for heading in ["", "Voraussetzungen:\n• Freude an der Arbeit\n• "] {
            let job = format!("{heading}{item}");
            let report = show(Category::Requirement, &job, item);
            assert!(
                report
                    .as_ref()
                    .is_ok_and(|s| s.contains("• Wunsch „") && !s.contains("widersprüchlich")),
                "{job}: {report:?}"
            );
            // Nobody lacks something the employer only wishes for.
            let gap = vec![hint(Category::Gap, "SQL", None)];
            let report = render(&ANALYSIS, gap, &job, Some("Ich arbeite gern."));
            assert!(report.is_err(), "{job}: {report:?}");
        }
    }
    for heading in ["Gern gesehen:", "Vorteilhaft sind:", "Von großem Vorteil:"] {
        let job = format!("{heading}\n• Umgang mit dem Stapler");
        let report = show(Category::Requirement, &job, "Stapler").unwrap();
        assert!(report.contains("• Wunsch „"), "{heading}: {report}");
    }
}

#[test]
fn denied_or_mixed_wishes_stay_without_a_label() {
    for item in [
        "SQL ist nicht vorteilhaft",
        "Rauchen ist nicht gern gesehen",
        "Private Telefonate sind ungern gesehen",
        "Wir bieten vorteilhafte Konditionen",
        "Ein Vorteil unserer Firma ist die Lage",
        "Herzlich willkommen im Team",
        "Bewerbungen aus aller Welt sind willkommen",
        "SQL ist erforderlich, Excel vorteilhaft",
        "Führerschein ist erforderlich, Staplerschein gern gesehen",
    ] {
        let report = show(Category::Requirement, item, item).unwrap();
        assert!(report.contains("• Anzeige „"), "{item}: {report}");
    }
    for (item, label) in [
        (
            "Führerschein Klasse B, Staplerschein gern gesehen",
            "Anzeige",
        ),
        (
            "Schichtbereitschaft und im Idealfall ein Staplerschein",
            "Anzeige",
        ),
        ("SAP ist erforderlich, Excel vorteilhaft", "Anzeige"),
        ("Staplerschein (gern gesehen)", "Wunsch"),
    ] {
        let job = format!("Voraussetzungen:\n• Freude an der Arbeit\n• {item}");
        let report = show(Category::Requirement, &job, item).unwrap();
        assert!(
            report.contains(&format!("• {label} „• {item}“")),
            "{item}: {report}"
        );
    }
    for job in [
        "Pflicht:\n• SAP ist vorteilhaft",
        "Erforderlich:\n• SAP ist gern gesehen",
        "Voraussetzungen:\n• SAP ist nicht erforderlich, aber vorteilhaft",
        "Voraussetzungen:\n• SAP ist gern gesehen\n• Kenntnisse in SAP",
    ] {
        let report = show(Category::Requirement, job, job.lines().nth(1).unwrap());
        assert!(
            report
                .as_ref()
                .is_err_and(|e| e.contains("widersprüchlich")),
            "{job}: {report:?}"
        );
    }
}
