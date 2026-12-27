# Einzelprüfung von JobFINDER

Grundlage sind die [schriftlichen Anforderungen](anforderungsabgleich.md).
Die Kürzel nach der Nummer trennen die einzelnen Prüfpunkte in ihrer
Reihenfolge. Die Testnamen lassen sich über die Suche im Quelltext und
mit `cargo test --locked TESTNAME` finden. Besondere Prüfungen nennen
zusätzlich den jeweiligen Bericht.

## A-06 · Eigene Angaben bestätigen

| Kennung | Prüfkriterium | Stand | Beleg |
| --- | --- | --- | --- |
| A-06.1 | Erkannte Kenntnisse werden mit Fundstelle einzeln oder gesammelt bestätigt. | Erfüllt | `skills_name_their_source`, `resume_to_reviewed_draft_and_delete`, `replacing_the_cv_keeps_everything_else` |
| A-06.2 | Nur bestätigte Vorschläge. Der eigene Lebenslauf bleibt als persönliche Aussage bearbeitbar. Offene Kenntnisse im Original erfordern Einzelbestätigung. | Nutzerentscheidung offen | `unconfirmed_skills_are_excluded_from_suggestions_and_checked_in_copies`, `original_bundle_requires_each_open_skill_and_rechecks_after_replacement`, `the_browser_requires_each_unconfirmed_skill_in_the_original`. [Frage zur Abnahme](aufgaben.md#entscheidung-zu-persönlichen-angaben) |
| A-06.3 | Offene Aussagen sperren die Freigabe. Die Anzeige belegt keine persönlichen Fähigkeiten. | Erfüllt | `posting_and_unconfirmed_cv_mentions_need_separate_checks`, `unsupported_claims_are_listed_once` |
| A-06.4 | Erfundene Zahl und erfundener Abschluss werden abgewiesen. | Erfüllt | `new_figure_and_degree_are_blocked_even_if_the_general_box_was_checked` |
| A-06.5 | Vor dem KI-Aufruf sind Empfänger und Umfang sichtbar. Der lokale Weg bleibt möglich. | Erfüllt | `ai_consent_is_optional_and_interview_uses_live_local_sources`, `analysis_without_cv_sends_only_job`, `endpoint_is_fixed` |

## A-08 · Jede Bewerbung einzeln prüfen

| Kennung | Prüfkriterium | Stand | Beleg |
| --- | --- | --- | --- |
| A-08.1 | Die Freigabe zeigt Firma, Stelle, Zieladresse, Dokument und Kontaktdaten. | Erfüllt | `one_form_shows_the_target_file_and_contact_before_consent` |
| A-08.2 | Eine Änderung an Profil, Anzeige, Ziel, Kontaktdaten oder Lebenslauf hebt die Freigabe auf. | Erfüllt | `consent_expires_after_contact_cv_posting_and_profile_changes`, `form_must_match_the_board_and_its_posting` |
| A-08.3 | Wischen merkt eine Stelle vor oder verwirft sie. | Erfüllt | `click_through_offline_workflow` |
| A-08.5 | Ungewisser Versand bleibt gesperrt, auch nach einem Neustart. | Erfüllt | `lock_and_status_follow_the_result`, `workflow_survives_restart_and_isolates_profiles` |

## B-05 · Bewerbungen nachverfolgen

| Kennung | Prüfkriterium | Stand | Beleg |
| --- | --- | --- | --- |
| B-05.2 | Jede neue Ausgabe bleibt als unveränderte Datei abrufbar. Die Browserassistenz hält ihre eigenen bestätigten Feldwerte fest. | Erfüllt | `bundle_survives_replacement_deletion_and_restore_byte_for_byte`, `browser_archive_keeps_the_file_and_only_the_answers_actually_filled`, `letter_bundle_and_mail_draft` |

## B-08 · Monatlicher Nachweis

| Kennung | Prüfkriterium | Stand | Beleg |
| --- | --- | --- | --- |
| B-08a | Monat, Datum, Arbeitgeber, Stelle, Weg, Fundort und Ergebnis stimmen auch nach einer Korrektur. | Erfüllt | `a_month_lists_applications_and_missing_details`, `sent_application_is_never_undone_by_accident` |
| B-08b | Nur versandte Bewerbungen zählen. Ungeklärte sind kenntlich. | Erfüllt | `printable_document_is_readable_and_page_draws`, [neun Exporte vom 27.12.2026](dokumentenpruefung.md#monatsnachweis-und-kalender) |
| B-08c | Die Vorschau nennt fehlende Pflichtangaben. Initiativbewerbungen brauchen keinen Stellentitel. | Erfüllt | `proof_flags_a_missing_title_except_for_an_initiative`, `a_month_lists_applications_and_missing_details` |
| B-08d | Lokale Übersicht ohne Behördenversand oder Zusage einer Anerkennung. | Erfüllt | `printable_document_is_readable_and_page_draws`, [Offline-Export vom 27.12.2026](dokumentenpruefung.md#monatsnachweis-und-kalender) |

## B-09 · Passung zum Profil

| Kennung | Prüfkriterium | Stand | Beleg |
| --- | --- | --- | --- |
| B-09a | Profilangaben wirken in Bewertung oder Filtern. | Erfüllt | `a_changed_profile_rates_again_without_losing_jobs`, `scores_follow_the_profile`, `text_level_and_radius_fill_what_the_source_leaves_out` |
| B-09b | Pflichtangaben, Wünsche und Ausschlussgründe sind unterscheidbar. | Erfüllt | `exclusions_name_their_reason` |
| B-09c | Teilwerte, fehlende Angaben und Unsicherheiten bleiben erkennbar. | Erfüllt | `skills_count_only_when_the_posting_asks_for_them`, `lookalikes_are_reported_as_not_found_in_the_posting`, `remote_filter_keeps_unclear_jobs_marked` |
| B-09d | Die KI-Antwort steht getrennt neben der unveränderten Bewertung. | Erfüllt | `ai_assessment_and_rule_based_score_remain_separate` |
| B-09e | Anzeige und Export heißen „Passung zum Profil“. | Erfüllt | `csv_is_safe_for_spreadsheets`, `ai_assessment_and_rule_based_score_remain_separate` |

## C-01 · Anschreiben

| Kennung | Prüfkriterium | Stand | Beleg |
| --- | --- | --- | --- |
| C-01a | Der Briefrahmen enthält nur bekannte Angaben. Neue Aussagen sind einzeln zu bestätigen. | Erfüllt | `frame_uses_only_known_facts`, `posting_and_unconfirmed_cv_mentions_need_separate_checks` |
| C-01b | Jede neue Aussage zeigt ihre Fundstelle oder weist auf fehlenden Nachweis hin. | Erfüllt | `posting_and_unconfirmed_cv_mentions_need_separate_checks`, `new_figure_and_degree_are_blocked_even_if_the_general_box_was_checked` |
| C-01c | Ein bestätigtes Anschreiben lässt sich als Word-Datei ausgeben. | Erfüllt | `answers_and_exports_stay_with_their_job` |
| C-01d | Ohne Freigabe kein Export, auch beim direkten Aufruf. | Erfüllt | `exports_require_finished_documents_and_explicit_approval` |

## C-04 · Zahlen zu Bewerbungen

| Kennung | Prüfkriterium | Stand | Beleg |
| --- | --- | --- | --- |
| C-04a | Bewerbungen, Antworten und Gespräche je Monat und Fundort berücksichtigen Korrekturen. | Erfüllt | `corrected_interviews_and_answers_do_not_survive_in_figures`, `figures_use_the_history_without_undone_steps` |
| C-04b | Bei kleinen Zahlen erscheinen absolute Werte. | Erfüllt | `printable_document_is_readable_and_page_draws` |

## C-06 · Vorbereitung auf das Gespräch

| Kennung | Prüfkriterium | Stand | Beleg |
| --- | --- | --- | --- |
| C-06a | Fragen stammen aus Anforderungen der Anzeige. | Erfüllt | `questions_come_from_gaps_and_requirements` |
| C-06b | Bestätigte Kenntnisse fließen ein. | Erfüllt | `interview_never_assumes_unconfirmed_experience`, `ai_consent_is_optional_and_interview_uses_live_local_sources` |
| C-06c | Firmensuche erscheint mit Quellen neben der Vorbereitung. | Erfüllt | `ai_consent_is_optional_and_interview_uses_live_local_sources` |
| C-06d | Vermutungen und ungeprüfte Angaben sind gekennzeichnet. | Erfüllt | `interview_never_assumes_unconfirmed_experience`, `ai_assessment_and_rule_based_score_remain_separate` |

## S · Datenhaltung und Abfragen

| Kennung | Prüfkriterium | Stand | Beleg |
| --- | --- | --- | --- |
| S-01 | Das Entfernen einer Kopie lässt andere Dokumente unberührt. | Erfüllt | `files_are_deleted_with_the_cv_and_lost_ones_are_tolerated`, `bundle_survives_replacement_deletion_and_restore_byte_for_byte` |
| S-02 | Lebenslauf, Entwürfe und abgeleitete Angaben werden gemeinsam gelöscht. Eine laufende Suche hält die Löschung zurück. | Erfüllt | `cv_deletion_waits_for_a_search_still_using_its_skills`, `mail_edits_stay_with_their_job_across_restart_and_cv_erasure`, `workflow_survives_restart_and_isolates_profiles` |
| S-03 | KI-Text wird getrennt angezeigt. Unbelegte Aussagen brauchen Einzelbestätigungen. | Erfüllt | `analysis_with_cv_keeps_only_verified_quotes`, `new_figure_and_degree_are_blocked_even_if_the_general_box_was_checked`, `ai_assessment_and_rule_based_score_remain_separate` |

## U · Bedienung und Schutz vor Datenverlust

| Kennung | Prüfkriterium | Stand | Beleg |
| --- | --- | --- | --- |
| U-05 | Profil, Notiz und Mailentwurf bleiben erhalten. Vor dem Verwerfen einer angefangenen Stelle und offener Jobalarm-Links fragt die App nach. | Erfüllt | `an_unsaved_profile_survives_close_switch_and_retry`, `due_jobs_at_start_and_typed_text_survives`, `mail_edits_stay_with_their_job_across_restart_and_cv_erasure`, `closing_with_a_half_entered_job_requires_an_explicit_choice`, `uncommitted_mail_links_also_need_a_close_decision` |
| U-24 | Späte Ergebnisse bleiben bei der richtigen Bewerbung. | Erfüllt | `the_app_stays_usable_during_a_search`, `tasks_run_one_at_a_time_and_answer_the_right_job`, `a_completed_mail_export_never_opens_for_another_job` |
