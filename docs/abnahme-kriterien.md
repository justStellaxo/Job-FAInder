# Einzelprüfung von JobFINDER

Grundlage sind die [schriftlichen Anforderungen](anforderungsabgleich.md).
Die Kürzel nach der Nummer trennen die einzelnen Prüfpunkte in ihrer
Reihenfolge. Die Testnamen lassen sich über die Suche im Quelltext und
mit `cargo test --locked TESTNAME` finden. Besondere Prüfungen nennen
zusätzlich den jeweiligen Bericht.

## A-08 · Jede Bewerbung einzeln prüfen

| Kennung | Prüfkriterium | Stand | Beleg |
| --- | --- | --- | --- |
| A-08.1 | Die Freigabe zeigt Firma, Stelle, Zieladresse, Dokument und Kontaktdaten. | Erfüllt | `one_form_shows_the_target_file_and_contact_before_consent` |
| A-08.2 | Eine Änderung an Profil, Anzeige, Ziel, Kontaktdaten oder Lebenslauf hebt die Freigabe auf. | Erfüllt | `consent_expires_after_contact_cv_posting_and_profile_changes`, `form_must_match_the_board_and_its_posting` |
| A-08.3 | Wischen merkt eine Stelle vor oder verwirft sie. | Erfüllt | `click_through_offline_workflow` |
| A-08.5 | Ungewisser Versand bleibt gesperrt, auch nach einem Neustart. | Erfüllt | `lock_and_status_follow_the_result`, `workflow_survives_restart_and_isolates_profiles` |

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
