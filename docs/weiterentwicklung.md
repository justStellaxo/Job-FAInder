# Bedienung und Prüfungen für JobFINDER 0.2.0

Stand 27.12.2026. Dieser Plan beschreibt die Änderungen der
[öffentlichen Vorabversion 0.2.0](https://github.com/justStellaxo/Job-FAInder/releases/tag/v0.2.0). Die
[172 Abnahmekriterien](abnahme-kriterien.md) und die
[ausstehenden Prüfungen mit externen Mitteln](aufgaben.md) bleiben separat
nachvollziehbar.

## Weg durch die App

Getrennte Durchgänge haben die Suche, die Bearbeitung einer Bewerbung
und die Gestaltung der gesamten App untersucht. Grundlage waren die Abläufe
im Programm, Tests und die Bildschirmbilder beider Versionen. Das ist eine
technische Prüfung. Eine Beobachtung mit Testpersonen steht aus.

1. **Einsteigen.** Ein Profil anlegen oder vorhandene Daten übernehmen. Die
   App erklärt kurz, was sie auf diesem Rechner speichert. Das Ausprobieren
   funktioniert auch ohne Netzwerk.
2. **Suchen.** Rolle und Ort eingeben, Quellen prüfen und die Suche starten.
   Eine gespeicherte Suche lässt sich wiederverwenden. Vor dem Start ist
   erkennbar, welche Dienste Suchbegriffe erhalten. Eigene Anzeigen und
   Mailhinweise lassen sich nur im ursprünglichen Profil übernehmen.
3. **Auswählen.** Über Titel, Arbeitgeber, Arbeitsort und Frist entscheiden.
   Die Trefferliste zeigt die aktiven Filter und erklärt eine leere Auswahl.
   Die Anzeige kommt vor den Verwaltungsfeldern. Durchblättern ändert
   keinen Status. Zurück führt zur ausgewählten Stelle.
4. **Vorbereiten.** In der Bewerbung stehen die ausgewählte Stelle, der
   tatsächliche Stand der Unterlagen und die nächste Aktion zusammen.
   Wer einen Lebenslauf ergänzt, findet danach zurück. Neue Angaben werden
   einzeln geprüft. Die Person sieht vor der Ausgabe, welche Dateien und
   welche Adresse sie gewählt hat.
5. **Nachfassen.** Entwürfe, ungeklärte Übergaben, ausstehende Antworten,
   Fristen und Gespräche müssen direkt auffindbar sein. Ein geöffneter
   Mailentwurf ist kein Versandnachweis. In der Monatsübersicht lassen sich
   Lücken auffinden und schließen, die damalige Anzeige bleibt erhalten.
6. **Fortsetzen.** Ein Profilwechsel trennt die Arbeitsstände. Sicherung,
   Wiederherstellung und Löschung nennen ihren Umfang und erklären, welche
   Eingaben verloren gehen können.

## Ergebnisse nach Dringlichkeit

Die Tabelle zeigt, welche Probleme zuerst behoben wurden. Jeder Testname
führt zur konkreten Prüfung im Quellcode. Die [Einzelprüfung](abnahme-kriterien.md)
enthält den vollständigen Abgleich mit den ursprünglichen Anforderungen.

| Vorrang | Geprüfter Ablauf | Belege |
| --- | --- | --- |
| 1 | Ein Doppelklick beim Anlegen einer E-Mail gibt keine Unterlagen frei. Der Klick auf eine überholte Aussage kann die neue Aussage nicht bestätigen. | `a_fast_second_click_on_prepare_email_does_not_approve_the_application`, `after_editing_mail_a_click_on_the_previous_claim_can_never_confirm_the_replacement` |
| 1 | Die Übernahme der Startquellen startet keine Suche. Der Sprung zur Prüfung erteilt keine Freigabe. Beides gilt auch bei gehaltener Eingabe- oder Leertaste. | `holding_the_key_on_starter_sources_cannot_launch_a_search`, `entering_the_review_never_counts_as_approving_the_packet` |
| 1 | Pflichtfragen, Einwilligung und Formularwechsel verhindern ungewollte Übergaben | [Lokale Browserprüfung](formularpruefung.md), `an_open_question_overrides_an_inconsistent_completion_flag` |
| 1 | Vor dem Ausfüllen stimmt der sichtbare Titel mit der Freigabe überein. Das eingebettete Formular zeigt seine Zieladresse. | `reviewed_form_checks_the_visible_posting_before_and_during_each_transfer`, `the_hosted_form_displays_its_actual_destination_and_keeps_the_shared_lock` |
| 1 | Eine beschädigte Sicherung reicht für eine Löschung nicht aus. Ein Abbruch erhält die vorherige Profilwahl. | `deleting_requires_a_readable_copy_of_every_profile`, `only_the_committed_change_pauses_selection_before_a_different_scheduled_profile` |
| 1 | Nur die ursprüngliche Bewerbung kann eine zugeordnete Versandsperre klären | `resolving_a_form_rechecks_the_stored_owner_before_either_write`, `ownerless_locks_require_a_separate_check_after_deletion_or_restore`, `an_unreadable_prior_profile_never_permits_send_and_reopening_retries_the_check` |
| 1 | Ein Schließversuch verwirft keine laufende Übergabe | `closing_cannot_discard_a_required_task_or_decide_in_the_background` |
| 1 | Lebenslauf und Anlage werden zusammen mit dem Profil gespeichert | `failed_cv_replacement_keeps_the_old_profile_and_file_until_retry`, `failed_profile_writes_leave_no_cv_or_attachment_even_when_delete_is_blocked` |
| 1 | Eine Ausgabe behält ihr Format und schützt später hinzugekommene Dateien | `mismatched_formats_leave_the_target_and_application_history_untouched`, `worker_backup_discards_partial_output_and_never_overwrites_a_late_file` |
| 1 | Neue Daten bleiben vor älteren Programmversionen geschützt, nach Wiederherstellung startet keine Suche vor der Profilwahl | `json_upgrade_backs_up_version_two_and_blocks_older_writers`, `recovery_keeps_the_damaged_copy_and_pauses_restored_schedules_across_restart` |
| 1 | Stellen, Jobalarme, Tabellen und noch offene Eingaben bleiben beim richtigen Profil | `only_the_originating_profile_can_accept_a_pending_link_or_job`, `a_csv_preview_can_only_be_imported_from_its_own_profile`, `replacing_a_profile_with_the_same_number_clears_input_history` |
| 1 | Verneinungen im Lebenslauf und zusätzliche persönliche Aussagen werden getrennt geprüft | `a_wrapped_denial_is_a_quote_only_with_its_context`, `a_new_clause_beside_a_quote_is_checked_in_each_document` |
| 1 | Ein abgewählter Lebenslaufentwurf und eine ausdrücklich zurückgestellte Nachricht bleiben gespeichert. Die Freigabe gilt nur für die ausgewählte Ausgabe. | `the_selected_original_leaves_the_unfinished_draft_out_of_every_output`, `an_original_pdf_approval_never_unlocks_an_excluded_word_draft_for_the_browser`, `postponing_the_mail_never_includes_it_in_the_packet_or_releases_the_eml` |
| 1 | Anrede, Empfänger und Dateien passen zur Freigabe | `recipient_determines_both_greeting_and_letter_address`, `a_mail_export_only_reopens_for_the_same_approved_documents_in_the_same_order` |
| 1 | Anzeigen an wiederverwendeten Adressen behalten ihre eigene Bewerbung und ihre Entwürfe | `old_drafts_stay_with_the_original_posting_when_a_link_is_reused`, `the_next_board_run_respects_two_separate_jobs_at_an_alert_link`, `completing_the_unique_web_hint_at_a_reused_link_needs_consent` |
| 2 | Das geplante Datum steht auch beim direkten Statuswechsel aus dem Nachweis vorab fest und lässt sich bearbeiten. | `resolving_an_uncertain_status_from_the_report_shows_and_corrects_the_proposed_date` |
| 2 | Der Monatsnachweis übernimmt das vor der Bestätigung angezeigte Versanddatum. Ein ungültiges Datum lässt sich zuerst korrigieren. | `confirming_a_past_handoff_previews_the_date_and_edits_the_month_before_recording`, `an_invalid_handoff_date_cannot_be_confirmed_and_keeps_the_lock` |
| 2 | Bei gleicher Anzeige führen abweichende Zeilenumbrüche und Leerzeichen zu keiner Änderungsmeldung. | `the_application_list_and_details_agree_on_whitespace_and_actual_posting_changes` |
| 2 | Die frühere Anzeige bleibt vor der aktuellen erkennbar. Ausgewählte Anlagen und bearbeitbare Entwürfe sind unterscheidbar. | `refreshed_postings_show_the_original_application_before_the_current_heading`, `a_selected_attachment_stays_visible_but_only_editable_text_counts_as_a_draft` |
| 2 | Bei Abbruch, Drosselung und unvollständiger Antwort entsteht keine falsche Schließung | `stopping_a_partial_board_keeps_saved_entries_and_continues_other_sources`, `explicit_json_refusals_do_not_trigger_more_titles_or_pages`, `duplicate_ids_on_a_single_board_page_do_not_prove_a_removal` |
| 2 | Arbeitsort, Präsenzregeln, Gehalt und verneinte Anforderungen bleiben unterscheidbar | `a_confirmed_place_survives_the_original_hint_but_not_a_real_location_change`, `home_office_exclusions_and_other_benefits_stay_in_their_clause`, `ambiguous_salaries_stay_unread`, `negated_titles_lists_and_employer_mentions_do_not_award_skill_points` |
| 2 | Gespeicherte Suchen und Filter bleiben nach Neustart und neuen Läufen erreichbar | `saved_searches_survive_restart_profile_switch_and_restore`, `an_overdue_search_never_uses_the_first_letter_of_a_missing_role`, `notice_and_older_run_restore_the_original_results_filter_without_hiding_new_jobs` |
| 2 | Blättern, Vorbereitung, Rückkehr und Fortsetzen eines langen Entwurfs | `the_posting_comes_first_and_only_explicit_preparation_starts_work`, `browsing_across_page_boundaries_returns_to_the_exact_row_without_changing_status`, `resuming_long_drafts_reveals_the_caret_before_typing_and_keeps_undo` |
| 2 | Eigene Aufgaben, Fristen und Termine je Bewerbung | `editing_one_of_two_actual_applications_never_replaces_the_other_task`, `only_open_saved_jobs_with_a_real_deadline_within_a_week_are_due`, `the_chosen_appointment_survives_removal_of_an_earlier_one_in_another_profile` |
| 2 | Ungeklärte Übergaben und fehlende Monatsangaben lassen sich direkt bearbeiten | `checking_delivery_reopens_the_exact_entry_and_preserves_the_month_without_confirming`, `each_proof_hint_focuses_the_missing_field_for_immediate_typing` |
| 3 | Die Prüfung setzt bei der nächsten offenen Aussage fort. Tastatur und Bildschirmleser erhalten den Satz zur jeweiligen Angabe. | `returning_to_the_review_finds_the_next_unchecked_claim_with_its_context`, `a_quick_review_click_puts_the_first_unconfirmed_claim_in_focus`, `the_keyboard_can_confirm_each_claim_and_then_reach_the_separate_approval` |
| 3 | Die Auswahl springt zur nächsten verfügbaren Firma. Beim Nachladen ist der erste neue Vorschlag erreichbar. Wird bereits im Filter geschrieben, bleibt die Eingabe aktiv. | `adding_an_employer_moves_to_the_next_unused_board_or_the_filter`, `showing_more_employers_focuses_the_first_new_choice`, `finishing_a_board_check_never_interrupts_typing_elsewhere`, `clearing_the_employer_filter_returns_to_the_edit` |
| 3 | Beim Vorbereiten der Nachricht steht die Schreibmarke im Empfängerfeld. Auf dem Mac funktionieren sowohl die Befehlstaste mit Pfeil als auch Strg mit Pos1 und Ende. | `creating_optional_mail_with_the_keyboard_continues_in_the_recipient_field`, `mac_draft_navigation_to_start_and_end_accepts_native_and_full_size_keyboard_shortcuts` |
| 3 | Die Liste prüft gleichwertige Suchwörter einmal. Ein zu langes Wort führt zu einem Hinweis. Der vollständige Text bleibt bearbeitbar. | `repeated_terms_and_equivalent_spellings_are_checked_once`, `an_unsearchable_word_cannot_silently_broaden_the_filter`, `a_long_text_filter_explains_the_problem_and_can_be_cleared` |
| 3 | Beim Blättern mit Eingabe oder Leertaste bleibt die Richtung erhalten. Am Ende ist die erste Stelle ausgewählt. | `continuous_keyboard_paging_preserves_direction_and_reaches_the_first_row_at_each_end`, `paging_back_from_the_next_posting_reveals_the_first_row_after_a_long_scroll` |
| 3 | Die Hinweise in Monatsnachweis und Tabellenimport lassen sich vor und zurück durchblättern. Eine weitere Eingabe auf dem ersten Hinweis der Tabelle verändert keine Daten. | `monthly_hint_pages_keep_direction_then_focus_the_first_missing_item`, `csv_hint_pages_keep_direction_without_importing_or_discarding_rows` |
| 3 | Im PDF steht ein Originallink bei der zugehörigen Bewerbung. Nur überlange Einträge dürfen sich auf mehrere Seiten verteilen. Word bekommt dieselben Umbruchvorgaben. Beide Formate bewahren Sonderzeichen in Namen und Links. | `monthly_pdf_keeps_the_employer_and_link_with_their_own_heading`, `monthly_word_keeps_each_record_together_without_linking_two_applications`, `monthly_pdf_keeps_all_lines_when_an_entry_exceeds_one_page`, `monthly_report_preserves_literal_marks_in_titles_names_and_urls` |
| 3 | Nach der Spaltenzuordnung bleibt die bearbeitete Spalte aktiv. Nach Übernehmen, Verwerfen oder Abbruch führt die Tastatur zurück zum Import. | `a_new_csv_preview_returns_to_the_column_that_was_remapped`, `closing_the_csv_preview_returns_to_import_at_normal_and_double_size`, `cancelling_a_pending_csv_read_returns_to_import_without_accepting_the_preview` |
| 3 | Beim Prüfen einer Sicherung führt die Tastatur zum Vergleich. Ändert sich der Stand, muss die Ersetzung erneut bestätigt werden. Bei pausierten Suchen bleibt die Profilwahl offen. | `backup_review_starts_on_its_heading_and_cancelling_returns_to_the_picker`, `a_changed_restore_candidate_reveals_the_new_comparison_without_consent`, `a_restore_with_a_due_schedule_focuses_the_notice_without_opening_a_profile` |
| 3 | Der Altimport zeigt den Bericht. Nach Speichern oder Lesefehler kehrt der Fokus zur zugehörigen Dateiauswahl zurück. | `after_importing_an_old_database_the_report_is_in_view`, `after_a_modal_transfer_the_original_backup_or_export_button_is_visible`, `returning_from_a_failed_read_restores_the_picker_without_losing_the_workspace` |
| 3 | Alle sieben Seiten bei schmalem Fenster und doppelter Größe, korrekte Anzeige von Auswahl und Tastaturfokus | `compact_menu_keeps_every_destination_in_view_at_double_size`, `only_the_current_page_is_marked_even_when_tab_moves_elsewhere`, `primary_button_distinguishes_hover_press_and_keyboard_focus`, [Vorleseprüfung](screenreaderpruefung.md) |
| 3 | Beim Vergrößern bleiben Suchfelder, Texteingabe und Rückgängig-Verlauf erreichbar. | `zoom_reveals_the_tab_target_without_undoing_manual_scrolling`, `search_fields_keep_focus_and_local_undo_across_column_changes` |
| 4 | 5.000 Stellen, Versionswechsel und Paketprüfung | [Alle Messwerte](lastpruefung.md), [Prüfprotokolle der Plattformen](rust-abnahme.md#prüfungen) |

## Prüfungen am 27.12.2026

- Unter Linux wurden alle sieben Seiten mit erfundenen Daten in Fenstern
  mit 1.180 × 800, 1.024 × 697 und 850 × 590 Bildpunkten angesehen. Auf
  der [Bewerbungsseite](bilder/bewerbungen-0.2.0.png) sind der nächste
  Schritt, ein laufendes Gespräch und der ungeklärte Versand unterscheidbar.
- Die Prüfung `first_steps_and_search_actions_remain_visible_with_three_notices`
  bestätigt den Einstieg und die beiden Suchaktionen bei 850 × 590.
  `three_complete_results_fit_below_the_filters_even_with_scheduled_updates`
  prüft bei 1.024 × 697 Punkten die obere Grenze von 190 Punkten für den
  ersten Titel und die vollständig sichtbaren Angaben aller drei Demostellen.
- Beim erneuten Versuch in einem echten Linux-Fenster unter Xvfb wurden
  alle sieben Bereiche mit `Strg+1` bis `Strg+7` aufgerufen. Zehn Schritte
  mit `Strg` und der Taste zum Vergrößern ergaben 200 %. Bei 850 × 590
  passten alle Ziele ins Menü. Beim Tabben rückten die Schaltflächen für
  die Suche, das Wiederherstellen und den Tabellenexport vollständig ins
  Bild. Von der ersten Titelzeile öffnete die Eingabetaste die Anzeige.
  `Strg+0` stellte die normale Größe wieder her. Beim Wechsel von zwei
  Spalten auf eine blieben die Schreibposition und der sichtbare Fokus in
  beiden Suchfeldern erhalten. `Strg+Z` entfernte jeweils den letzten
  Testbuchstaben aus „RustX“ und „BerlinY“.
- Eine gesonderte Prüfung verglich den angezeigten
  Sicherungsumfang mit einer gespeicherten Testdatei. Vorläufige Anschreiben
  und E-Mails waren darin enthalten, eine noch nicht übernommene
  Importvorschau fehlte wie vorgesehen. Der Test
  `the_backup_notice_includes_unfinished_drafts_but_excludes_import_previews`
  prüft beides.
- Orca folgte dem Weg von der Profilanlage über die Offline-Demo zur
  ersten Stelle und in deren Notizen. Die [Prüfung des Versionswechsels](rust-abnahme.md#versionswechsel-unter-linux)
  vergleicht unter anderem gespeicherte Dateien und Versandsperren.

## Leitlinien und überprüfbare Ziele

Die Maße sind eigene Ziele für JobFINDER. Auf den alten Bildern bei
1024 × 697 war die Suchaktion erst nach dem Scrollen erreichbar. Der erste
Treffer begann auf diesem Bildschirm ungefähr 377 Punkte unter dem oberen
Rand. Die neue Anordnung soll bei 850 × 590 ohne Scrollen zu Suche und Demo
führen. Bei 1024 × 697 sollen in der normalen Trefferansicht die erste
Stelle innerhalb der oberen 190 Punkte und drei ganze Beispielzeilen zu
sehen sein. Bei doppelter Schriftgröße dürfen Bedienfelder umbrechen.

- Weiße Arbeitsfläche, dunkle Schrift, eine zurückhaltende Akzentfarbe,
  erkennbare Felder und eine deutlich hervorgehobene Hauptaktion pro
  Aufgabe. Echte Schriftschnitte, Größe und Abstände geben die Lesereihenfolge
  vor. Grundlage sind die [GNOME-Hinweise zur Typografie](https://developer.gnome.org/hig/guidelines/typography.html)
  und die [Hinweise zu kontextabhängigen Aktionen](https://developer.gnome.org/hig/patterns/containers/header-bars.html).
- Die sieben Bereiche behalten ihre Tastenkürzel. In schmalen Fenstern nimmt
  die Navigation weniger Platz ein. Suche, Sortierung und Filter stehen bei
  der Liste. Orientierung bieten [Microsoft Fluent](https://fluent2.microsoft.design/components/web/react/core/nav/usage)
  und die [Tabellen von IBM Carbon](https://www.carbondesignsystem.com/building-blocks/core/components/data-table/guidelines).
  Die [Microsoft-Empfehlungen für Liste und Detail](https://learn.microsoft.com/en-us/windows/apps/develop/ui/controls/list-details)
  helfen beim Wechsel zwischen breiten und schmalen Fenstern.
- Text soll mindestens 4,5 zu 1 Kontrast erreichen. Tastaturfokus,
  Beschriftung, Auswahl und Fehler bleiben sichtbar. Die Ziele orientieren
  sich an den W3C-Erläuterungen zu [Kontrast](https://www.w3.org/WAI/WCAG22/Understanding/contrast-minimum.html),
  [Fokus](https://www.w3.org/WAI/WCAG22/Understanding/focus-not-obscured-minimum.html)
  und [Größe von Bedienelementen](https://www.w3.org/WAI/WCAG22/Understanding/target-size-minimum.html).
- Die [Bundesagentur für Arbeit](https://www.arbeitsagentur.de/arbeitslos-arbeit-finden/bewerbungstraining/job-finden)
  empfiehlt mehrere gespeicherte Suchen für verschiedene Suchkriterien.
  Für den Bewerbungsverlauf dienen der
  [Bewerbungskalender](https://www.arbeitsagentur.de/bildung/datei/arbeitsblatt-bewerbungskalender_ba021653.pdf)
  und der [Europass-Bewerbungsmanager](https://europass.europa.eu/de/news/structured-step-application-manager-0)
  als Orientierung für Firma, Stelle, Frist, Kontakt und Unterlagen.
