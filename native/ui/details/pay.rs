//! Independent pay reference. None of these figures is an advertised salary.
use super::*;

// Statistics of the Bundesagentur für Arbeit, Entgeltstatistik 2025, fig. 12.
// Workplace, not residence. 25th percentile, median and 75th percentile in euros.
const DATA: &[(&str, u16, u16, u16)] = &[
    ("Deutschland", 3207, 4217, 5694),
    ("Baden-Württemberg", 3458, 4546, 6177),
    ("Bayern", 3333, 4363, 5996),
    ("Berlin", 3332, 4459, 6146),
    ("Brandenburg", 2841, 3613, 4716),
    ("Bremen", 3315, 4392, 5902),
    ("Hamburg", 3557, 4768, 6633),
    ("Hessen", 3394, 4530, 6303),
    ("Mecklenburg-Vorpommern", 2793, 3497, 4547),
    ("Niedersachsen", 3107, 4029, 5296),
    ("Nordrhein-Westfalen", 3241, 4231, 5630),
    ("Rheinland-Pfalz", 3178, 4124, 5417),
    ("Saarland", 3188, 4149, 5254),
    ("Sachsen", 2830, 3588, 4799),
    ("Sachsen-Anhalt", 2838, 3563, 4592),
    ("Schleswig-Holstein", 3085, 3935, 5107),
    ("Thüringen", 2812, 3508, 4538),
];
const SOURCE: &str = "https://statistik.arbeitsagentur.de/DE/Statischer-Content/Statistiken/Fachstatistiken/Beschaeftigung/Generische-Publikationen/Blickpunkt-Arbeitsmarkt-Analyse-zur-Entgeltstatistik.pdf#page=18";

pub(super) fn region(location: &str) -> Option<usize> {
    let area = geo::german_state(location)?;
    DATA.iter().position(|row| row.0 == area)
}

pub(super) fn comparison(ui: &mut Ui, region: &mut Option<usize>) {
    ui.collapsing(tr!("Salary guide for Germany", "Gehaltsorientierung in Deutschland"), |ui| {
        design::external(ui, tr!("Check salaries in Entgeltatlas", "Gehälter im Entgeltatlas nachschlagen"), SALARIES);
        ui.horizontal_wrapped(|ui| {
            let name = tr!("Work location for comparison", "Arbeitsort für den Vergleich");
            ui.label(name);
            let area = region.map_or(tr!("Select region", "Region auswählen"), |index| DATA[index].0);
            let select = row_combo(ui, "pay-region", area).show_ui(ui, |ui| {
                for (i, row) in DATA.iter().enumerate() {
                    ui.selectable_value(region, Some(i), row.0);
                }
                reveal_focus(ui);
            });
            describe_combo(&select.response, name, area);
        });
        if let Some(i) = *region {
            let (area, lo, median, hi) = DATA[i];
            let euros = |n: u16| salary::thousands(f64::from(n));
            ui.strong(tr_format!("{area} · Median €{} gross per month", "{area} · Median {} € brutto im Monat", euros(median)));
            ui.label(tr_format!("The middle 50% earned between €{} and €{} gross per month.", "Die mittleren 50 % verdienten zwischen {} und {} € brutto im Monat.", euros(lo), euros(hi)));
        }
        design::explanation(ui,tr!("All occupations, core group of full-time employees covered by social insurance on 31 Dec 2025, excluding apprentices. These figures do not indicate pay for this specific job.", "Alle Berufe, sozialversicherungspflichtige Vollzeitbeschäftigte der Kerngruppe am 31.12.2025, ohne Auszubildende. Die Statistik macht keine Aussage zum Gehalt dieser Stelle."));
        design::external(ui, tr!("Federal Employment Agency · Pay statistics 2025, figure 12 (PDF)", "Bundesagentur für Arbeit · Entgeltstatistik 2025, Abbildung 12 (PDF)"), SOURCE);
    });
}

#[test]
fn full_set_of_regional_statistics() {
    let mut regions = BTreeSet::new();
    for &(name, low, median, high) in DATA {
        assert!(regions.insert(name) && low < median && median < high);
    }
    assert_eq!(regions.len(), 17);
    assert_eq!(DATA[0], ("Deutschland", 3207, 4217, 5694));
    assert_eq!(
        DATA[region("50667 Köln").unwrap()],
        ("Nordrhein-Westfalen", 3241, 4231, 5630)
    );
    assert_eq!(region("Wien"), None);
}
