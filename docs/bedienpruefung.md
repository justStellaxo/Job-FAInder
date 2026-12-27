# Suche, Profil und Lebenslauf in 0.3.0

Am 27.12.2026 wurden die folgenden Wege am [Stand `1f89100`](https://github.com/justStellaxo/Job-FAInder/tree/1f891004a1d99ec426fa881226c708b06b8b6606)
geprüft. Die Testnamen sind in der [Einzelprüfung](abnahme-kriterien.md)
den Anforderungen zugeordnet. Die [Bedienungsanleitung](rust-desktop.md)
beschreibt die Schritte zum Nachmachen.

## Welche Stellen sichtbar bleiben

| Eingabe | Beobachtung | Prüffall |
| --- | --- | --- |
| Mehrere Rollen mit Leerzeichen, Enter und Komma | Der ganze Begriff bleibt zusammen. × entfernt einen Begriff. Ein noch offener Begriff zählt beim ersten Klick mit. | `roles_are_removable_chips_with_enter_paste_and_keyboard_focus`, `a_pending_role_is_included_on_the_first_click_and_never_moves_the_button` |
| Neue Rolle und neuer Ort im bestehenden Profil | Eine vollständige Alternative und der gewählte Ort müssen passen. Frühere Bewerbungen bleiben zugänglich. | `live_search_requires_one_complete_role_and_the_actual_place`, `a_new_role_filters_saved_results_without_removing_applications_or_web_history` |
| Ort ohne Umkreis, Remote-Stelle oder unbekannter Ort | Der Ortsfilter wirkt auch auf gespeicherte Treffer. Die verbindliche Region bleibt nach einem Neustart wirksam. | `typing_a_place_scopes_new_and_old_hits_even_without_a_radius`, `a_mandatory_radius_checks_remote_and_unlocated_jobs_after_a_restart` |
| Ausländischer Ort mit gleichnamiger deutscher Stadt | Die Angabe von Land und Bundesstaat bleibt Teil des Ortes. | `full_foreign_state_names_and_postcodes_do_not_resurrect_domestic_cities` |
| Websuche mit Suchlisten, Indeed-Links und mehreren Ausschnitten | Erkannte Übersichten und Indeed-Ziele entfallen. Die App setzt keinen passenden Beruf aus getrennten Texten zusammen. | `even_individual_indeed_hits_and_wrapped_links_are_skipped`, `directories_and_search_results_are_not_individual_vacancies`, `repeated_web_results_never_assemble_a_role_from_two_snippets` |
| Leerer Suchlauf oder später geändertes Profil | Der Verlauf trennt Filter, Abbruch und Fehler. Ein Hinweis zur geplanten Suche behält die ursprüngliche Mindestpassung. | `empty_history_summary_distinguishes_exclusions_failures_and_cancellation`, `unread_notice_keeps_its_original_search_and_threshold_after_restart` |

Beim [Versuch mit SearXNG](quellenpruefung.md#einzelanzeigen-in-der-websuche-am-27122026)
blieb von zehn Suchhinweisen eine Einzelanzeige. Ein Zugriffslimit und ein
CAPTCHA begrenzten diese Stichprobe. Das Ergebnis sagt nichts über die
Vollständigkeit der Treffer aus.

## Profiltext aus der Zwischenablage

| Versuch mit erfundenem Seiteninhalt | Beobachtung | Prüffall |
| --- | --- | --- |
| Ganzes LinkedIn-Profil mit Empfehlungen | Die Vorschau lässt sich vor der ersten Speicherung ändern. Verneinungen bleiben erhalten. | `the_first_profile_accepts_a_whole_pasted_page_after_an_editable_preview`, `linkedin_whole_page_keeps_denials_and_discards_other_peoples_work` |
| XING-Text mit Berufswunsch und bisheriger Tätigkeit | Der Berufswunsch zählt nicht als Erfahrung. Bei einem Speicherfehler bleibt die bisherige Datei erhalten. | `xing_skips_wishes_but_keeps_skills_and_work_history`, `replacing_a_file_from_xing_is_atomic_and_never_approves_a_draft` |
| Greenhouse-Angaben über mehrere Zeilen | Die Vorschau bleibt beim richtigen Profil. Eine geplante Suche behält ihre Angaben. | `greenhouse_labels_across_rows_and_tabs_only_suggest_applicant_fields`, `greenhouse_preview_stays_in_its_profile_and_never_changes_a_scheduled_search` |
| Link oder geleerte Vorschau | Die bisherige Fassung bleibt erhalten. | `changing_a_valid_preview_to_a_link_or_empty_form_cannot_remove_the_original` |

Die App erhält nur eingefügten Text. Sie kann Überschriften und Listen
übernehmen. Das Erscheinungsbild der Website, Fotos und Spalten werden
nicht nachgebildet. Vor der Bestätigung sollte die Person den Text durchsehen,
weil sich die Gliederung fremder Profilseiten ändern kann.

## Vorschläge zum Anzeigentext

Die Tests mit Antworten einer lokalen Gegenstelle prüfen den Ablauf und
den Inhalt der Anfrage. Es gab keinen kostenpflichtigen Aufruf. Ob eine
echte Modellantwort stilistisch und inhaltlich passt, muss die Person für
jede Stelle selbst entscheiden.

- `tailoring_requires_its_own_click_and_a_description_even_with_prior_cv_consent`
  prüft die gesonderte Zustimmung und den benötigten Anzeigentext.
- `tailoring_uses_only_ad_and_cv_and_selected_edits_need_a_fresh_review`
  prüft die gesendeten Angaben, den übernommenen Entwurf und das Erlöschen
  früherer Freigaben. Der eigene Lebenslauf gilt weiter als bestätigt.
- `tailoring_shows_qualifiers_from_the_posting_even_after_a_line_break`
  und `a_negated_bullet_is_only_confirmed_with_its_original_denial`
  prüfen den Zusammenhang von Aussagen und Verneinungen.
- `overwriting_a_draft_is_explicit_and_a_failed_save_keeps_both_versions`
  prüft den Schutz der bisherigen Arbeit bei einem Schreibfehler.
  `a_new_ad_or_reopened_job_never_accepts_a_late_cv_proposal` verwirft
  verspätete Vorschläge nach einem Wechsel.

Die [Anleitung zur KI-Anfrage](rust-desktop.md#lebenslauf-mit-ki-anpassen)
nennt die übermittelten Daten. Bei einer echten Anfrage gehört der gesamte
Lebenslauftext einschließlich der darin enthaltenen Kontaktdaten dazu.

## Gegenprobe im Linux-Paket

Mit dem [unveränderten Archiv](https://github.com/justStellaxo/Job-FAInder/actions/runs/52174632261/job/161338671918)
wurden alle sieben Seiten unter Ubuntu 26.04.1 bei 1.024 × 697 und
bei doppelter Vergrößerung in einem Fenster mit 850 × 590 Bildpunkten
geöffnet. Die Versuche unter X11 liefen ohne Netzwerkverbindung.

1. In einem zweiten Fenster ein erfundenes Profil mit der Tastatur
   markieren, kopieren und einfügen. Vor der Bestätigung ist die Datenbank
   leer. Nach der Übernahme stimmen Name, Rolle, Ort, Kontaktdaten und
   gegliederter Text. Der [Zwischenablagetest](../packaging/linux/paste.py)
   läuft auch bei der Paketprüfung.
2. In einem anderen Testprofil „Rust Developer“, „SQL“ und „Python“
   nacheinander mit Enter abschließen und „Berlin“ eingeben. Erst
   „Python“, dann „SQL“ einzeln entfernen und die Offline-Demo starten.
   Von drei Stellen erscheint nur „Rust Developer“ in Berlin. Nach dem
   Schließen sind der Begriff, der Ort und die verbindliche Region gespeichert.
3. Den Titel öffnen und über **Bewerbung vorbereiten** zum
   Lebenslaufabgleich wechseln. Ohne Schlüssel ist keine Zustimmung
   vorausgewählt und keine kostenpflichtige Anfrage möglich. Nach dem
   Abbruch sind der ursprüngliche Text und die bisherigen Unterlagen
   unverändert. Der [Test der Schalter](../packaging/linux/availability.py)
   prüft die Angaben für Bildschirmleser und einen Klick auf die gesperrte
   Aktion. Es entstand kein Bewerbungsversuch.
4. Eine Tabelle mit 25 identischen Zeilen öffnen. Abbruch, Blättern und
   Rückkehr in der Vorschau ändern den Bestand nicht. Nach Bestätigung
   wird eine Stelle übernommen, 24 Zeilen sind als Wiederholungen erkannt.
5. In einem Bestand mit 5.000 Stellen den Textfilter „Pflegefachkraft
   Hamburg“ setzen und die App erneut öffnen. Die Liste enthält wieder
   250 Treffer, nach dem Zurücksetzen alle 5.000 Stellen. Für die
   [Laufzeiten](lastpruefung.md) dient ein getrennter Test.
