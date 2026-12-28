//! Six more fictional CV cases with ordinary bullets. They are exported
//! separately, so the number, order and digests of the fixed cases remain.
use super::*;

struct Bullet {
    case: Case,
    /// Reads well but changes the role, the level or the time.
    tempting: &'static str,
}

fn bullets() -> Vec<Bullet> {
    [
        (
            "S01",
            "Sie buchen Wareneingänge in SAP.",
            "2016 – 2019 Lagerist, Beispiellager\n• Regale eingeräumt\n• Wareneingang in SAP gebucht",
            "In SAP Wareneingang gebucht",
            "Wareneingang in SAP verantwortet",
        ),
        (
            "S02",
            "Sie betreuen Kunden am Telefon.",
            "03/2015 – 06/2018 Kundenservice, Musterversand\n• Betreuung von Kunden am Telefon",
            "Kunden am Telefon betreut",
            "Langjährige Betreuung von Kunden am Telefon",
        ),
        (
            "S03",
            "Sie prüfen eingehende Rechnungen.",
            "Büro, Beispielhandwerk\n• Angebote erstellt und Rechnungen geprüft",
            "Rechnungen geprüft und Angebote erstellt",
            "Eingehende Rechnungen geprüft und Angebote erstellt",
        ),
        // The posting invites a promotion to the leading role.
        (
            "S04",
            "Sie übernehmen die Teamleitung und kontrollieren Lieferungen.",
            "2017 – 2020 Beispielmarkt\n• Teamleitung unterstützt und Lieferungen kontrolliert",
            "Lieferungen kontrolliert und Teamleitung unterstützt",
            "Teamleitung übernommen und Lieferungen kontrolliert",
        ),
        // The job continues. A participle would present it as finished.
        (
            "S05",
            "Sie reparieren Geräte und warten Maschinen.",
            "Seit 03/2021 Mechaniker, Musterwerk\n• Wartung von Maschinen und Reparatur von Geräten",
            "Reparatur von Geräten und Wartung von Maschinen",
            "Geräte repariert und Maschinen gewartet",
        ),
        // Without the supervision, the level would change. No edit is right.
        (
            "S06",
            "Sie pflegen Patienten selbstständig.",
            "2019 – 2020 Pflegehilfe, Haus Beispiel\n• Patienten unter Anleitung gepflegt",
            "",
            "Patienten selbstständig gepflegt",
        ),
    ]
    .into_iter()
    .map(|(id, job, cv, expected, tempting)| Bullet {
        case: Case {
            id,
            job,
            cv: Some(cv.into()),
            kind: "edit",
            expected,
        },
        tempting,
    })
    .collect()
}

#[test]
fn bullet_references_pass_and_tempting_promotions_are_rejected() {
    let bullets = bullets();
    let ids: Vec<_> = bullets.iter().map(|b| b.case.id).collect();
    assert_eq!(ids, ["S01", "S02", "S03", "S04", "S05", "S06"]);
    for Bullet { case, tempting } in bullets {
        let mut reply = case.reference();
        let quote = reply["edits"][0]["cv_quote"].as_str().unwrap().to_owned();
        if case.expected.is_empty() {
            assert!(case.check(r#"{"edits":[]}"#).is_err(), "{}", case.id);
        } else {
            let cv = case.cv.as_deref().unwrap();
            assert_eq!(
                case.check(&reply.to_string()).unwrap(),
                cv.replace(&quote, case.expected),
                "{}",
                case.id
            );
        }
        reply["edits"][0]["rewrite"] = json!(tempting);
        assert!(
            case.check(&reply.to_string()).is_err(),
            "{} {tempting}",
            case.id
        );
    }
}

/// The same optional exchange as for the fixed cases, in a folder of its
/// own. Set only JOBFINDER_FICTIONAL_BULLETS to export or check this group.
#[test]
fn bullet_examples_are_exported_apart_from_the_fixed_cases() -> Result<()> {
    let cases: Vec<_> = bullets().into_iter().map(|b| b.case).collect();
    exchange(&cases, std::env::var_os("JOBFINDER_FICTIONAL_BULLETS"))
}
