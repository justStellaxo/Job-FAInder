# Einzelprüfung von JobFINDER

Grundlage sind die [schriftlichen Anforderungen](anforderungsabgleich.md).
Die Kürzel nach der Nummer trennen die einzelnen Prüfpunkte in ihrer
Reihenfolge. Die Testnamen lassen sich über die Suche im Quelltext und
mit `cargo test --locked TESTNAME` finden. Besondere Prüfungen nennen
zusätzlich den jeweiligen Bericht.

## B-08 · Monatlicher Nachweis

| Kennung | Prüfkriterium | Stand | Beleg |
| --- | --- | --- | --- |
| B-08a | Monat, Datum, Arbeitgeber, Stelle, Weg, Fundort und Ergebnis stimmen auch nach einer Korrektur. | Erfüllt | `a_month_lists_applications_and_missing_details`, `sent_application_is_never_undone_by_accident` |
| B-08b | Nur versandte Bewerbungen zählen. Ungeklärte sind kenntlich. | Erfüllt | `printable_document_is_readable_and_page_draws`, [neun Exporte vom 27.12.2026](dokumentenpruefung.md#monatsnachweis-und-kalender) |
| B-08c | Die Vorschau nennt fehlende Pflichtangaben. Initiativbewerbungen brauchen keinen Stellentitel. | Erfüllt | `proof_flags_a_missing_title_except_for_an_initiative`, `a_month_lists_applications_and_missing_details` |
| B-08d | Lokale Übersicht ohne Behördenversand oder Zusage einer Anerkennung. | Erfüllt | `printable_document_is_readable_and_page_draws`, [Offline-Export vom 27.12.2026](dokumentenpruefung.md#monatsnachweis-und-kalender) |

## C-04 · Zahlen zu Bewerbungen

| Kennung | Prüfkriterium | Stand | Beleg |
| --- | --- | --- | --- |
| C-04a | Bewerbungen, Antworten und Gespräche je Monat und Fundort berücksichtigen Korrekturen. | Erfüllt | `corrected_interviews_and_answers_do_not_survive_in_figures`, `figures_use_the_history_without_undone_steps` |
| C-04b | Bei kleinen Zahlen erscheinen absolute Werte. | Erfüllt | `printable_document_is_readable_and_page_draws` |
