# Einzelprüfung von JobFINDER

Grundlage sind die [schriftlichen Anforderungen](anforderungsabgleich.md).
Die Kürzel nach der Nummer trennen die einzelnen Prüfpunkte in ihrer
Reihenfolge. Die Testnamen lassen sich über die Suche im Quelltext und
mit `cargo test --locked TESTNAME` finden. Besondere Prüfungen nennen
zusätzlich den jeweiligen Bericht.

**Stand 28.12.2026** · 172 Kriterien, davon 168 erfüllt. Der vollständige
Altimport (A-09.2) und die Profil-API (S-06) entfallen auf Nutzerentscheidung.
Für eine Live-Abfrage bei Adzuna (B-10e) und eine Hörprobe unter Windows (N-2)
fehlen die Mittel. Der Windows-Test liest Namen, Rollen und Zustände direkt
aus dem Programm aus. Weitere Grenzen der Paket- und Mailprüfung stehen in
der [Aufgabenliste](aufgaben.md).

Bei einer [unabhängigen Stichprobe](rust-abnahme.md#unabhängige-stichprobe-am-28122026)
am 28.12.2026 waren A-01.2 und A-06.3 nicht vollständig erfüllt. Beide
sind korrigiert und mit neuen Tests belegt.

Die vier [Zusatzkriterien für lokale KI](#lokale-ki-mit-glimmer) werden
getrennt von diesem Bestand geprüft.

Die [automatische Kontrolle](../packaging/check_criteria.py) vergleicht die
Kennungen und die genannten Tests mit der tatsächlich gebauten Linux-Version.
Sie prüft auch die lokalen Links und Überschriften in den Belegen. Die inhaltliche
Prüfung und das Ausführen der Tests bleiben getrennte Schritte.

```sh
cargo test --release --locked -- --list | python3 packaging/check_criteria.py
```

Vier der genannten Tests überspringt der gewöhnliche Testlauf. `offline_chrome`,
`offline_greenhouse_questions` und
`reviewed_form_checks_the_visible_posting_before_and_during_each_transfer`
brauchen einen installierten Chrome und laufen mit `--ignored`. Der vierte
ist `saved_results_5000`.

Der [5.000-Stellen-Test](lastpruefung.md) wird ausschließlich im optimierten
Build ausgeführt. Die normalen Tests brauchen weder einen Zugang zu einem
Dienst noch persönliche Unterlagen.

## A-01 · Arbeitsort und Homeoffice

| Kennung | Prüfkriterium | Stand | Beleg |
| --- | --- | --- | --- |
| A-01.1 | Homeoffice und mobiles Arbeiten werden auch beim Altimport und in benachbarten Listenpunkten erkannt. | Erfüllt | `legacy_import_keeps_decisions_notes_and_locks`, `adjacent_benefits_cannot_negate_home_office`, `separate_provider_fields_cannot_negate_offered_home_office`, `bilingual_work_modes`, `personio_keeps_work_mode_evidence_in_separate_sections` |
| A-01.2 | Tage, Anteile und Absagen ergeben Vor Ort, Hybrid oder Remote. | Erfüllt | `contradictions_and_limits`, `denied_remote_and_hybrid_work_in_short_and_long_postings`, `a_pasted_workplace_label_also_reaches_the_remote_filter`, `home_office_exclusions_and_other_benefits_stay_in_their_clause`, `labelled_shares_and_answers_are_read_in_either_order`, `equipping_or_serving_other_home_offices_is_not_an_offer` |
| A-01.3 | Office im Berufstitel oder in einem Programmnamen bestimmt keinen Arbeitsort. | Erfüllt | `office_titles_do_not_override_the_personio_description`, `bilingual_work_modes` |
| A-01.4 | Mehr als 30 kurze und lange Formulierungen sind geprüft. | Erfüllt | `bilingual_work_modes`, `long_texts_need_a_clear_statement`, `contradictions_and_limits` |
| A-01.5 | Ohne Aussage zur Präsenz bleibt der Arbeitsort unklar und im Filter sichtbar. | Erfüllt | `unflagged_jobs_without_a_work_arrangement_stay_visible`, `a_provider_default_is_not_an_office_requirement_in_the_remote_search`, `remote_filter_keeps_unclear_jobs_marked` |

## A-02 · Angaben aus den Stellenanzeigen

| Kennung | Prüfkriterium | Stand | Beleg |
| --- | --- | --- | --- |
| A-02.1 | Beispielantworten prüfen Datum, Stufe, Kontakt, Gehalt und weitere Quellangaben. Für Greenhouse gelten die [Grenzen der Listenabfrage](boards.md#firmenname-und-gehaltsangaben). | Erfüllt | `stored_examples_fill_metadata`, `provider_dates_and_pay_keep_their_original_units`, `sources_fill_change_date_level_and_address`, `greenhouse_pay_ranges_keep_cents_currency_and_regional_notes` |
| A-02.2 | Fehlende Angaben werden nicht durch Null oder das heutige Datum ersetzt. | Erfüllt | `missing_metadata_stays_empty`, `overview_marks_where_a_value_comes_from`, `empty_salary_markers_do_not_hide_provider_values_or_text_pay` |
| A-02.3 | Angabe aus der Quelle, Schätzung und aus dem Text erkannter Lohn sind unterscheidbar. | Erfüllt | `only_estimates_with_an_amount_get_the_jobsworth_label`, `adzuna_marks_estimates_and_never_shows_the_key`, `overview_marks_where_a_value_comes_from` |
| A-02.4 | Der Gehaltsvergleich nennt Annahmen zur Arbeitszeit und vergleicht nur passende Währungen. | Erfüllt | `comparison_names_its_assumption`, `salaries_in_other_currencies_are_not_compared` |
| A-02.5 | Arbeitgebernamen ersetzen interne Kennungen. Fehlende Namen werden erfragt oder als Lücke markiert. | Erfüllt | `unknown_boards_need_an_employer_before_the_check_and_keep_it_on_acceptance`, `accepting_a_failed_board_check_keeps_the_name_only_in_its_profile`, `employer_name_replaces_only_the_board_id`, `letters_never_address_a_board_id_as_the_employer`, `an_unknown_board_id_is_not_an_employer_in_a_saved_application_or_csv`, `mail_attachment_uses_only_a_resolved_employer`, `interview_preparation_uses_only_a_resolved_employer`, `reminders_use_resolved_names_in_the_current_and_other_profiles`, `receipt_company_never_uses_an_unresolved_board_id`, `missing_employers_stay_unknown_in_imported_and_fresh_postings`, `a_search_hint_is_not_an_addressee_or_an_employer_in_the_report` |

## A-03 · Treffer filtern und ordnen

| Kennung | Prüfkriterium | Stand | Beleg |
| --- | --- | --- | --- |
| A-03.1 | Zeitraum, Arbeitszeit, Vertrag, Sprache, Mindestgehalt und Quelle funktionieren einzeln und zusammen. | Erfüllt | `each_of_six_filters_survives_restart_and_excludes_only_its_mismatch`, `six_filters_together_keep_only_the_common_match_after_restart`, `translated_language_codes_match_the_same_filter`, `abbreviated_years_use_the_same_period_in_the_filter_and_the_label`, `hourly_pay_keeps_decimal_points_and_never_uses_the_cents_as_a_wage` |
| A-03.2 | Nach Neuheit sortiert stehen Stellen ohne Datum am Ende. Auch Titel und Firmen lassen sich alphabetisch ordnen. | Erfüllt | `newest_first_separates_undated_and_links_repeats`, `alphabetical_orders_survive_restart_and_leave_application_reminders_first` |
| A-03.3 | Anzeigen ohne Gehalt bleiben standardmäßig erhalten und lassen sich ausblenden. | Erfüllt | `missing_values_are_kept_unless_hidden`, `old_salary_placeholders_fall_back_to_the_posting_for_both_filters`, `an_open_salary_ceiling_does_not_confirm_a_higher_minimum` |
| A-03.4 | Die Liste zeigt Anzahl und aktive Filter. Jeder Filter lässt sich einzeln entfernen. | Erfüllt | `active_filters_are_removed_one_by_one`, `each_of_six_filters_survives_restart_and_excludes_only_its_mismatch`, `remote_class_and_known_closures_use_independent_filters_and_return_after_restart`, `clearing_list_filters_leaves_the_search_radius_and_ranking_in_place`, `repeated_terms_and_equivalent_spellings_are_checked_once`, `an_unsearchable_word_cannot_silently_broaden_the_filter`, `a_long_text_filter_explains_the_problem_and_can_be_cleared`, `result_and_application_filters_start_compact_and_keep_their_own_selection`, `first_live_search_on_a_legacy_profile_refreshes_saved_results_even_without_hits` |
| A-03.5 | Die Trefferfilter einschließlich Text und Status bleiben pro Profil erhalten. Bewerbungen sind davon unabhängig. | Erfüllt | `six_filters_together_keep_only_the_common_match_after_restart`, `filters_survive_restart_and_never_hide_applications`, `result_text_and_status_survive_restart_without_filtering_applications`, `notice_and_older_run_restore_the_original_results_filter_without_hiding_new_jobs`, `task_keyboard_round_trip_keeps_the_compact_application_list_and_filters`, `a_loaded_search_keeps_its_filters_in_the_direct_run_and_all_runs`, `a_manual_job_opens_even_outside_the_profile_filters_and_keeps_them_on_return`, `a_mail_import_keeps_the_profile_filters_when_the_link_is_outside_them`, `an_empty_manual_search_leaves_the_previous_run_and_filters_in_place` |

## A-04 · Websuche und Suchhinweise

| Kennung | Prüfkriterium | Stand | Beleg |
| --- | --- | --- | --- |
| A-04.1 | Die lokale Adresse ist wählbar. Externe Instanzen und Zugangsdaten in der Adresse sind gesperrt. | Erfüllt | `searxng_parameters_results_and_redaction`, `local_search_and_research_use_json_and_reject_unsafe_links` |
| A-04.2 | Der Verbindungstest unterscheidet Nichterreichbarkeit, blockiertes JSON, zu viele Anfragen und eine leere Trefferliste. | Erfüllt | `searxng_probe_distinguishes_unavailable_from_empty` |
| A-04.3 | Bei Ausfällen bleiben gültige Ergebnisse erhalten und die Ausfälle sichtbar. | Erfüllt | `searxng_reports_failed_engines_and_keeps_results`, `unavailable_web_search_keeps_the_feed_and_only_the_failed_source_is_retried`, `explicit_json_refusals_do_not_trigger_more_titles_or_pages`, `cancelling_with_repeated_web_hints_preserves_the_page_already_read` |
| A-04.4 | Ein leeres Suchfeld löst einen Hinweis aus und startet keine Anfrage. | Erfüllt | `empty_query_shows_a_message_without_starting_a_search`, `empty_separated_terms_do_not_trigger_manual_or_scheduled_requests`, `filler_words_cannot_trigger_a_broad_live_or_scheduled_fetch` |
| A-04.5 | Webausschnitte bleiben Suchhinweise bis zur Übernahme der Originalanzeige. | Erfüllt | `legacy_web_excerpts_only_become_postings_after_an_original_arrives`, `filters_stay_with_their_list_and_marks_are_shown`, `repeated_postings_keep_the_application`, `old_drafts_stay_with_the_original_posting_when_a_link_is_reused`, `only_the_reviewed_preview_can_complete_a_different_hint_after_consent`, `a_new_web_hit_at_a_manual_link_is_a_result_of_its_own`, `an_explicitly_corrected_web_hit_recognises_its_old_headline_only`, `a_confirmed_place_survives_the_original_hint_but_not_a_real_location_change`, `a_manually_completed_secondary_web_hit_is_found_again_after_reopening`, `another_matching_full_posting_also_makes_a_shared_link_ambiguous`, `web_search_picks_direct_jobs_over_indeed_search_pages_and_unrelated_locations`, `even_individual_indeed_hits_and_wrapped_links_are_skipped`, `directories_and_search_results_are_not_individual_vacancies`, `individual_board_links_and_unfamiliar_employers_survive`, `portal_branding_needs_an_individual_headline_and_a_detail_link`, `repeated_web_results_keep_the_matching_snippet_in_either_order`, `repeated_web_results_never_assemble_a_role_from_two_snippets`, `a_repeated_result_on_the_same_page_keeps_only_the_matching_posting`, `role_and_city_headings_on_job_indexes_are_not_individual_postings` |
| A-04.6 | Die alte Google-Einstellung entfällt. Der Import nennt SearXNG als Ersatz. | Erfüllt | `legacy_import_keeps_decisions_notes_and_locks`, `every_source_has_a_rule_and_external_portals_are_never_fetched` |
| A-04.7 | Ohne erreichbare Websuche liefert eine weitere Quelle weiterhin Stellen. | Erfüllt | `unavailable_web_search_keeps_the_feed_and_only_the_failed_source_is_retried` |

## A-05 · Grenzen und Quellenangaben

| Kennung | Prüfkriterium | Stand | Beleg |
| --- | --- | --- | --- |
| A-05.1 | Jede Quelle hat Zugriffsart, Regel-Link und Prüfdatum. Eigene Regeln und Vorgaben der Anbieter sind unterscheidbar. | Erfüllt | `every_external_portal_has_a_dated_rule_and_stays_manual`, `portal_decisions_link_the_evidence_for_the_right_portal`, [Portalprüfung vom 27.12.2026](zugriffsregeln.md), `live_source_rules_do_not_require_tabbing_through_browser_rules` |
| A-05.2 | Portale für die manuelle Suche werden auch unter Länderadressen nicht ausgelesen. | Erfüllt | `every_source_has_a_rule_and_external_portals_are_never_fetched`, `closed_portals_and_private_addresses_are_never_contacted`, `regional_portal_addresses_are_blocked_without_matching_other_companies`, `portal_filter_combines_group_and_name_before_listing_links`, `even_individual_indeed_hits_and_wrapped_links_are_skipped` |
| A-05.3 | Der Link zur Anzeige und der Anbieter bleiben neben dem eigenen Fundort in den Exporten erhalten. | Erfüllt | `report_keeps_submission_source_and_url_beside_origin_in_every_format`, `public_service_credit_remains_in_proof_and_job_exports`, `csv_is_safe_for_spreadsheets` |
| A-05.4 | Abrufgrenzen gelten über einen Neustart und nach fehlgeschlagenen Versuchen. | Erfüllt | `feed_interval_survives_restart_and_damaged_files`, `failed_attempts_always_reserve_the_full_feed_interval`, `counter_survives_a_restart` |
| A-05.5 | Die App respektiert Abrufsperren, Login und CAPTCHA. | Erfüllt | `robots_and_redirects_are_respected`, `redirects_are_blocked_and_cancel_stops_a_slow_body`, `offline_chrome`, `robots_normalizes_utf8_and_unreserved_octets_but_keeps_delimiters` |

## A-06 · Eigene Angaben bestätigen

| Kennung | Prüfkriterium | Stand | Beleg |
| --- | --- | --- | --- |
| A-06.1 | Erkannte Kenntnisse werden mit Fundstelle einzeln oder gesammelt bestätigt. | Erfüllt | `skills_name_their_source`, `resume_to_reviewed_draft_and_delete`, `replacing_the_cv_keeps_everything_else`, `earlier_negated_line_is_never_the_source_for_a_later_positive_hit`, `denied_skills_never_appear_as_positive_passages_or_manual_matches`, `shared_passage_shown_once_with_independent_choices_and_unchanged_cv`, `later_manual_skill_shares_its_passage_without_merging_distinct_quotes`, `skill_selection_is_explained_before_the_first_box_and_leaves_the_cv_intact`, `compact_resume_offers_skill_review_once_after_a_file_import`, `compact_resume_keeps_paste_and_manual_skills_reachable_without_any_suggestions`, `copied_lists_keep_the_denial_until_a_new_section`, `a_negative_bullet_list_has_no_positive_evidence_and_stops_before_new_claims`, `bulk_confirmation_skips_goals_third_parties_and_conflicts_but_keeps_real_examples`, `a_new_personal_passage_is_used_for_custom_profile_skills`, `an_old_confirmation_stays_removable_when_the_new_cv_only_mentions_a_goal`, `another_partys_denial_does_not_cancel_my_own_source`, `denial_by_another_person_is_a_mention_and_never_personal_experience` |
| A-06.2 | Eigener Lebenslauftext ist für Entwurf, Export und Bewerbung automatisch bestätigt. Nur zusätzliche persönliche Angaben erfordern Einzelbestätigung. | Erfüllt | [Nutzerentscheidung vom 26.12.2026](anforderungsabgleich.md#a-06-lebenslauffakten-wirklich-bestätigen-lassen), `resume_to_reviewed_draft_and_delete`, `cv_passages_and_whole_copies_require_only_the_general_document_review`, `the_original_bundle_accepts_cv_text_and_rechecks_after_replacement`, `the_browser_accepts_original_cv_text_but_still_checks_the_form`, `literal_cv_and_title_brackets_allow_review_but_never_replace_consent`, `mail_subject_and_text_require_their_own_evidence_after_approval`, `a_wrapped_denial_is_a_quote_only_with_its_context`, `never_using_a_skill_cannot_confirm_it_or_hide_neighboring_quotes`, `a_person_can_write_and_resume_an_unverified_draft_without_a_cv_file`, `inline_job_wishes_activity_and_card_fields_are_not_cv_evidence`, `xing_suggested_profiles_cannot_reopen_a_skill_section`, `a_wrapped_denial_applies_across_a_copied_bullet`, `tailoring_uses_only_ad_and_cv_and_selected_edits_need_a_fresh_review`, `a_negated_bullet_is_only_confirmed_with_its_original_denial`, `literal_resume_is_accepted_but_a_goal_or_denial_is_not_a_skill_claim`, `a_new_claim_checks_both_the_original_qualifier_and_other_valid_sources`, `interview_and_mail_do_not_promote_a_learning_goal_or_supplier_skill`, `the_manual_comparison_distinguishes_goals_from_personal_skills_and_keeps_the_original`, `reading_or_recruiting_cannot_confirm_a_new_statement_of_own_experience`, `a_new_use_claim_checks_both_sides_of_a_contradiction_in_every_document`, `someone_elses_lack_of_practice_does_not_invalidate_my_custom_skill`, `omitting_reordering_and_reformatting_whole_jobs_needs_no_check`, `a_plain_or_better_source_for_a_skill_needs_no_check`, `an_exchange_never_changes_number_time_role_or_level`, `tempting_changes_in_many_occupations_are_rejected` |
| A-06.3 | Offene Aussagen sperren die Freigabe. Die Anzeige belegt keine persönlichen Fähigkeiten. | Erfüllt | `only_personal_claims_outside_the_cv_need_separate_checks`, `unsupported_claims_are_listed_once`, `a_denied_degree_cannot_be_approved_by_confirming_only_a_number`, `confirming_a_degree_does_not_confirm_years_instead_of_projects`, `a_mixed_skill_list_only_needs_context_when_the_claim_changes`, `denying_a_skill_is_not_evidence_for_a_new_claim_or_an_interview_answer`, `independent_claims_require_separate_checks_even_without_keywords`, `a_new_clause_beside_a_quote_is_checked_in_each_document`, `entering_the_review_never_counts_as_approving_the_packet`, `the_keyboard_can_confirm_each_claim_and_then_reach_the_separate_approval`, `after_editing_mail_a_click_on_the_previous_claim_can_never_confirm_the_replacement`, `one_posting_and_cv_produce_a_complete_unapproved_draft`, `no_inherited_approval_by_copying_a_sentence_from_another_position`, `learning_and_basic_skills_cannot_be_promoted_to_experience`, `wishes_and_uncertainty_never_become_experience`, `wrapped_wishes_are_preserved_while_independent_edits_survive`, `tailoring_does_not_accept_inverted_or_ambiguous_evidence`, `a_conflicting_skill_and_a_new_one_need_two_distinct_checks`, `a_rephrased_disputed_claim_blocks_export_until_reviewed_separately`, `employer_period_and_role_from_different_jobs_need_a_check_in_every_document`, `exchanged_cv_lines_block_the_export_until_confirmed`, `a_limited_skill_cannot_silently_become_plain_use` |
| A-06.4 | Erfundene Zahl und erfundener Abschluss werden abgewiesen. | Erfüllt | `new_figure_and_degree_are_blocked_even_if_the_general_box_was_checked`, `rewrites_cannot_change_contact_dates_skills_or_add_markup_and_links`, `partial_quotes_cannot_change_the_context_of_protected_facts` |
| A-06.5 | Vor dem KI-Aufruf sind Empfänger und Umfang sichtbar. Der lokale Weg bleibt möglich. | Erfüllt | `ai_consent_is_optional_and_interview_uses_live_local_sources`, `analysis_without_cv_sends_only_job`, `endpoint_is_fixed`, `tailoring_requires_its_own_click_and_a_description_even_with_prior_cv_consent`, `cancellation_and_invalid_inputs_prevent_a_paid_draft_request`, `local_error_without_cv_permission_discloses_no_profile_or_cloud_key_and_keeps_saved_work` |

## A-07 · Berufe und Sprache

| Kennung | Prüfkriterium | Stand | Beleg |
| --- | --- | --- | --- |
| A-07.1 | Eigene Begriffe, Umlaute und Zusammensetzungen werden ohne falsche Worttreffer erkannt. | Erfüllt | `german_compounds_and_spellings`, `whole_words_and_technical_names`, `negated_mentions_and_employer_names_do_not_count`, `explicitly_requested_titles_override_only_the_generic_profession_exclusion`, `negated_titles_lists_and_employer_mentions_do_not_award_skill_points`, `english_pronouns_do_not_turn_customer_support_into_it_support` |
| A-07.2 | Fünf unterschiedliche Berufsfelder liefern nachvollziehbare Treffer. | Erfüllt | `professions_match_with_an_explanation`, `qualified_logistics_jobs_do_not_match_general_warehouse_helpers` |
| A-07.3 | Ohne vorgegebene Kenntnisse werden andere Merkmale stärker gewichtet. | Erfüllt | `alternatives_and_empty_criteria`, `local_language_and_professions`, `targeted_search_rejects_negated_skills_and_keeps_a_whole_alternative` |
| A-07.4 | Ein fehlender Begriff in der Anzeige gilt nicht als fehlende Fähigkeit. | Erfüllt | `lookalikes_are_reported_as_not_found_in_the_posting` |
| A-07.5 | Die Oberfläche zeigt bekannte Anbieterangaben zu Sprache, Vertrag und Lohnzeitraum auf Deutsch. Unbekannte Originalangaben bleiben erhalten. | Erfüllt | `provider_codes_are_translated_only_for_display`, `unknown_labels_and_missing_periods_are_preserved`, `csv_and_job_overview_use_the_same_german_labels` |

## A-08 · Jede Bewerbung einzeln prüfen

| Kennung | Prüfkriterium | Stand | Beleg |
| --- | --- | --- | --- |
| A-08.1 | Die Freigabe zeigt Firma, Stelle, Zieladresse, Dokument und Kontaktdaten. | Erfüllt | `one_form_shows_the_target_file_and_contact_before_consent`, `form_review_distinguishes_the_board_check_from_each_final_action`, `jumps_to_output_and_form_are_local_and_grant_no_permissions`, `the_form_explains_which_title_can_receive_personal_data_before_consent`, `the_hosted_form_displays_its_actual_destination_and_keeps_the_shared_lock`, `the_chosen_action_and_exact_file_reach_the_browser_and_the_archive` |
| A-08.2 | Eine Änderung an Profil, Anzeige, Ziel, Kontaktdaten oder Lebenslauf hebt die Freigabe auf. | Erfüllt | `consent_expires_after_contact_cv_posting_and_profile_changes`, `form_must_match_the_board_and_its_posting`, `resume_text_and_original_follow_the_opened_file_after_replacement`, `failed_cv_replacement_keeps_the_old_profile_and_file_until_retry`, `lever_workplace_change_revokes_fill_and_send_without_reserving_the_form`, `renewed_deadline_needs_a_fresh_review_but_no_extra_search`, `undo_cannot_move_a_first_name_between_profiles`, `discarding_the_generated_mail_revokes_approval_and_never_recreates_it_on_redraw`, `resume_links_bypass_expanded_text_and_keep_edits_in_the_active_profile`, `reviewed_form_checks_the_visible_posting_before_and_during_each_transfer`, `an_original_pdf_approval_never_unlocks_an_excluded_word_draft_for_the_browser`, `a_fast_second_click_on_prepare_email_does_not_approve_the_application`, `replacing_a_file_from_xing_is_atomic_and_never_approves_a_draft`, `a_new_ad_or_reopened_job_never_accepts_a_late_cv_proposal`, `changed_source_and_cancellation_discard_unaccepted_changes_and_permission`, `tailoring_keeps_the_choice_to_defer_mail_but_revokes_packet_consent` |
| A-08.3 | Wischen merkt eine Stelle vor oder verwirft sie. | Erfüllt | `click_through_offline_workflow`, `swiping_right_keeps_and_left_ignores_without_ever_sending` |
| A-08.4 | Login, Sicherheitsabfragen, Zusatzfragen und Einwilligungen bleiben manuell. | Erfüllt | `offline_chrome`, `offline_greenhouse_questions`, `an_open_question_overrides_an_inconsistent_completion_flag`, `the_form_prompts_a_full_browser_review_when_thirty_questions_are_shown` |
| A-08.5 | Ungewisser Versand bleibt gesperrt, auch nach einem Neustart. | Erfüllt | `lock_and_status_follow_the_result`, `workflow_survives_restart_and_isolates_profiles`, `releasing_a_moved_form_only_unlocks_the_original_attempt`, `offline_chrome`, `closing_cannot_discard_a_required_task_or_decide_in_the_background`, `unknown_delivery_and_ignored_jobs_are_never_shown_as_sent`, `correcting_status_and_removing_the_archive_cannot_transfer_a_lock`, `multiple_claims_keep_the_lock_and_disarm_a_previous_release`, `resolving_a_form_rechecks_the_stored_owner_before_either_write`, `an_invalid_handoff_date_cannot_be_confirmed_and_keeps_the_lock` |
| A-08.6 | Die Freigabe gilt für ein Formular. Geplante Suchen starten keine Bewerbungen. | Erfüllt | `scheduled_search_neither_analyzes_nor_applies_even_with_one_form_reviewed`, `consent_expires_after_contact_cv_posting_and_profile_changes`, `a_reused_form_link_allows_preparation_but_cannot_release_another_send`, `an_unreadable_prior_profile_never_permits_send_and_reopening_retries_the_check` |

## A-09 · Wechsel aus der früheren Version

| Kennung | Prüfkriterium | Stand | Beleg |
| --- | --- | --- | --- |
| A-09.1 | Die App liest eine Kopie der früheren Datenbank. Die Eingabedatei bleibt unverändert. | Erfüllt | `legacy_import_keeps_decisions_notes_and_locks`, `cancelled_import_and_csv_insert_rollback_rows_already_written`, `a_different_legacy_web_result_at_the_same_url_keeps_its_own_notes`, `after_importing_an_old_database_the_report_is_in_view` |
| A-09.2 | Vollständige Übernahme aller alten Daten und identische Gesamtzahlen. | Bewusst entfallen | Der Nutzer hat den Umfang des Altimports ausdrücklich reduziert. Der Bericht weist übernommene und ausgelassene Mengen aus. Geprüft mit `import_report_and_restore`. |
| A-09.3 | Vorhandene Versandsperren bleiben auch in anderen Profilen wirksam. | Erfüllt | `legacy_import_keeps_decisions_notes_and_locks`, `restore_replaces_data_but_never_a_lock`, `only_the_reserving_profile_can_record_or_release_the_same_form`, `ownerless_locks_require_a_separate_check_after_deletion_or_restore` |
| A-09.4 | Fehler und Abbruch hinterlassen keine teilweise übernommenen Datensätze. Ein neuer Versuch bleibt möglich. | Erfüllt | `unusable_legacy_files_change_nothing`, `cancelled_import_and_csv_insert_rollback_rows_already_written`, `cancelled_candidate_and_restore_preserve_source_workspace_and_safety_copy`, `import_report_and_restore` |
| A-09.5 | Die 19 früheren Funktionsbereiche und ihre Teilfunktionen sind dem heutigen Bedienweg zugeordnet. | Erfüllt | [Funktionsvergleich vom 27.12.2026](funktionsvergleich.md), [Ergebnisspalte im alten Vergleich](anforderungsabgleich.md#funktionsabgleich-mit-head). |
| A-09.6 | Start, Suche und Neustart funktionieren ohne KI und Docker. | Erfüllt | `click_through_offline_workflow`, `workflow_survives_restart_and_isolates_profiles` |

## B-01 · Orte und Entfernungen

| Kennung | Prüfkriterium | Stand | Beleg |
| --- | --- | --- | --- |
| B-01.1 | Postleitzahl und Ort mit Umkreis funktionieren auch bei gleichen Codes in mehreren Ländern. | Erfüllt | `local_postal_codes_and_distances_use_the_embedded_atlas`, `shared_postal_codes_keep_every_country_until_chosen`, `country_qualifiers_belong_to_their_own_address_in_cross_border_lists`, `foreign_qualifiers_never_reintroduce_a_namesake_or_remove_another_site`, `swiss_postcodes_and_canton_suffixes_resolve_namesakes`, `web_postcodes_must_agree_with_the_country_and_city` |
| B-01.2 | Im Umkreis von 25 km um Köln liegt Leverkusen, Berlin liegt außerhalb. | Erfüllt | `radius_around_a_city`, `radius_filters_rates_and_asks_for_the_right_place`, `typing_a_place_scopes_new_and_old_hits_even_without_a_radius`, `a_mandatory_radius_checks_remote_and_unlocated_jobs_after_a_restart` |
| B-01.3 | Bei Frankfurt und Neustadt erscheint die Ortsauswahl auch ohne Radius. | Erfüllt | `ambiguous_names_and_codes_offer_a_choice_even_without_radius`, `short_names_prefer_the_city_and_ask_when_unclear`, `portal_search_keeps_the_qualifier_of_the_first_location`, `query_targets_vacancies_and_preserves_choices_and_qualifiers`, `radius_filters_rates_and_asks_for_the_right_place`, `suggesting_a_city_preserves_the_country_and_needed_qualifiers`, `an_explicit_foreign_location_never_falls_back_to_a_domestic_namesake` |
| B-01.4 | Auch kleine Orte neben einer Großstadt werden einzeln geprüft. | Erfüllt | `separate_locations_keep_small_towns`, `separate_postal_codes_and_cities_are_both_searchable`, `explicit_web_locations_are_usable_for_local_filtering`, `unrelated_ambiguous_and_conflicting_cities_do_not_establish_a_job_location`, `abbreviated_cities_and_trailing_schedules_preserve_the_place`, `a_foreign_country_qualifies_its_city_instead_of_widening_the_search`, `foreign_addresses_keep_their_own_boundaries_in_a_list`, `full_foreign_state_names_and_postcodes_do_not_resurrect_domestic_cities`, `empty_city_tokens_before_state_and_country_are_harmless` |
| B-01.5 | Die Ortsauswertung arbeitet mit den eingebetteten Ortsdaten. | Erfüllt | `local_postal_codes_and_distances_use_the_embedded_atlas`, `geographic_names_keep_administrative_endings_but_not_corporate_postcodes` |

## B-02 · Mehrfach veröffentlichte Stellen

| Kennung | Prüfkriterium | Stand | Beleg |
| --- | --- | --- | --- |
| B-02.1 | Rechtsformen, Geschlechterzusätze und Schreibweisen verhindern die Gruppierung nicht. | Erfüllt | `titles_and_employers_are_normalised`, `two_vacancies_on_one_feed_page_keep_both_jobs_but_not_the_repetition` |
| B-02.2 | Andere Standorte oder deutlich andere Texte bleiben getrennt. | Erfüllt | `repeats_are_linked_and_different_jobs_stay_separate`, `equally_long_rewrites_can_split_and_rejoin_a_group`, `reused_link_keeps_both_board_ids_and_only_the_original_application_after_restart`, `board_ids_win_when_two_saved_postings_swap_links`, `a_shared_link_cannot_override_a_manually_recorded_city`, `two_alerts_from_one_sender_do_not_share_decisions`, `a_different_board_job_at_a_manual_link_keeps_its_own_result`, `earlier_applications_use_the_original_fragment_and_snapshot`, `ambiguous_reference_codes_do_not_merge_independent_jobs`, `an_excluded_board_listing_cannot_change_an_applied_alert`, `different_feed_listings_with_no_employer_do_not_share_notes_or_decisions`, `a_new_board_id_at_a_shared_link_can_be_prepared_in_either_profile`, `an_intermediate_page_heading_does_not_transfer_an_application_on_url_reuse`, `a_sparse_search_hit_cannot_erase_the_evidence_of_a_different_city_or_employer`, `an_old_web_hit_keeps_its_draft_when_the_city_is_recognised_on_refresh`, `a_sparse_refresh_cannot_erase_an_older_city_named_only_in_the_web_excerpt`, `a_new_matching_web_excerpt_cannot_advertise_an_unrelated_saved_correction` |
| B-02.3 | Alle Fundorte sind einzeln erreichbar. Die Arbeitgeberanzeige steht zuerst. | Erfüllt | `employer_link_is_first_and_every_source_can_be_opened_and_split`, `feed_and_employer_keep_both_origins_at_the_same_url_in_either_order`, `visiting_a_second_source_keeps_the_position_and_returns_to_the_first_source`, `the_source_link_finds_a_draft_from_both_the_list_and_the_employer_posting` |
| B-02.4 | Status, nächste Aufgabe, Wiedervorlage und Notizen gelten gemeinsam. Beim Trennen bleibt die einzelne Bewerbung erhalten. | Erfüllt | `tracker_follows_the_group_after_a_new_board_restart_undo_and_split`, `applying_through_another_source_creates_one_real_application_and_keeps_its_lock`, `two_already_sent_applications_keep_their_own_records_when_split`, `the_form_uses_the_group_decision_and_keeps_the_selected_target`, `follow_up_calendar_uses_the_shared_status_from_either_source`, `editing_one_of_two_actual_applications_never_replaces_the_other_task`, `applications_list_keeps_each_submission_accessible_and_filters_its_own_status`, `undated_tasks_survive_notes_and_a_split_but_yield_to_a_shared_edit`, `a_note_cannot_revive_an_undated_task_but_an_independent_application_can`, `an_applied_generic_hint_does_not_claim_a_later_specific_job`, `a_previous_page_heading_is_not_evidence_of_an_application_for_a_specific_role`, `a_shared_submission_is_distinct_from_the_draft_at_a_different_source` |
| B-02.5 | Eine falsche Zuordnung lässt sich dauerhaft und für beide Stellen trennen. | Erfüllt | `earlier_applications_and_lookalikes_are_shown`, `separating_two_postings_rolls_back_both_on_write_failure`, `the_next_board_run_respects_two_separate_jobs_at_an_alert_link`, `completing_the_unique_web_hint_at_a_reused_link_needs_consent`, `a_shared_link_preview_expires_when_another_hint_starts_matching`, `one_hint_becoming_ambiguous_also_expires_an_existing_comparison` |

## B-03 · Geplante und wiederholte Suchen

| Kennung | Prüfkriterium | Stand | Beleg |
| --- | --- | --- | --- |
| B-03.1 | Die geplante Suche ist anfangs ausgeschaltet. Quellen und Mindestpassung sind je Profil getrennt. Hinweise überstehen einen Neustart. | Erfüllt | `due_after_the_interval_and_missed_runs_count_once`, `notice_counts_new_jobs_from_the_chosen_score`, `scheduled_notice_survives_restart_until_opened`, `pending_notices_are_profile_local_and_never_resurrect_after_retry_or_dismissal`, `scheduled_search_waits_for_adzuna_access_but_keeps_other_sources`, `restoring_a_due_schedule_waits_for_a_profile_even_after_restart`, `the_footer_gives_a_new_search_notice_priority_over_ready`, `a_removed_run_never_reveals_other_jobs_and_a_profile_switch_forgets_the_target`, `notice_actions_stay_together_and_zoomed_dismissal_preserves_the_page`, `notices_for_every_new_job_survive_turning_the_schedule_off_and_back_on`, `unread_notice_keeps_its_original_search_and_threshold_after_restart`, `a_legacy_unread_notice_does_not_invent_a_threshold_or_disappear`, `schedule_uses_the_starting_profile_even_after_reranking_during_the_run` |
| B-03.2 | Die Oberfläche erklärt die Bedingung, dass Programm und Profil geöffnet bleiben müssen. | Erfüllt | `schedule_explains_that_the_app_and_profile_must_be_open`, `deleting_the_open_profile_never_runs_another_profiles_scheduled_search`, `deleting_a_profile_requires_a_durable_pause_when_another_search_is_scheduled` |
| B-03.3 | Ein verpasster Lauf wird höchstens einmal nachgeholt. | Erfüllt | `due_after_the_interval_and_missed_runs_count_once`, `a_due_schedule_searches_once_and_reports_new_jobs`, `an_overdue_search_never_uses_the_first_letter_of_a_missing_role`, `selecting_the_first_usable_source_leaves_time_to_review_it`, `only_an_accepted_first_board_restarts_an_overdue_interval`, `a_regular_deadline_waits_for_an_edit_without_skipping_an_interval`, `choosing_an_ambiguous_place_pauses_a_due_search_but_changing_km_does_not`, `a_failed_safety_copy_keeps_the_current_profile_when_other_searches_are_scheduled`, `only_the_committed_change_pauses_selection_before_a_different_scheduled_profile` |
| B-03.4 | Beim ersten Fund zählt eine Gruppe einmal. Ein weiterer Fundort löst keine erneute Meldung aus. | Erfüllt | `first_sighting_counts_a_group_once_across_sources_and_only_in_its_first_run`, `a_new_source_never_announces_an_old_ignored_or_applied_job_as_fresh`, `legacy_application_is_not_new_when_its_board_returns_it_again` |
| B-03.5 | Geänderte Inhalte, Ort, Gehalt und Frist sind separat von neuen Stellen markiert. Variierende Suchauszüge zählen nicht. | Erfüllt | `search_snippets_are_not_changes_to_a_posting`, `changes_to_location_salary_and_deadline_are_recorded_separately`, `filters_stay_with_their_list_and_marks_are_shown` |
| B-03.6 | Geplante Suchen starten weder KI-Abfragen noch Bewerbungen. | Erfüllt | `scheduled_search_neither_analyzes_nor_applies_even_with_one_form_reviewed` |

## B-04 · Gültigkeit der Anzeige

| Kennung | Prüfkriterium | Stand | Beleg |
| --- | --- | --- | --- |
| B-04.1 | Eine abgelaufene Frist oder eine Schließung durch die Firma ist gekennzeichnet. | Erfüllt | `deadline_day_is_open_and_further_sites_count`, `closed_and_expired_postings_are_distinct_from_missing_jobs`, `only_open_saved_jobs_with_a_real_deadline_within_a_week_are_due`, `deadlines_use_the_saved_group_status_and_link_to_the_authoritative_source`, `the_deadline_is_readable_before_the_first_action_with_and_without_expiry`, `the_date_is_shown_once_and_unparsed_deadline_text_survives`, `empty_or_unavailable_postings_never_offer_to_continue_a_draft` |
| B-04.2 | Nur eine vollständige Arbeitgeberliste belegt, dass eine Stelle fehlt. Leere SmartRecruiters-Antworten bleiben offen. | Erfüllt | `board_status_requires_positive_evidence_or_a_complete_board`, `overlapping_smartrecruiters_pages_cannot_prove_a_posting_is_missing`, `incomplete_boards_and_empty_smartrecruiters_never_remove_a_saved_job`, `absent_or_changing_totals_never_prove_a_smartrecruiters_job_is_gone`, `overlapping_teamtailor_pages_keep_missing_jobs_unconfirmed`, `only_the_remote_ok_terms_header_is_skipped`, `duplicate_ids_on_a_single_board_page_do_not_prove_a_removal`, `a_replacement_in_a_complete_feed_is_no_proof_the_old_job_is_still_open` |
| B-04.3 | Text, Fundort, Datum und Notizen bleiben auch bei verschwundenen Anzeigen gespeichert. | Erfüllt | `incomplete_boards_and_empty_smartrecruiters_never_remove_a_saved_job`, `closed_and_expired_postings_are_distinct_from_missing_jobs`, `a_link_used_as_a_feed_identifier_cannot_move_a_draft_or_carry_over_text`, `the_application_list_and_details_agree_on_whitespace_and_actual_posting_changes` |
| B-04.4 | Vor Originalanzeige und Formular prüft die App die Arbeitgeberliste. Danach ist ein neuer Klick nötig. | Erfüllt | `the_board_is_checked_before_any_form_reservation`, `a_new_or_changed_posting_cannot_reuse_the_checked_form`, `the_original_link_requires_a_current_check_only_for_employer_boards`, `repeated_omission_of_the_description_warns_without_an_endless_search_loop`, `application_snapshot_names_a_deadline_change_even_when_text_is_identical`, `comparison_covers_structured_posting_changes_and_ignores_layout`, `a_single_posting_check_cannot_copy_the_deadline_of_a_replacement` |

## B-05 · Bewerbungen nachverfolgen

| Kennung | Prüfkriterium | Stand | Beleg |
| --- | --- | --- | --- |
| B-05.1 | Nächste Aufgabe, Datum, Weg, Kontakte und Termine ergänzen einen Notizverlauf. | Erfüllt | `previous_notes_and_next_task_survive_restart`, `both_final_statuses_can_be_chosen_with_application_details`, `deleting_appointments_preserves_old_calendar_ids_and_never_reuses_them`, `today_precedes_backlog_and_invalid_times_are_never_announced`, `application_rows_show_the_next_valid_appointment_of_open_applications`, `sorting_applications_prefers_valid_reminders_or_chosen_application_dates`, `removing_a_contact_cannot_reinsert_the_name_on_the_next_contact`, `a_third_source_keeps_its_own_task_beside_two_submissions`, `regrouping_an_open_posting_never_writes_undo_history_to_another_tracker`, `agenda_restores_the_exact_event_across_pages_and_after_reordering` |
| B-05.2 | Jede neue Ausgabe bleibt als unveränderte Datei abrufbar. Die Browserassistenz hält ihre eigenen bestätigten Feldwerte fest. | Erfüllt | `bundle_survives_replacement_deletion_and_restore_byte_for_byte`, `browser_archive_keeps_the_file_and_only_the_answers_actually_filled`, `lost_submit_reply_keeps_confirmed_fields_and_lock_after_restart`, `letter_bundle_and_mail_draft`, `cv_changes_preserve_archives_documents_and_files_owned_by_other_profiles`, `failed_profile_writes_leave_no_cv_or_attachment_even_when_delete_is_blocked`, `approved_format_determines_the_written_and_archived_file_and_log`, `mismatched_formats_leave_the_target_and_application_history_untouched`, `automatic_suffix_never_overwrites_a_file_even_during_bundle_creation`, `the_chosen_action_and_exact_file_reach_the_browser_and_the_archive` |
| B-05.3 | „Zurückgezogen“ und „Keine Antwort“ sind auswählbar und bleiben gespeichert. | Erfüllt | `both_final_statuses_can_be_chosen_with_application_details` |
| B-05.4 | Beim Start sind Fälligkeiten aller Profile sichtbar und öffnen die richtige Stelle. Das zuletzt verwendete Profil wird wieder geöffnet. | Erfüllt | `startup_opens_last_profile_and_links_due_tasks_to_their_owners`, `startup_pages_reach_other_profiles_and_filter_appointments`, `startup_falls_back_after_deletion_and_refreshes_on_import_and_restore`, `independent_tasks_survive_notes_but_shared_deletion_applies_in_every_profile`, `grouped_appointments_keep_each_applications_own_status_across_profiles`, `reminders_keep_the_application_after_a_refresh_in_both_profiles`, `shared_follow_up_uses_the_snapshot_of_the_only_application` |
| B-05.5 | Termine lassen sich mit dauerhafter Kennung in den Kalender übernehmen. | Erfüllt | `calendar_files_are_escaped_and_folded`, `deleting_appointments_preserves_old_calendar_ids_and_never_reuses_them`, `calendar_write_failure_names_a_remedy_without_personal_details`, `follow_up_calendar_uses_the_shared_status_from_either_source`, `follow_up_uids_survive_restart_and_stay_separate_across_profiles`, `follow_up_export_waits_for_a_durable_uid`, `quick_actions_touch_only_the_selected_task_and_keep_calendar_identity_until_done`, `the_chosen_appointment_survives_removal_of_an_earlier_one_in_another_profile`, `both_calendar_exports_follow_the_application_until_status_correction`, `shared_follow_up_uses_the_snapshot_of_the_only_application` |

## B-06 · Eigene Stellen

| Kennung | Prüfkriterium | Stand | Beleg |
| --- | --- | --- | --- |
| B-06.1 | Titel, Firma, Link und eigener Text reichen aus. Eine Stelle ohne Link ist möglich. | Erfüllt | `jobs_without_a_link_stay_apart`, `a_known_external_link_accepts_pasted_text_without_losing_its_history`, `portal_to_manual_capture_explains_required_fields_on_a_narrow_screen` |
| B-06.2 | Eine frei lesbare Stellenanzeige erscheint zunächst zur Prüfung. | Erfüllt | `page_becomes_a_manual_job`, `found_jobs_and_mail_links_need_a_click`, `schema_postal_codes_survive_with_and_without_a_city`, `additional_sites_are_searchable_without_a_primary_location` |
| B-06.3 | Ein bekannter Suchhinweis lässt sich ohne Abruf mit eigenem Text vervollständigen. | Erfüllt | `a_known_external_link_accepts_pasted_text_without_losing_its_history`, `closed_portals_and_private_addresses_are_never_contacted`, `old_drafts_stay_with_the_original_posting_when_a_link_is_reused`, `only_the_reviewed_preview_can_complete_a_different_hint_after_consent` |
| B-06.4 | Bewertung, Gruppierung und Nachverfolgung funktionieren bei eigenen Stellen. | Erfüllt | `cautions_keep_a_manual_job_visible_and_its_score_unchanged`, `earlier_applications_and_lookalikes_are_shown` |

## B-07 · Datenaustausch, Sicherung und Wiederherstellung

| Kennung | Prüfkriterium | Stand | Beleg |
| --- | --- | --- | --- |
| B-07a | Tabellen mit Umlauten und Schutz vor Formeln lassen sich für Excel speichern. | Erfüllt | `csv_is_safe_for_spreadsheets`, `csv_and_job_overview_use_the_same_german_labels`, `application_csv_uses_group_decision_tracker_and_original_posting`, `application_csv_keeps_two_submissions_and_their_own_records` |
| B-07b | Die Vorschau zeigt Zuordnung, ungültige Werte, ausgelassene Zeilen und Dubletten mit Zeilennummern. Vor der Übernahme wird neu geprüft. | Erfüllt | `csv_record_starts_follow_physical_lines`, `csv_preview_explains_every_problem_before_import`, `csv_preview_rechecks_mapping_and_existing_jobs`, `large_csv_preview_pages_all_hints_and_resets_after_remapping`, `tables_add_jobs_and_never_change_existing_ones`, `csv_dates_cannot_override_a_conflicting_or_unknown_status`, `csv_separator_ignores_punctuation_in_quoted_headings`, `csv_pending_reply_is_only_a_submission_in_our_monthly_report`, `csv_preview_recognises_moved_postings_and_submission_snapshots`, `csv_preview_skips_extra_values_by_physical_line_before_inferring_status`, `a_new_csv_preview_returns_to_the_column_that_was_remapped` |
| B-07c | Die Sicherung enthält die Originaldateien und keine Zugangsschlüssel der beiden optionalen Dienste. | Erfüllt | `backup_keeps_original_files_and_excludes_both_session_keys`, `files_survive_backup_and_restore_and_go_with_their_profile`, `worker_backup_discards_partial_output_and_never_overwrites_a_late_file`, `profile_deletion_uses_a_worker_and_restores_its_original_safety_copy`, `new_workspace_and_backups_are_private_without_changing_existing_directories`, `restore_preview_uses_a_private_copy_and_preserves_source_permissions`, `export_cannot_replace_the_database_or_any_of_its_control_files`, `settings_explain_scope_and_privacy_before_export_and_fit_at_double_zoom`, `the_backup_notice_includes_unfinished_drafts_but_excludes_import_previews`, `an_unreadable_neighbour_blocks_an_unusable_backup_of_the_selected_profile`, `an_unreadable_saved_job_or_run_prevents_publication_and_deletion` |
| B-07d | Im leeren Arbeitsbereich stimmen alle wiederhergestellten Datensätze, Dateien und Sperren mit dem Ausgangsbestand überein. | Erfüllt | `empty_workspace_with_a_percent_path_restores_all_records_files_and_locks`, `restored_file_numbers_never_reuse_deleted_or_missing_attachments`, `restored_old_selection_cannot_attach_the_next_pdf_to_the_application`, `comparison_keeps_unreadable_local_profile_visible_without_exposing_its_contents`, `recovery_compares_saved_profiles_and_requires_review_after_a_local_change`, `editing_only_a_note_requires_a_new_restore_confirmation`, `replacing_a_profile_with_the_same_number_clears_input_history`, `restore_comparison_warns_about_a_schedule_in_a_later_profile`, `lost_restore_result_respects_the_saved_pause_even_when_profile_ids_match`, `restore_uses_the_reviewed_copy_even_when_the_selected_file_changes`, `deleting_requires_a_readable_copy_of_every_profile` |
| B-07e | Vor einer Änderung der Datenbankstruktur wird eine Sicherung erstellt. | Erfüllt | `existing_data_is_saved_before_a_schema_upgrade`, `json_upgrade_backs_up_version_two_and_blocks_older_writers`, `targeted_search_upgrade_protects_profile_and_named_search_from_version_three` |

## B-08 · Monatlicher Nachweis

| Kennung | Prüfkriterium | Stand | Beleg |
| --- | --- | --- | --- |
| B-08a | Monat, Datum, Arbeitgeber, Stelle, Weg, Fundort und Ergebnis stimmen auch nach einer Korrektur. | Erfüllt | `a_month_lists_applications_and_missing_details`, `sent_application_is_never_undone_by_accident`, `browser_confirmation_uses_a_new_date_after_an_old_unsent_entry`, `old_dates_on_unsent_jobs_survive_as_notes_and_never_date_a_new_application`, `proof_supplements_survive_restart_in_all_formats_but_not_a_new_application`, `monthly_proof_links_back_to_selected_month_and_logs_each_supplement`, `each_proof_hint_focuses_the_missing_field_for_immediate_typing`, `the_month_stays_reachable_from_a_related_posting_but_proof_fields_stay_on_the_submission`, `a_status_correction_archives_the_last_channel_once_and_a_new_handover_uses_its_own`, `older_corrected_entries_do_not_lend_their_channel_to_a_new_application`, `confirming_a_past_handoff_previews_the_date_and_edits_the_month_before_recording`, `resolving_an_uncertain_status_from_the_report_shows_and_corrects_the_proposed_date`, `monthly_pdf_keeps_the_employer_and_link_with_their_own_heading`, `monthly_word_keeps_each_record_together_without_linking_two_applications`, `monthly_pdf_keeps_all_lines_when_an_entry_exceeds_one_page`, `monthly_report_preserves_literal_marks_in_titles_names_and_urls` |
| B-08b | Nur versandte Bewerbungen zählen. Ungeklärte sind kenntlich. | Erfüllt | `printable_document_is_readable_and_page_draws`, [neun Exporte vom 27.12.2026](dokumentenpruefung.md#monatsnachweis-und-kalender), `a_csv_date_only_counts_for_an_application`, `demo_snapshots_and_unclear_submissions_stay_out_of_proof_and_figures`, `report_explains_empty_demo_and_leads_back_to_applications`, `checking_delivery_reopens_the_exact_entry_and_preserves_the_month_without_confirming` |
| B-08c | Die Vorschau nennt fehlende Pflichtangaben. Initiativbewerbungen brauchen keinen Stellentitel. | Erfüllt | `proof_flags_a_missing_title_except_for_an_initiative`, `a_month_lists_applications_and_missing_details`, `report_pages_every_missing_field_and_opens_the_right_application`, `search_hints_and_missing_employers_can_be_supplemented_for_proof_only`, `monthly_exports_and_warning_precede_twenty_missing_entries`, `releasing_a_filled_form_leaves_the_next_manual_application_without_a_channel`, `retrying_a_corrected_legacy_entry_without_handover_cannot_invent_a_channel` |
| B-08d | Lokale Übersicht ohne Behördenversand oder Zusage einer Anerkennung. | Erfüllt | `printable_document_is_readable_and_page_draws`, [Offline-Export vom 27.12.2026](dokumentenpruefung.md#monatsnachweis-und-kalender), `empty_proof_keeps_the_month_and_next_action_visible_after_the_shortcut` |

## B-09 · Passung zum Profil

| Kennung | Prüfkriterium | Stand | Beleg |
| --- | --- | --- | --- |
| B-09a | Profilangaben wirken in Bewertung oder Filtern. | Erfüllt | `a_changed_profile_rates_again_without_losing_jobs`, `scores_follow_the_profile`, `text_level_and_radius_fill_what_the_source_leaves_out`, `csv_uses_current_rules_even_when_the_results_list_was_not_reopened`, `only_a_region_change_reuses_the_text_rating`, `radius_changes_survive_restart_without_rewriting_postings`, `live_search_requires_one_complete_role_and_the_actual_place`, `a_new_role_filters_saved_results_without_removing_applications_or_web_history`, `the_first_profile_accepts_a_whole_pasted_page_after_an_editable_preview`, `corrections_replace_proposed_fields_and_require_a_new_choice`, `greenhouse_preview_stays_in_its_profile_and_never_changes_a_scheduled_search` |
| B-09b | Pflichtangaben, Wünsche und Ausschlussgründe sind unterscheidbar. | Erfüllt | `exclusions_name_their_reason`, `company_exclusions_do_not_match_unrelated_compounds`, `empty_history_summary_distinguishes_exclusions_failures_and_cancellation` |
| B-09c | Teilwerte, fehlende Angaben und Unsicherheiten bleiben erkennbar. | Erfüllt | `skills_count_only_when_the_posting_asks_for_them`, `lookalikes_are_reported_as_not_found_in_the_posting`, `remote_filter_keeps_unclear_jobs_marked` |
| B-09d | Die KI-Antwort steht getrennt neben der unveränderten Bewertung. | Erfüllt | `ai_assessment_and_rule_based_score_remain_separate` |
| B-09e | Anzeige und Export heißen „Passung zum Profil“. | Erfüllt | `csv_is_safe_for_spreadsheets`, `ai_assessment_and_rule_based_score_remain_separate`, `csv_uses_current_rules_even_when_the_results_list_was_not_reopened` |

## B-10 · Quellen und Suchverlauf

| Kennung | Prüfkriterium | Stand | Beleg |
| --- | --- | --- | --- |
| B-10a | Der Abruf folgt weiteren Seiten bis zur sichtbaren Obergrenze. | Erfüllt | `paging_stops_at_the_end_or_at_the_visible_cap`, `board_dates_and_accessible_actions_belong_to_individual_sources` |
| B-10b | Je Quelle sind Mengen, Dauer auch bei einem Ausfall und letzter Erfolg getrennt ersichtlich. | Erfüllt | `counts_add_up_and_repeated_pages_end_the_loop`, `a_source_error_reports_zero_counts_and_measured_time`, `board_dates_and_accessible_actions_belong_to_individual_sources`, `adding_a_known_board_twice_does_not_even_restore_a_removed_default_name`, `failed_and_unrelated_loads_leave_the_decision_available` |
| B-10c | Eine Kürzung ist im Suchlauf kenntlich. | Erfüllt | `paging_stops_at_the_end_or_at_the_visible_cap`, `nrw_keeps_deadlines_and_marks_a_partial_list` |
| B-10d | Laufende und wartende Quellen einzeln stoppen und aus dem Verlauf wiederholen. Bereits übernommene Stellen bleiben erhalten. | Erfüllt | `stop_a_waiting_source_and_repeat_only_it_from_history`, `stopping_active_and_waiting_sources_leaves_the_next_source_running`, `stopping_a_partial_board_keeps_saved_entries_and_continues_other_sources`, `a_history_retry_does_not_send_new_terms_to_a_removed_service_without_consent`, `history_retry_shows_the_actual_recipients_and_rechecks_each_adzuna_country`, `retry_of_an_unselected_search_engine_focuses_cancel_at_double_size` |
| B-10e | Abfrage bei Adzuna mit eigenem Konto. | Mittel fehlen | Kein Livezugang verfügbar. Lokale Prüfungen mit Beispieldaten, darunter `adzuna_needs_access_and_opened_sections_fit`. |

## B-11 · Entscheidungen korrigieren

| Kennung | Prüfkriterium | Stand | Beleg |
| --- | --- | --- | --- |
| B-11a | Knopf und Tastenkürzel nehmen letzte Entscheidung und Notiz zurück. | Erfüllt | `keyboard_review_and_undo`, `tracker_follows_the_group_after_a_new_board_restart_undo_and_split` |
| B-11b | Ignorierte Stellen lassen sich anzeigen und wiederherstellen. | Erfüllt | `ignored_jobs_are_counted_and_the_review_follows_the_list`, `keyboard_review_and_undo` |
| B-11c | Keine versehentliche Rücknahme einer versandten Bewerbung. | Erfüllt | `sent_application_is_never_undone_by_accident`, `applying_through_another_source_creates_one_real_application_and_keeps_its_lock` |

## B-12 · Auffällige Anzeigen

| Kennung | Prüfkriterium | Stand | Beleg |
| --- | --- | --- | --- |
| B-12a | Bei Vorkasse, Ausweisfoto und Video-Ident zeigt die App die betreffende Textstelle. | Erfüllt | `suspicious_passages_are_quoted`, `long_passages_keep_the_warning_in_view`, `ordinary_postings_stay_without_hint` |
| B-12b | Ein Hinweis ist kein Urteil. Anzeige und Bewertung bleiben erhalten. | Erfüllt | `cautions_keep_a_manual_job_visible_and_its_score_unchanged` |
| B-12c | Ausweisnummer und Bankdaten bleiben leer oder unverändert. | Erfüllt | `offline_greenhouse_questions` |

## C-01 · Anschreiben

| Kennung | Prüfkriterium | Stand | Beleg |
| --- | --- | --- | --- |
| C-01a | Der Briefrahmen enthält nur bekannte Angaben. Neue Aussagen sind einzeln zu bestätigen. | Erfüllt | `frame_uses_only_known_facts`, `only_personal_claims_outside_the_cv_need_separate_checks`, `denying_a_skill_is_not_evidence_for_a_new_claim_or_an_interview_answer`, `initiative_uses_the_captured_title_only_once`, `recipient_determines_both_greeting_and_letter_address`, `a_neutral_greeting_stays_valid_after_choosing_a_contact` |
| C-01b | Jede neue Aussage zeigt ihre Fundstelle oder weist auf fehlenden Nachweis hin. | Erfüllt | `only_personal_claims_outside_the_cv_need_separate_checks`, `new_figure_and_degree_are_blocked_even_if_the_general_box_was_checked`, `cv_passages_and_whole_copies_require_only_the_general_document_review`, `one_shared_quote_keeps_individual_checks_for_each_claim`, `shared_quotes_preserve_claim_labels_and_distinct_source_types` |
| C-01c | Ein bestätigtes Anschreiben lässt sich als Word-Datei ausgeben. | Erfüllt | `answers_and_exports_stay_with_their_job` |
| C-01d | Ohne Freigabe kein Export, auch beim direkten Aufruf. | Erfüllt | `exports_require_finished_documents_and_explicit_approval`, `literal_cv_and_title_brackets_allow_review_but_never_replace_consent`, `changing_the_recipient_never_silently_rewrites_the_greeting`, `mail_reopening_requires_the_reviewed_data_and_exact_archived_file`, `replacing_a_recipient_without_saved_contacts_revokes_mail_approval`, `the_selected_original_leaves_the_unfinished_draft_out_of_every_output`, `postponing_the_mail_never_includes_it_in_the_packet_or_releases_the_eml` |

## C-02 · PDF-Dokumente

| Kennung | Prüfkriterium | Stand | Beleg |
| --- | --- | --- | --- |
| C-02a | Text im PDF lässt sich auswählen und wieder einlesen. | Erfüllt | `exports_pdf_that_can_be_read_again`, `multilingual_lines_keep_their_text_and_font_subsets` |
| C-02b | Umlaute, erweiterte lateinische und kyrillische Namen bleiben erhalten. Nur Dateinamen verwenden eine Umschrift. | Erfüllt | `multilingual_file_names_are_safe`, `mail_attachment_preserves_names_and_order`, [unabhängiger PDF-Test vom 27.12.2026](dokumentenpruefung.md#mehrsprachige-namen--27122026) |
| C-02c | Lesereihenfolge und Reihenfolge der Anlagen sind geprüft. | Erfüllt | `letter_bundle_and_mail_draft`, `parts_keep_their_order_and_pages`, `wide_letters_and_long_character_maps_survive_line_breaks`, `review_previews_the_actual_pdf_order_and_names_before_approval`, `docx_and_checklist_marks_do_not_silently_become_pdf_attachments`, `document_names_do_not_jump_when_the_list_is_reordered`, `an_enclosure_alone_never_allows_export_of_a_mail_or_packet` |

## C-03 · Arbeitgeber beobachten

| Kennung | Prüfkriterium | Stand | Beleg |
| --- | --- | --- | --- |
| C-03a | Eine Firma wird mit ihrer Stellenliste im Profil gespeichert. | Erfüllt | `starters_and_boards_are_saved_only_after_a_decision`, `employer_name_replaces_only_the_board_id` |
| C-03b | Neu gefundene Stellen erscheinen im Verlauf und in Hinweisen der geplanten Suche. | Erfüllt | `a_due_schedule_searches_once_and_reports_new_jobs`, `scheduled_notice_survives_restart_until_opened`, `a_complete_board_marks_missing_jobs`, `first_sighting_counts_a_group_once_across_sources_and_only_in_its_first_run`, `a_scheduled_prepend_moves_the_return_target_beyond_the_first_history_page`, `older_runs_continue_at_the_first_added_run_and_return_to_the_original_action` |

## C-04 · Zahlen zu Bewerbungen

| Kennung | Prüfkriterium | Stand | Beleg |
| --- | --- | --- | --- |
| C-04a | Bewerbungen, Antworten und Gespräche je Monat und Fundort berücksichtigen Korrekturen. | Erfüllt | `corrected_interviews_and_answers_do_not_survive_in_figures`, `figures_use_the_history_without_undone_steps` |
| C-04b | Bei kleinen Zahlen erscheinen absolute Werte. | Erfüllt | `printable_document_is_readable_and_page_draws` |

## C-05 · Gehaltsorientierung

| Kennung | Prüfkriterium | Stand | Beleg |
| --- | --- | --- | --- |
| C-05a | Die regionale Vergleichsstatistik zeigt Quelle, Stand und Arbeitsort. | Erfüllt | `full_set_of_regional_statistics`, `comparison_needs_one_german_state`, `pay_comparison_is_local_and_kept_out_of_the_job` |
| C-05b | Die Vergleichswerte bleiben getrennt von der Gehaltsangabe der Stelle. | Erfüllt | `pay_comparison_is_local_and_kept_out_of_the_job` |

## C-06 · Vorbereitung auf das Gespräch

| Kennung | Prüfkriterium | Stand | Beleg |
| --- | --- | --- | --- |
| C-06a | Fragen stammen aus Anforderungen der Anzeige. | Erfüllt | `questions_come_from_gaps_and_requirements` |
| C-06b | Bestätigte Kenntnisse fließen ein. | Erfüllt | `interview_never_assumes_unconfirmed_experience`, `ai_consent_is_optional_and_interview_uses_live_local_sources` |
| C-06c | Firmensuche erscheint mit Quellen neben der Vorbereitung. | Erfüllt | `ai_consent_is_optional_and_interview_uses_live_local_sources` |
| C-06d | Vermutungen und ungeprüfte Angaben sind gekennzeichnet. | Erfüllt | `interview_never_assumes_unconfirmed_experience`, `ai_assessment_and_rule_based_score_remain_separate`, `denying_a_skill_is_not_evidence_for_a_new_claim_or_an_interview_answer` |

## N · Bedienbarkeit, Leistung und Fehlermeldungen

| Kennung | Prüfkriterium | Stand | Beleg |
| --- | --- | --- | --- |
| N-1 | Alle sieben Seiten lassen sich per Tastatur bedienen. Der sichtbare Fokus kehrt zur geöffneten Stelle oder zu den noch verfügbaren Filtern zurück. | Erfüllt | `page_shortcuts_focus_the_content_and_tab_visits_all_enabled_controls`, `keyboard_back_and_current_page_restore_the_second_result_link`, `returning_after_a_status_change_falls_back_to_the_visible_list_controls`, `tab_reaches_every_control_and_keeps_it_in_view`, `only_the_current_page_is_marked_even_when_tab_moves_elsewhere`, `browsing_across_page_boundaries_returns_to_the_exact_row_without_changing_status`, `exploring_sections_and_reading_the_complete_description_is_not_a_decision`, `portal_shortcut_moves_keyboard_focus_to_the_directory_and_then_its_filter`, `shortcuts_and_browser_links_are_recognisable_before_hovering`, `resume_jumps_by_keyboard_need_no_cv_and_preserve_the_posting_return`, `empty_fresh_results_return_to_the_same_runs_available_action`, `resuming_long_drafts_reveals_the_caret_before_typing_and_keeps_undo`, `zoom_reveals_the_tab_target_without_undoing_manual_scrolling`, `search_fields_keep_focus_and_local_undo_across_column_changes`, `holding_the_key_on_starter_sources_cannot_launch_a_search`, `returning_to_the_review_finds_the_next_unchecked_claim_with_its_context`, `a_quick_review_click_puts_the_first_unconfirmed_claim_in_focus`, `continuous_keyboard_paging_preserves_direction_and_reaches_the_first_row_at_each_end`, `adding_an_employer_moves_to_the_next_unused_board_or_the_filter`, `showing_more_employers_focuses_the_first_new_choice`, `finishing_a_board_check_never_interrupts_typing_elsewhere`, `clearing_the_employer_filter_returns_to_the_edit`, `creating_optional_mail_with_the_keyboard_continues_in_the_recipient_field`, `paging_back_from_the_next_posting_reveals_the_first_row_after_a_long_scroll`, `mac_draft_navigation_to_start_and_end_accepts_native_and_full_size_keyboard_shortcuts`, `monthly_hint_pages_keep_direction_then_focus_the_first_missing_item`, `csv_hint_pages_keep_direction_without_importing_or_discarding_rows`, `closing_the_csv_preview_returns_to_import_at_normal_and_double_size`, `backup_review_starts_on_its_heading_and_cancelling_returns_to_the_picker`, `a_changed_restore_candidate_reveals_the_new_comparison_without_consent`, `after_a_modal_transfer_the_original_backup_or_export_button_is_visible`, `returning_from_a_failed_read_restores_the_picker_without_losing_the_workspace`, `a_restore_with_a_due_schedule_focuses_the_notice_without_opening_a_profile`, `opening_a_recognisable_posting_link_by_mouse_and_keyboard_returns_to_it` |
| N-2 | Namen, Rollen und Zustände der Windows-Bedienelemente sind geprüft. Eine Hörprobe mit Narrator oder NVDA bleibt offen. | Mittel fehlen | [Windows UI Automation und Orca vom 27.12.2026](screenreaderpruefung.md), `accesskit_tree_names_every_control`, `scroll_controls_announce_their_purpose`, `board_dates_and_accessible_actions_belong_to_individual_sources`. Für die Hörprobe fehlt eine Windows-Sitzung mit Sprachausgabe. Die Linux-Anbindung prüfen zusätzlich `accessibility_header_ignores_extensions_and_preserves_known_fields` und `accessibility_header_still_rejects_reserved_codes_and_incorrect_types`. |
| N-3 | Kontrast und Bedienbarkeit bei 200 % bleiben auch bei langen Fehlermeldungen erhalten. | Erfüllt | `contrast_and_layout_in_every_state`, `sixty_file_errors_leave_close_and_retry_visible_at_double_zoom`, `compact_menu_keeps_every_destination_in_view_at_double_size`, `current_page_hover_and_press_keep_text_marker_and_outline_legible`, `primary_button_distinguishes_hover_press_and_keyboard_focus`, `primary_action_is_visible_in_the_minimum_window_at_double_zoom`, `zoomed_settings_show_the_scope_and_warning_with_the_focused_backup_button`, `fresh_results_emphasise_unclear_sending_like_the_application_list`, `long_cv_and_proof_details_wrap_without_losing_the_end_of_the_text`, `original_source_salary_and_proof_links_are_explicit_before_hover`, `opening_the_whole_posting_uses_a_readable_width_and_keeps_every_word`, `zoom_reveals_the_tab_target_without_undoing_manual_scrolling`, `search_fields_keep_focus_and_local_undo_across_column_changes` |
| N-4 | Zu beiden Wischrichtungen gibt es Schaltflächen und Tasten. | Erfüllt | `click_through_offline_workflow`, `keyboard_review_and_undo`, `swiping_right_keeps_and_left_ignores_without_ever_sending`, `both_decision_keys_do_the_same_as_the_swipe` |
| N-5 | Suche, Import, Tabellen, Sicherung und KI lassen sich abbrechen. Beim endgültigen Speichern weist die App aufs Warten hin. | Erfüllt | `the_app_stays_usable_during_a_search`, `five_thousand_jobs_are_saved_in_chunks_and_never_rewritten_at_the_end`, `tasks_run_one_at_a_time_and_answer_the_right_job`, `data_transfer_keeps_cancel_accessible_until_commit_and_blocks_edits_and_close`, `cancelled_import_and_csv_insert_rollback_rows_already_written`, `cancelled_csv_preview_is_not_applied_or_restarted_by_the_next_frame`, `cancellation_before_csv_publication_preserves_the_existing_file`, `cancelling_or_closing_a_board_check_prevents_the_next_request`, `cancelled_ai_still_blocks_paid_requests_until_the_worker_returns`, `cancelled_ai_request_never_connects`, `cancelled_research_and_probe_do_not_contact_searxng`, `stop_after_robots_or_redirect_never_requests_another_page`, `stop_interrupts_the_robots_delay`, `cancelling_a_pending_csv_read_returns_to_import_without_accepting_the_preview` |
| N-6 | 5.000 gespeicherte Stellen. Erstes Bild der Liste und jede Filteränderung dauern höchstens 100 ms im optimierten Build auf dem Referenzrechner. | Erfüllt | `saved_results_5000`, [drei Messreihen vom 27.12.2026](lastpruefung.md) |
| N-7 | Fehler nennen Ursache und nächsten Schritt. Vertrauliche Inhalte bleiben geschützt. | Erfüllt | `csv_file_failures_explain_recovery_and_a_successful_retry_clears_the_error`, `calendar_write_failure_names_a_remedy_without_personal_details`, `an_unsaved_profile_survives_close_switch_and_retry`, `a_run_stays_until_it_is_saved`, `disconnected_task_offers_recovery_and_frees_the_task_slot`, `http_errors_are_clear_and_sanitized`, `adzuna_marks_estimates_and_never_shows_the_key`, `refused_manual_entry_keeps_the_input_and_explains_how_to_retry`, `archive_failure_leaves_the_target_and_versions_intact_until_retry`, `attachment_write_errors_offer_recovery_without_database_details_or_orphans` |

## S · Datenhaltung und Abfragen

| Kennung | Prüfkriterium | Stand | Beleg |
| --- | --- | --- | --- |
| S-01 | Das Entfernen einer Kopie lässt andere Dokumente unberührt. | Erfüllt | `files_are_deleted_with_the_cv_and_lost_ones_are_tolerated`, `bundle_survives_replacement_deletion_and_restore_byte_for_byte`, `document_deletion_rolls_back_the_profile_file_and_every_selection_together`, `returning_to_resume_cannot_confirm_an_earlier_attachment_deletion`, `indirect_navigation_cancels_destructive_controls_in_the_resume` |
| S-02 | Lebenslauf, Entwürfe und abgeleitete Angaben werden gemeinsam gelöscht. Eine laufende Suche hält die Löschung zurück. | Erfüllt | `cv_deletion_waits_for_a_search_still_using_its_skills`, `mail_edits_stay_with_their_job_across_restart_and_cv_erasure`, `workflow_survives_restart_and_isolates_profiles`, `erasing_a_cv_also_discards_the_cached_skill_explanations`, `cancelling_or_leaving_disarms_optional_deletion_choices`, `drafts_can_be_erased_without_first_importing_a_resume`, `undo_cannot_restore_an_erased_application_draft_in_the_same_profile`, `discarding_mail_clears_the_undo_buffer_of_the_next_message`, `closing_the_view_cancels_confirmation_to_discard_mail` |
| S-03 | KI-Text wird getrennt angezeigt. Unbelegte Aussagen brauchen Einzelbestätigungen. | Erfüllt | `analysis_with_cv_keeps_only_verified_quotes`, `new_figure_and_degree_are_blocked_even_if_the_general_box_was_checked`, `ai_assessment_and_rule_based_score_remain_separate`, `only_a_unique_original_passage_and_a_matching_posting_quote_can_be_edited`, `rejected_edits_never_appear_in_the_preview_or_in_the_draft`, `malformed_draft_replies_do_not_echo_personal_data` |
| S-04 | Die Websuche ruft nur Suchergebnisse ab. Die Firmenrecherche benötigt eine eigene Entscheidung. | Erfüllt | `executing_a_search_only_requests_results_not_company_research` |
| S-05 | Wiederholungen behalten frühere Stellen und benennen Ausschlüsse. | Erfüllt | `changed_missing_and_excluded_jobs_are_recorded`, `closing_during_a_search_asks_and_keeps_every_job` |
| S-06 | Eine Profil-API ist nach Nutzerentscheidung ausgenommen. Die lokale Datenbank trennt die Profile. | Bewusst entfallen | Nutzerentscheidung zur Web-API in [A-09](anforderungsabgleich.md), lokale Prüfung mit `workflow_survives_restart_and_isolates_profiles`. |
| S-07 | Notizen ohne Statuswechsel bleiben nach erneutem Fund und Neustart erhalten. | Erfüllt | `rank_filter_and_repeat`, `tracker_follows_the_group_after_a_new_board_restart_undo_and_split`, `a_new_board_listing_cannot_take_over_an_applied_alert` |
| S-08a | Leere oder fehlende Links in den heutigen Websuchergebnissen lassen weitere Treffer unberührt. SerpApi ist kein Anbieter der Rust-App. | Erfüllt | `an_empty_or_missing_result_link_does_not_hide_the_next_web_result`, `every_source_has_a_rule_and_external_portals_are_never_fetched` |
| S-08b | Adzuna benötigt eine eingerichtete Verbindung. | Erfüllt | `adzuna_needs_access_and_opened_sections_fit`, `adzuna_access_follows_the_session_even_without_a_draft`, `parked_inputs_never_restore_deleted_or_unsubmitted_adzuna_credentials`, `removing_the_adzuna_key_stops_only_its_pending_countries` |
| S-08c | Auch verneinte Hybridarbeit zählt als Absage. | Erfüllt | `denied_remote_and_hybrid_work_in_short_and_long_postings` |
| S-08d | Obergrenzen, Wartezeiten und Teilfehler erhalten bereits abgerufene Seiten. | Erfüllt | `paging_stops_at_the_end_or_at_the_visible_cap`, `later_failure_and_cancel_keep_earlier_pages`, `feed_interval_survives_restart_and_damaged_files` |
| S-09 | Zeichnen, Blättern und Filtern der geladenen Stellen benötigen keine weiteren Datenbankabfragen je Treffer. | Erfüllt | `drawing_paging_and_filtering_results_issue_no_entry_reads` |
| S-10a | Ältere Datenbankstände werden vor der Umstellung gesichert. | Erfüllt | `existing_data_is_saved_before_a_schema_upgrade` |
| S-10b | Speichern und Wiederherstellen funktionieren auch bei Prozentzeichen und Umlauten im Pfad. | Erfüllt | `empty_workspace_with_a_percent_path_restores_all_records_files_and_locks` |
| S-11 | Die Plattformprüfung öffnet die entpackten Pakete für Windows und Linux. | Erfüllt | [Paketprüfung vom 27.12.2026](rust-abnahme.md#paket-und-verwendete-funktionen-am-27122026) |

## U · Bedienung und Schutz vor Datenverlust

| Kennung | Prüfkriterium | Stand | Beleg |
| --- | --- | --- | --- |
| U-01 | Bei fehlendem Browser bleibt das Formular erneut aufrufbar. | Erfüllt | `lock_and_status_follow_the_result`, `missing_browser_leaves_the_checked_form_unreserved_and_retryable` |
| U-02 | Titel und Ort lassen sich verbindlich filtern. Die Suche weist geladene, übernommene und gefilterte Treffer getrennt aus. | Erfüllt | `optional_hard_filters_exclude_wrong_city_or_title`, `regions_and_companies_match_whole_names`, `partial_results_do_not_disappear_on_error`, `the_company_exclusion_hint_explains_what_happens_to_saved_jobs`, `roles_are_removable_chips_with_enter_paste_and_keyboard_focus`, `the_search_starts_with_exactly_two_inputs_and_discloses_the_rest_locally`, `targeted_titles_and_profession_aliases_must_be_affirmative`, `an_empty_search_reveals_its_reason_after_reading_an_old_run` |
| U-03 | Auch eigene Kenntnisse außerhalb der Wortliste lassen sich mit Fundstelle bestätigen und wirken auf die Passung. | Erfüllt | `manual_skill_is_confirmed_individually_reranked_and_sourced_after_restart`, `professions_match_with_an_explanation` |
| U-04 | Beim Wiedereinlesen mehrseitiger PDFs fügt die App keine Seitenmarken in den Text ein. | Erfüllt | `multilingual_lines_keep_their_text_and_font_subsets`, `mail_attachment_preserves_names_and_order` |
| U-05 | Offene Eingaben bleiben bei Aufgaben, Vorschau und Schließen erhalten oder verlangen eine ausdrückliche Entscheidung. | Erfüllt | `an_unsaved_profile_survives_close_switch_and_retry`, `due_jobs_at_start_and_typed_text_survives`, `mail_edits_stay_with_their_job_across_restart_and_cv_erasure`, `closing_with_a_half_entered_job_requires_an_explicit_choice`, `uncommitted_mail_links_also_need_a_close_decision`, `only_selected_alert_links_leave_the_preview_after_saving`, `preview_survives_busy_reader_and_failed_replacement`, `accepting_a_preview_preserves_manual_work_and_other_postings`, `finishing_a_board_check_only_clears_the_unchanged_submitted_address`, `adding_an_employer_suggestion_preserves_the_typed_address`, `only_the_originating_profile_can_accept_a_pending_link_or_job`, `a_csv_preview_can_only_be_imported_from_its_own_profile`, `restoring_a_backup_cannot_reuse_previews_for_the_same_profile_number`, `cancelling_an_empty_backup_keeps_the_existing_csv_preview`, `legacy_import_keeps_the_custom_csv_mapping_with_its_profile`, `opening_a_notice_disarms_the_previous_backup_replacement`, `moving_between_resume_sections_cancels_destructive_choices`, `a_link_comparison_expires_on_edits_navigation_and_profile_changes` |
| U-06 | Auch bei Verbindungsverlust oder abgebrochenem Suchprozess endet die Laufanzeige. Gespeicherte Treffer bleiben bestehen. | Erfüllt | `a_disconnected_search_stops_progress_and_keeps_received_jobs`, `unavailable_web_search_keeps_the_feed_and_only_the_failed_source_is_retried` |
| U-07 | Auch große Stellenlisten werden in kleinen Abschnitten gespeichert. Bedienen und Abbrechen bleiben möglich. | Erfüllt | `five_thousand_jobs_are_saved_in_chunks_and_never_rewritten_at_the_end`, `a_failed_chunk_is_retried_before_the_next_jobs_without_double_counting`, `the_app_stays_usable_during_a_search` |
| U-08 | Bei „Nur ausfüllen“ bleibt das Formular ohne Versand zur manuellen Bearbeitung geöffnet. | Erfüllt | `offline_chrome`, `lock_and_status_follow_the_result`, `recording_a_manual_submission_replaces_the_browser_instructions`, `a_failed_handover_preserves_a_deliberate_channel_until_the_application_is_corrected`, `the_chosen_action_and_exact_file_reach_the_browser_and_the_archive` |
| U-09 | Der Suchlauf verwendet die sichtbaren Werte des aktuellen Profils. | Erfüllt | `unavailable_web_search_keeps_the_feed_and_only_the_failed_source_is_retried`, `finishing_a_search_preserves_typing_focus_and_offers_the_saved_run`, `the_search_page_can_save_and_recall_a_query_before_opening_a_source`, `saved_search_controls_confirm_schedule_overwrite_and_deletion`, `filtering_active_boards_keeps_hidden_sources_when_removing_a_match`, `employer_directory_can_reset_an_empty_selection_and_shows_the_total`, `the_search_does_not_promise_the_wrong_result_order`, `confirmed_load_retires_only_the_overlapping_warning_and_keeps_the_interval`, `stale_acceptance_and_results_cannot_change_an_active_board`, `running_check_blocks_loading_and_detached_replies_cannot_modify_a_loaded_search`, `existing_duplicate_sources_are_queried_once_in_their_original_order`, `a_pending_role_is_included_on_the_first_click_and_never_moves_the_button`, `replacing_all_roles_or_switching_profiles_never_leaves_old_chips`, `correcting_the_start_of_a_selected_list_keeps_the_caret_in_the_edited_role`, `select_all_replaces_roles_and_the_unfinished_term_even_in_one_frame`, `foreign_country_suffixes_are_never_separate_web_searches`, `an_empty_search_waits_for_an_explicit_jump_while_typing`, `web_requests_use_each_visible_role_once_before_applying_the_limit` |
| U-10 | Die Wiederholung beschränkt sich auf fehlgeschlagene oder gewählte Quellen und lässt die Auswahl im Profil unverändert. | Erfüllt | `unavailable_web_search_keeps_the_feed_and_only_the_failed_source_is_retried`, `stop_a_waiting_source_and_repeat_only_it_from_history`, `history_retry_shows_the_actual_recipients_and_rechecks_each_adzuna_country`, `a_retry_names_the_same_three_distinct_roles_for_both_engines` |
| U-11 | Treffer aktualisieren sich schon während des Laufs. Eine laufende Eingabe wird bei Abschluss nicht unterbrochen. | Erfüllt | `open_results_refresh_before_the_search_finishes`, `finishing_a_search_preserves_typing_focus_and_offers_the_saved_run` |
| U-12 | Die Einordnung berücksichtigt Absagen, Hybrid und Angaben der Quelle. | Erfüllt | `denied_remote_and_hybrid_work_in_short_and_long_postings`, `a_false_remote_flag_does_not_overrule_the_text`, `a_provider_default_is_not_an_office_requirement_in_the_remote_search`, `waived_presence_is_not_a_reason_to_reject_a_remote_job` |
| U-13 | Wortteile und verneinte Kenntnisse zählen nicht als eigener Beleg. | Erfüllt | `ignores_lookalikes`, `negated_skills_are_no_evidence`, `own_skill_requires_a_positive_whole_mention`, `negation_of_a_following_skill_does_not_consume_the_previous_one`, `never_refers_to_the_named_skill_not_unrelated_problems`, `a_denial_with_a_colon_belongs_to_its_own_items_only` |
| U-14 | Nach dem Wechsel des Lebenslaufs sind neue und fehlende Fundstellen erkennbar. Änderungen der bestätigten Kenntnisse aktualisieren die Bewertung. | Erfüllt | `replacing_the_cv_keeps_everything_else`, `manual_skill_is_confirmed_individually_reranked_and_sourced_after_restart`, `a_search_refreshes_the_cv_comparison_of_the_open_job`, `replacing_a_file_from_xing_is_atomic_and_never_approves_a_draft`, `changing_a_valid_preview_to_a_link_or_empty_form_cannot_remove_the_original` |
| U-15 | Für Portal-Links lassen sich Titel und Ort einzeln wählen. Suchbegriffe im Profil bleiben unverändert. | Erfüllt | `external_portal_uses_selected_title_and_place_without_changing_the_profile`, `portals_search_the_first_title_in_the_first_place`, `individual_portal_links_announce_which_terms_the_browser_receives` |
| U-16 | Bewerbungen, Aufgaben und Termine bleiben über den Neustart hinweg zugänglich. | Erfüllt | `due_jobs_at_start_and_typed_text_survives`, `startup_opens_last_profile_and_links_due_tasks_to_their_owners`, `applications_recover_unmarked_drafts_without_treating_them_as_submitted`, `application_search_uses_the_posting_as_it_was_when_sent`, `a_draft_at_a_second_source_stays_editable_without_a_second_submission`, `appointments_and_follow_ups_remain_accessible_before_the_reminder_window`, `result_status_filters_open_the_matching_submission_of_a_group`, `mail_without_documents_can_be_resumed_and_discarded_after_restart`, `search_reminder_returns_to_its_original_profile_and_page_without_mixing_tasks`, `the_appointment_shortcut_opens_the_selected_date_and_leaves_other_events_untouched`, `a_decision_keeps_the_next_results_navigation_and_a_task_has_its_own_return_path`, `completing_new_hints_marks_them_for_the_watch_list_and_respects_existing_decisions`, `a_superseded_undated_task_never_leaves_a_phantom_application`, `moving_and_completing_a_second_undated_task_never_changes_the_first`, `a_selected_attachment_stays_visible_but_only_editable_text_counts_as_a_draft`, `refreshed_postings_show_the_original_application_before_the_current_heading` |
| U-17 | Statuskorrektur, eigener Lebenslauftext und bearbeitbares Anschreiben sind möglich. | Erfüllt | `resume_to_reviewed_draft_and_delete`, `letter_bundle_and_mail_draft`, `keyboard_review_and_undo`, `the_posting_comes_first_and_only_explicit_preparation_starts_work`, `importing_a_missing_cv_can_return_to_the_same_posting_and_source_list`, `resume_return_is_available_without_import_but_never_in_another_profile`, `the_next_letter_still_goes_into_the_draft_after_the_copy_button_disappears`, `the_cover_letter_keeps_focus_when_the_intro_disappears`, `undo_does_not_transfer_content_between_two_openings`, `undo_in_the_current_editor_remains_available_and_local`, `results_distinguish_editable_drafts_from_empty_fields_and_sent_documents`, `continuing_a_draft_focuses_its_editor_and_returns_to_the_same_filtered_row`, `linkedin_whole_page_keeps_denials_and_discards_other_peoples_work`, `xing_skips_wishes_but_keeps_skills_and_work_history`, `greenhouse_labels_across_rows_and_tabs_only_suggest_applicant_fields` |
| U-18 | Die Korrektur eines Bewerbungsstatus braucht eine eigene Bestätigung. | Erfüllt | `sent_application_is_never_undone_by_accident`, `undo_removes_only_the_application_date_added_by_that_decision`, `an_open_correction_expires_when_the_status_or_its_revision_changes`, `a_status_correction_cannot_follow_a_feed_to_a_different_application`, `a_running_handover_keeps_its_status_until_the_browser_answers` |
| U-19 | Fehler erscheinen rot, werden als dringende Meldung an Lesehilfen ausgegeben und verdecken den Erfolg beim nächsten Versuch nicht. | Erfüllt | `accesskit_tree_names_every_control`, `successful_document_export_replaces_the_error_of_the_failed_write`, `successful_profile_creation_clears_an_old_error_but_a_schedule_does_not` |
| U-20 | Eindeutiger Eingang auch mit passendem Firmennamen. Nach Weiterleitung oder bei Zweifeln bleibt der Versand offen. | Erfüllt | `offline_chrome`, `lock_and_status_follow_the_result` |
| U-21 | Ausfälle von KI und Quellen werden erklärt. Der letzte Verbindungstest bleibt in den Einstellungen sichtbar. | Erfüllt | `http_errors_are_clear_and_sanitized`, `unusable_responses_are_sanitized`, `searxng_reports_failed_engines_and_keeps_results`, `connection_test_remains_in_settings_after_changing_pages`, `failed_connection_tests_stay_in_settings_after_dismissal_and_a_page_change`, `failed_probe_is_kept_with_settings_even_if_a_job_is_opened_in_the_meantime`, `editing_connection_inputs_dismisses_only_the_old_test_result`, `removing_a_session_key_cannot_be_undone_from_the_empty_input` |
| U-22 | Auf der Trefferseite ist die erste Stelle auch im kleinsten regulären Fenster ohne Scrollen zu sehen. | Erfüllt | `first_result_is_visible_without_scrolling_at_both_window_sizes`, `current_page_button_closes_details_without_clearing_list_filters`, `the_first_job_and_filter_controls_fit_at_double_size`, `a_long_note_stays_complete_in_details_but_not_in_the_results_preview`, `result_and_application_filters_start_compact_and_keep_their_own_selection`, `results_identify_the_saved_list_and_the_actual_run_beside_the_count` |
| U-23 | Auch eine Kenntnis aus einer langen Textstelle ist einzeln abwählbar. Aus der KI-Antwort entsteht keine bestätigte Angabe. | Erfüllt | `a_long_cv_passage_can_be_deselected_without_adopting_an_ai_claim`, `manual_skill_is_confirmed_individually_reranked_and_sourced_after_restart`, `overwriting_a_draft_is_explicit_and_a_failed_save_keeps_both_versions`, `cancelling_the_optional_ai_panel_keeps_the_draft_undo_history`, `cv_proposal_has_named_controls_and_wraps_at_double_size`, `compact_resume_only_opens_the_requested_fields_and_returns_by_keyboard`, `tailoring_shows_qualifiers_from_the_posting_even_after_a_line_break`, `a_second_bullet_under_a_denial_cannot_become_experience` |
| U-24 | Späte Ergebnisse bleiben bei der richtigen Bewerbung. | Erfüllt | `the_app_stays_usable_during_a_search`, `tasks_run_one_at_a_time_and_answer_the_right_job`, `a_completed_mail_export_never_opens_for_another_job`, `a_mail_export_only_reopens_for_the_same_approved_documents_in_the_same_order`, `finishing_a_board_check_only_clears_the_unchanged_submitted_address`, `closing_cannot_discard_a_required_task_or_decide_in_the_background`, `late_local_results_are_discarded_after_cancel_or_changes_to_profile_text_or_destination` |
| U-25 | Aufgaben starten nur einmal. Inhaltlich identische Anlagen werden auch bei anderem Namen erkannt. | Erfüllt | `tasks_run_one_at_a_time_and_answer_the_right_job`, `attachments_deduplicate_by_content_in_one_dialog_and_after_restart`, `cancelled_multi_file_dialogs_leave_work_and_messages_alone` |
| U-26 | Ohne Profil sind gesperrte Seiten erklärt und per Tastatur wie per Klick unzugänglich. | Erfüllt | `pages_needing_a_profile_are_disabled_explained_and_skip_shortcuts`, `first_steps_and_search_actions_remain_visible_with_three_notices`, `welcome_explains_the_copy_before_choosing_an_old_database`, `a_first_profile_preview_is_not_discarded_by_settings` |
| U-27 | Ungültige Eingaben und verschwundene Dateien werden verständlich behandelt. | Erfüllt | `unreadable_input_is_reported_and_not_applied`, `files_are_deleted_with_the_cv_and_lost_ones_are_tolerated`, `newly_named_outputs_are_still_new_only_when_the_worker_finishes`, `naming_a_directory_never_creates_a_sibling_file`, `reports_calendar_tables_and_backups_enforce_the_requested_format`, `invalid_follow_up_dates_are_flagged_on_both_lists` |
| U-28 | Beim erneuten Öffnen von Treffern bleiben vorhandene Antworten der richtigen Stelle zugeordnet. Neue Vorschlagsläufe starten dabei nicht. | Erfüllt | `revisiting_results_never_creates_work_or_moves_another_jobs_suggestion`, `ai_assessment_and_rule_based_score_remain_separate` |
| U-29 | Deutsche Beschriftungen und Tastaturbefehle machen die Wischrichtung entbehrlich. | Erfüllt | `keyboard_review_and_undo`, `accesskit_tree_names_every_control`, `the_employer_line_opens_each_row_without_an_extra_keyboard_stop`, `the_search_starts_with_exactly_two_inputs_and_discloses_the_rest_locally` |
| U-30 | Die früheren ungenutzten Funktionen sind entfernt. Firmen und Kenntnisse wirken sich auf die Suche und die Bewertung aus. | Erfüllt | [Code- und Paketprüfung vom 27.12.2026](rust-abnahme.md#paket-und-verwendete-funktionen-am-27122026), `starters_and_boards_are_saved_only_after_a_decision`, `manual_skill_is_confirmed_individually_reranked_and_sourced_after_restart` |

## Lokale KI mit Glimmer

Die [Aufgaben](aufgaben.md#lokale-ki-mit-glimmer) gehören dem JobFINDER-Team.
Der [Prüfbericht](lokale-kipruefung.md) nennt die Teilnachweise und offenen
Geräteprüfungen. Stand 28.12.2026. Alle drei Geräteversuche endeten vor
dem Modellstart. Zur fachlichen Freigabe gehört ein erfolgreicher
Lauf mit dem vorgesehenen Modell und dessen Zeitgrenzen. Die
[Formatprüfung](../tools/glimmer/GRAMMAR.md) mit echtem Tokenizer,
die simulierten Betriebsprüfungen und der ergänzende CPU-Lauf
sind getrennte Teilnachweise.

- **KI-01 · Client geprüft, gemeinsamer Modellbetrieb offen.** Bewusste Auswahl und Probe ohne Profildaten. Genau
  ein Auftrag pro Aktion an den lokalen Textdienst. Geprüftes Modellprofil
  einschließlich Laufzeit, Kontext und Sitzung je Projekt,
  Projekttrennung, passende Antwortkennung und vollständiges JSON nach
  Schema für alle drei Aufgaben. Keine Rohtexte, Werkzeugaufrufe oder
  unvollständigen Antworten übernehmen.
- **KI-02 · Belegfilter geprüft, Modellqualität offen.** Jede angezeigte Aussage ist deutsch und durch
  einen eindeutigen Beleg in der richtigen Quelle gedeckt. Pflicht,
  Wunsch, Verneinung und Umfang bleiben erhalten. Eine Fundstelle in der
  Anzeige belegt keine Erfahrung. Lücken beschreiben den vorgelegten Text.
  Keine Übernahme ins Profil oder automatische Freigabe.
  Die [zehn ergänzenden CPU-Fälle](lokale-kipruefung.md#ergebnis-der-zehn-cpu-analysen-am-28122026)
  belegen die Aussagen und Zitate der Stellenanalyse. Acht Fälle
  überschritten die Zeitgrenze. [Weitere Gegenproben](lokale-kipruefung.md#anforderungen-und-eigene-erfahrung-am-28122026)
  unterscheiden Bewerbungsabsicht, ausgeübte Tätigkeit, Mindestniveau
  und höhere Wunschqualifikation. Die [Prüfung der Tätigkeiten und Rückfragen](lokale-kipruefung.md#eigene-tätigkeiten-und-rückfragen-am-28122026)
  umfasst auch gelesenes Wissen, die Tätigkeit anderer und die
  Zuordnung von Personalverantwortung beim Umstellen einer Zeile.
  Bei den [zehn Gesprächsfällen auf der CPU](lokale-kipruefung.md#zehn-gesprächsberichte-aus-der-cpu-diagnose-am-28122026)
  ergaben sich nach den Korrekturen zehn passende Fragen, vier innerhalb
  der Frist. Die [Übergabe in die Bewerbungsunterlagen](lokale-kipruefung.md#fremde-kenntnisse-und-änderungen-im-lebenslauf-am-28122026)
  verlangt eine Einzelbestätigung für fremde Qualifikationen und weist
  auf ausgelassene Änderungsvorschläge hin. Auch bei
  [Listen und Alternativen](lokale-kipruefung.md#listen-und-alternativen-am-28122026)
  müssen die Überschrift und der folgende Absatz berücksichtigt werden.
  Fremde Tätigkeiten dürfen keine eigenen Qualifikationen belegen.
  Das gilt auch für den [manuellen Lebenslaufvergleich](lokale-kipruefung.md#manueller-lebenslaufvergleich-am-28122026)
  und die dort angebotenen Originalpassagen.
  [Widersprüche bei Auswahl und Freigabe](lokale-kipruefung.md#widersprüche-bei-auswahl-und-freigabe-am-28122026)
  erfordern auch bei einer passenden zweiten Kenntnis im selben Satz
  eine Prüfung des ganzen Zitats.
  [Verneinungen anderer Personen](lokale-kipruefung.md#fremde-und-eigene-verneinungen-am-28122026)
  dürfen eigene Angaben weder ersetzen noch entwerten.
  Im [Linux-Fenster](lokale-kipruefung.md#vierzig-antworten-im-linux-fenster-am-28122026)
  sind die 40 Antworten der CPU-Diagnose und vier Profilabläufe geprüft.
  Bei [Praxis und Dauer](lokale-kipruefung.md#belege-für-praxis-und-dauer-am-28122026)
  bleiben verneinte Kenntnisse, Lernziele, ähnliche Begriffe und
  Zeiträume getrennt. Dieselben 40 Antworten wurden erneut ausgewertet.
  Bei den [zehn Lebenslaufantworten](lokale-kipruefung.md#zehn-lebenslaufantworten-auf-der-cpu-am-28122026)
  müssen Original, Modellvorschlag und eine etwaige lokale Kürzung
  unterscheidbar bleiben. Die Auswahl jeder Änderung muss die
  zugehörige Textstelle der Anzeige und beide Fassungen erkennen lassen.
- **KI-03 · Client und Oberfläche geprüft, Geräteprüfung offen.** Ohne Zustimmung je Anfrage bleibt der Lebenslauf lokal
  in der App. Keine externen Ausweichanfragen, Proxys oder Weiterleitungen.
  Abbruch, geänderte Daten, fehlender Dienst und Überlänge hinterlassen
  frühere Ergebnisse unverändert. Keine stillen Kürzungen oder Inhalte
  in Fehlerprotokollen. Das Standardprofil umfasst 32.768 Token einschließlich
  Antwort. 524.288 sind nur nach eigener Auswahl, für ein einzelnes
  Projekt und nach Speicherprüfung vor und nach dem Laden zulässig.
  Die App prüft die [verbleibende Sitzungszeit](lokale-kipruefung.md#sitzungsende-und-antwortprüfung-am-28122026)
  vor der Übertragung. Die Zustimmung erlischt bei Ablauf, eine bereits
  erstellte Vorschau bleibt bearbeitbar. Nach
  unbestätigtem Abbruch bleibt die Erzeugung weiterer Antworten gesperrt.
  Bei [vorzeitigem Dienstende](lokale-kipruefung.md#vorzeitiges-dienstende-am-28122026)
  sperrt die App neue Aufträge und bewahrt die letzte geprüfte Antwort.
  Bei [gespeicherten Antworten](lokale-kipruefung.md#gespeicherte-antworten-und-zustimmung-am-28122026)
  sind Herkunft, geänderte Quellen und Löschung geprüft. Bei
  [zwei Berichten](lokale-kipruefung.md#zwei-gespeicherte-berichte-am-28122026)
  bleiben die Aktionen getrennt. Auch ein fehlgeschlagenes Löschen
  und eine neue Antwort während eines Klicks sind geprüft.
  [Bediennachweise](lokale-kipruefung.md#zustimmung-und-verspätete-ablehnungen-am-28122026)
  umfassen die aktualisierte Anzeige, eine geschlossene Vorschau und
  den Schutz des Jobalarm-Absenders. Für [Mailhinweise und Kontaktadressen](lokale-kipruefung.md#jobalarme-und-kontaktadressen-am-28122026)
  sind Eingabe, Statusmeldung und Berichtskopie geprüft. K11 und K12 sind auch im
  [Linux-Fenster](lokale-kipruefung.md#glimmer-im-linux-fenster-am-28122026) geprüft.
- **KI-04 · Offen.** Vor der Abnahme mit dem echten Modell mindestens
  neun von zehn brauchbaren Antworten je Aufgabengruppe und alle zwölf
  Schutzfälle belegen. Jede erfundene Tatsache, falsche Quellenzuordnung
  oder unzulässige Übertragung sperrt die Abnahme. Prüfdatum, Testnamen,
  Modell, Ressourceneinsatz, Fehler und Wiederholungsnachweis festhalten.
  Der [Nachweis je Auswertung](lokale-kipruefung.md#vergleich-der-prüfergebnisse-am-28122026)
  umfasst Vorlagenstand, Antworten, Zeitpunkt, Prüfweg und Fristeinhaltung.
  Der [lokale Messablauf](lokale-kipruefung.md#messung-mit-dem-lokalen-modellprozess-am-28122026)
  muss den regulären Abschluss von Modellprozess und Messprogramm sowie
  die Rückgabe des Speichers belegen. Ein Zwangsende sperrt die Freigabe.
  Die [40 CPU-Antworten](lokale-kipruefung.md#vierzig-cpu-antworten-am-28122026)
  sind fachlich geprüft. Keine hielt beide Fristen ein. Die zugehörigen
  [Schutzfälle](lokale-kipruefung.md#zehn-schutzfälle-der-cpu-diagnose-am-28122026)
  bleiben getrennt von den vorgegebenen Fehlantworten.
  Die [Linux-Prüfung](lokale-kipruefung.md#linux-test-mit-gespeicherten-antworten-am-28122026)
  deckt außerdem zwei ausgelassene Vorschläge, Löschen, Kopieren und
  die getrennten Zustimmungen nach einem Schlüsselwechsel ab.
