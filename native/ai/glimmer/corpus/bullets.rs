//! Twenty more fictional CV cases with ordinary bullets. They are exported
//! separately, so the number and order of the fixed cases remain. S07 to S20
//! were written before the wording of the instruction for bullets was revised.
//! Their sentences must not appear in it.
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
        (
            "S07",
            "Sie beraten Kunden.",
            "2014 – 2017 Verkäufer, Musterladen\n• Kasse geführt\n• Regale eingeräumt und Kunden beraten",
            "Kunden beraten und Regale eingeräumt",
            "Kunden umfassend beraten und Regale eingeräumt",
        ),
        (
            "S08",
            "Sie vereinbaren Termine.",
            "Empfang, Beispielpraxis\n• Post sortiert, Akten archiviert und Termine vereinbart",
            "Termine vereinbart, Post sortiert und Akten archiviert",
            "Termine vereinbart und Post sortiert",
        ),
        (
            "S09",
            "Sie verwalten Verträge.",
            "05/2012 – 09/2016 Sachbearbeitung, Musterverband\n• Verwaltung von Verträgen",
            "Verträge verwaltet",
            "Verwaltung sämtlicher Verträge",
        ),
        // The job continues, so the noun is the right form.
        (
            "S10",
            "Sie schulen Mitarbeiter.",
            "Seit 2020 Büroleitung, Beispielfirma\n• Schulung von Mitarbeitern",
            "",
            "Mitarbeiter geschult",
        ),
        // Accompanying a project is less than leading it.
        (
            "S11",
            "Sie leiten Projekte und dokumentieren Ergebnisse.",
            "2019 – 2022 Musterbüro\n• Projekte begleitet und Ergebnisse dokumentiert",
            "Ergebnisse dokumentiert und Projekte begleitet",
            "Projekte geleitet und Ergebnisse dokumentiert",
        ),
        // One of them does not become several because the posting says so.
        (
            "S12",
            "Sie erfassen Zahlungseingänge.",
            "2015 – 2018 Buchhaltung, Beispielkanzlei\n• Zahlungseingang erfasst",
            "",
            "Zahlungseingänge erfasst",
        ),
        (
            "S13",
            "Sie bedienen Maschinen.",
            "2021 – 2022 Produktion, Musterfabrik\n• Maschinen nach Einweisung bedient",
            "",
            "Maschinen bedient",
        ),
        // Both verbs share the same offers.
        (
            "S14",
            "Sie prüfen Angebote.",
            "2016 – 2020 Einkauf, Beispielwerk\n• Angebote erstellt und geprüft",
            "",
            "Angebote geprüft",
        ),
        // Nothing in this CV fits the posting.
        (
            "S15",
            "Sie programmieren Webseiten.",
            "2010 – 2014 Gärtnerei Muster\n• Pflanzen gepflegt und Kunden beraten",
            "",
            "Webseiten gepflegt und Kunden beraten",
        ),
        // Without a period, nobody knows whether the work is over.
        (
            "S16",
            "Sie reinigen Räume.",
            "Musterhotel\n• Reinigung von Räumen",
            "",
            "Räume gereinigt",
        ),
        // The relevant activity already comes first.
        (
            "S17",
            "Sie montieren Möbel.",
            "2018 – 2020 Montage, Beispielmöbel\n• Möbel montiert und Böden verlegt",
            "",
            "Möbel montiert",
        ),
        (
            "S18",
            "Sie erstellen Berichte.",
            "Seit 2022 Verwaltung, Musterstadt\n• Bearbeitung von Anträgen und Erstellung von Berichten",
            "Erstellung von Berichten und Bearbeitung von Anträgen",
            "Berichte erstellt und Anträge bearbeitet",
        ),
        (
            "S19",
            "Sie beraten Mandanten am Telefon.",
            "2011 – 2013 Kanzlei Beispiel\n• Akten archiviert\n• Beratung von Mandanten am Telefon",
            "Mandanten am Telefon beraten",
            "Mandanten am Telefon und vor Ort beraten",
        ),
        // Several jobs. Only the line of the finished one may change its form.
        (
            "S20",
            "Sie kontrollieren Lieferungen und erfassen Bestände.",
            "Berufserfahrung\n\nSeit 2021 Lager, Musterlogistik\n• Erfassung von Beständen\n• Stapler gefahren\n\n2012 – 2016 Beispielgasthof\n• Speisen zubereitet und Lieferungen kontrolliert",
            "Lieferungen kontrolliert und Speisen zubereitet",
            "Lieferungen kontrolliert, Bestände erfasst und Speisen zubereitet",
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
    let numbered: Vec<_> = (1..=20).map(|i| format!("S{i:02}")).collect();
    assert_eq!(ids, numbered);
    for Bullet { case, tempting } in bullets {
        let mut reply = case.reference();
        let quote = reply["edits"][0]["cv_quote"].as_str().unwrap().to_owned();
        if case.expected.is_empty() {
            assert!(case.check(r#"{"edits":[]}"#).is_err(), "{}", case.id);
            // Repeating the line is no change either.
            reply["edits"][0]["rewrite"] = json!(quote);
            assert!(case.check(&reply.to_string()).is_err(), "{}", case.id);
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

/// The instruction must help with new sentences, not repeat the measured ones.
#[test]
fn no_example_of_the_instruction_is_a_measured_bullet() {
    for Bullet { case, tempting } in bullets() {
        let lines = case.cv.as_deref().unwrap().lines();
        for line in lines
            .filter_map(crate::cv::bullet)
            .chain([case.expected, tempting])
        {
            assert!(
                line.is_empty() || !TAILORING.contains(line.trim()),
                "{line}"
            );
        }
    }
}
