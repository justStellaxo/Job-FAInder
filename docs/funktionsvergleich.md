# Was sich beim Wechsel zu JobFINDER Desktop ändert

Prüfprotokoll vom **27.12.2026** zu **A-09.5**. Verglichen wurden die frühere Python-Version
`0267f08` und der Quellstand der Desktop-App `038ad40`.

**Der Import übernimmt nur einen Teil der alten Daten.** So lassen sich Lebensläufe weiterhin
als Word-Datei ausgeben. Alte Entwürfe bleiben aber in der früheren Datenbank. [Was der Import mitnimmt](#wechsel-mit-einer-alten-datenbank)
steht am Ende.

## So wurde geprüft

Die 19 Zeilen aus dem [Funktionsabgleich mit HEAD](anforderungsabgleich.md#funktionsabgleich-mit-head)
stehen unten in derselben Reihenfolge. Für die damaligen Einzelschritte wurden zusätzlich der
[frühere Funktionsstand](archiv/current-state.md), die [alte Anleitung](archiv/setup.md), die
[Beschreibung der alten Schnittstelle](archiv/api.md) sowie die [Hinweise zum früheren Betrieb](archiv/operations.md) herangezogen. Die heutigen Bedienwege
wurden im Programmcode und in den angegebenen Tests nachgelesen. Die benannten Tests wurden für den Desktop-Stand mit Beispieldaten ausgeführt. Es gab keinen Zugriff auf persönliche Bewerbungsdaten und keinen Versand.

- **Übernommen** bedeutet, dass es die Funktion weiterhin gibt.
- **Ersetzt** bedeutet, dass sich der Weg oder das Ergebnis geändert hat. Die Unterschiede stehen jeweils dabei.
- **Entfallen** bedeutet, dass der frühere Schritt im geprüften Stand fehlt. Nur ausdrücklich
  beschlossene Einschränkungen tragen den Zusatz **bewusst**.
- **Neu** kennzeichnet die beiden Zeilen, für die der alte Vergleich keine Funktion nennt.

## Die 19 Bereiche im Vergleich

| Nr. | Bereich aus der früheren Fassung | Ergebnis | Heutiger Weg und Beleg |
| --- | --- | --- | --- |
| 1 | Mehrere Profile und Lebensläufe | **Übernommen** sind mehrere getrennte Profile sowie TXT, Markdown (MD), DOCX und PDF mit lesbarem Text. **Ersetzt** wurde die Auswahl zwischen mehreren Lebensläufen durch einen aktiven Lebenslauf je Profil. Texterkennung für Scans (OCR) ist **bewusst entfallen**. | Unter **Einstellungen** ein Profil anlegen, unter **Lebenslauf** eine Datei wählen oder [eigenen Text einfügen](../native/ui/resume/pasted.rs). [Dateien einlesen](../native/cv.rs) und [Lebenslauf verwalten](../native/ui/resume.rs). |
| 2 | Quellen | **Übernommen** sind die acht Arbeitgeberplattformen, sechs öffentlichen Stellenlisten und der Aufruf externer Portale. Die Auswahl ist größer. | **Suche → Live-Quellen** oder **Weitere Portale im Browser öffnen**. [Anbieter und Grenzen](#suche-und-quellen). |
| 3 | Websuche | **Ersetzt** sind die direkten Zugänge zu Brave, Google Custom Search und SerpApi durch SearXNG. Webauszüge erscheinen als Suchhinweise. | **Suche → SearXNG**. Unter **Einstellungen** lässt sich für die Sitzung ein eigener lokaler Suchdienst angeben und testen. [Anbindung](../native/search.rs), `searxng_reports_failed_engines_and_keeps_results`. |
| 4 | Filter | **Übernommen** sind Text, Ort, Status, Mindestpassung und Arbeitsmodell. **Ersetzt** sind die früheren Passungsstufen durch Prozentgrenzen. „Remote oder hybrid“ fasst beide Arbeitsformen zusammen. | **Treffer → Filtern nach** durchsucht Titel, Firma, Ort und Beschreibung. **Suche → Zielregion erforderlich** ist nach der Eingabe eines Orts aktiv. Über das × lässt sich der Ortsfilter für die aktuelle Liste aussetzen. [Filter](../native/ui/filter.rs) und [Trefferliste](../native/ui/results.rs). |
| 5 | Sortierung | **Übernommen** sind die Reihenfolgen nach Passung, Titel und Firma. Neu ist die Sortierung nach Veröffentlichungsdatum. | **Treffer → Sortierung** bietet beste Passung, Neueste zuerst, Titel A–Z und Firma A–Z. Bei **Bewerbungen** kommen Wiedervorlagen zuerst. [Reihenfolge der Liste](../native/ui/results.rs), `alphabetical_orders_survive_restart_and_leave_application_reminders_first`. |
| 6 | Umkreis | **Ersetzt** wurde der reine Ortsvergleich durch Ortswahl und wahlweise Entfernungen. „Nur Ortsname“ bleibt möglich. | **Suche → Umkreis**. Die Entfernung wird lokal berechnet. Bei mehrdeutigen Orten erscheint eine Auswahl. `radius_filters_rates_and_asks_for_the_right_place`. |
| 7 | Homeoffice | **Ersetzt** wurde die überwiegend englische Erkennung. Die App unterscheidet Arbeit von zu Hause, Mischformen, Präsenz und unklare Angaben auf Deutsch und Englisch. | **Suche → Reine Präsenzstellen ausblenden**. Unklare Angaben bleiben erkennbar. [Arbeitsmodell](../native/model/mode.rs), `bilingual_work_modes`. |
| 8 | Bewertung | **Übernommen** sind Regeln und Begründungen. **Ersetzt** ist die optionale KI-Rangfolge durch eine getrennte Einschätzung je Stelle. Sie ändert weder Punkte noch Reihenfolge. | In den Stellendetails steht **Passung zum Profil** mit Teilwerten. [Bewertung](../native/model/rank.rs), `ai_assessment_and_rule_based_score_remain_separate`. |
| 9 | Dubletten | **Übernommen** ist der Vergleich von Firma, Titel, Ort und ähnlichem Text. Schreibvarianten und verschiedene Quellen können in eine Gruppe fallen. | In den Stellendetails lässt sich eine falsche Zuordnung über **Gehört nicht zusammen** trennen. [Gruppierung](../native/model/duplicates.rs), `repeats_are_linked_and_different_jobs_stay_separate`. |
| 10 | Suchauftrag und Benachrichtigung | **Neu** sind Zeitplan und Hinweise auf neue Treffer in der App. Die Suche läuft bei geöffnetem Programm im gewählten Profil. | **Einstellungen → Geplante Suche**. Abstand und Mindestpassung wählen. [Zeitplan](../native/ui/schedule.rs), `a_due_schedule_searches_once_and_reports_new_jobs`. |
| 11 | Ablaufprüfung | **Ersetzt** wurde die Prüfung einzelner Stellenlisten durch getrennte Angaben zu abgelaufenen, geschlossenen und nicht mehr gefundenen Anzeigen. | In der Stelle stehen Frist und Zustand. Nur eine vollständige Arbeitgeberliste belegt, dass eine Anzeige fehlt. [Prüfung](../native/sources/listings.rs), `board_status_requires_positive_evidence_or_a_complete_board`. |
| 12 | Tracker | **Übernommen** sind Status und Notizen pro Stelle. **Ersetzt** sind „gespeichert“ und „engere Auswahl“ durch die gemeinsame Merkliste. Die genaue Zuordnung steht im [Import](#wechsel-mit-einer-alten-datenbank). | **Bewerbungen → Stelle öffnen**. Hinzu kommen Verlauf, nächste Aufgabe, Wiedervorlage, Kontakte und Termine. `previous_notes_and_next_task_survive_restart`. |
| 13 | Eigene Stellen erfassen | **Neu** ist die Erfassung mit oder ohne Link, auch als Initiativbewerbung. | **Suche → Eigene Stelle erfassen**. Text selbst eintragen oder eine erlaubte Anzeige zur Prüfung einlesen. [Erfassung](../native/ui/details/capture.rs), `jobs_without_a_link_stay_apart`. |
| 14 | Import, Export, Sicherung | **Übernommen** sind DOCX, MD und TXT für Lebenslaufentwürfe. **Ersetzt** sind die privaten Arbeitsblätter durch die Prüfung in der App und die frühere manuelle Sicherung durch eigene Speicher- und Wiederherstellungsfunktionen. | **Stelle → Prüfen und ausgeben**, **Einstellungen → Sicherung aller Profile erstellen**, **Sicherung wiederherstellen** oder **Tabelle (CSV) importieren**. [Ausgabe](../native/ui/apply.rs) und [Datenverwaltung](../native/ui/data.rs). |
| 15 | Swipe-Karten | **Übernommen** ist Wischen nach links zum Ignorieren und rechts zum Merken. **Ersetzt** ist der frühere Kartenstapel durch die gefilterte Trefferliste. Versand per Wischgeste ist **entfallen**. | Neue Stelle öffnen. Wischen oder **Alt+I** und **Alt+M** verwenden. **Strg+Z** nimmt die letzte Entscheidung zurück. `click_through_offline_workflow`, `keyboard_review_and_undo`. |
| 16 | Lebenslaufvorschläge | **Übernommen** sind Fundstellen, Prüfung und Freigabe. **Ersetzt** sind mehrstufige KI-Änderungsvorschläge durch die Auswahl belegter Passagen und einen frei bearbeitbaren Entwurf. | **Stelle → Lebenslauf abgleichen → Belegte Passagen für den Entwurf auswählen**. Offene Aussagen sperren die Freigabe. `only_personal_claims_outside_the_cv_need_separate_checks`. |
| 17 | Bewerben | **Übernommen** sind die Freigabe je Bewerbung, der Schutz vor doppeltem Versand und „Check submission“, heute **Versand prüfen**. | **Stelle → Einzelbewerbung im sichtbaren Browser**. [Freigabe](../native/ui/assist.rs), `one_form_shows_the_target_file_and_contact_before_consent`, `lock_and_status_follow_the_result`. |
| 18 | Firmenrecherche | **Übernommen** sind Links und Textauszüge. **Ersetzt** ist die automatische Recherche durch eine Abfrage je Stelle. Eigene Listen von Standortangaben, belegten Firmenaussagen und Firmenbeziehungen sind **entfallen**. | **Stelle → Firmennamen mit SearXNG recherchieren** sucht auch nach Standorten und zeigt bis zu sechs ungeprüfte Quellen. [Recherche](../native/search.rs), `local_search_and_research_use_json_and_reject_unsafe_links`. |
| 19 | Lokale Datenhaltung | **Übernommen** sind SQLite, Nutzung ohne Konto und die Sperre gegen gleichzeitiges Öffnen desselben Arbeitsbereichs. | Die App legt die lokale, unverschlüsselte Datei `workspace.sqlite3` an. [Speicherung](../native/store.rs), `workflow_survives_restart_and_isolates_profiles`. |

## Suche und Quellen

| Frühere Teilfunktion | Ergebnis und heutiger Weg |
| --- | --- |
| Arbeitgeberplattformen | **Übernommen** sind Greenhouse, Lever, Ashby, SmartRecruiters, Personio, Recruitee, Workable und Teamtailor. Hinzu kommen softgarden, Pinpoint und ein eigener EU-Zugang für Lever. Das ergibt zehn Plattformen mit elf Zugängen. Bei fehlenden Firmenangaben erscheint der Name aus dem Verzeichnis oder eine Nachfrage. [Quellenliste](../native/sources.rs), `board_and_feed_endpoints_are_fixed`. |
| Öffentliche Stellenlisten | **Übernommen** sind Arbeitnow, Jobicy, Remote OK, Remotive, We Work Remotely und Himalayas. Weitere vier sind Nomado24, Euro Remote Talent, Remote Backend Jobs und Karriere.NRW. Begrenzungen stehen in der Suche. Der [Zwischenspeicher](../native/sources/cache.rs) bleibt nach dem Schließen erhalten. |
| 28 externe Portale | **Übernommen** ist das Öffnen im Browser. Die [heutige Auswahl](portale.md) umfasst 116 Links. Bei 20 lässt sich ein Suchbegriff mitgeben. Titel und Ort können für den Aufruf unabhängig vom gespeicherten Profil gewählt werden. Die anderen öffnen eine feste Seite. `portals_search_the_first_title_in_the_first_place`. |
| Firmenlisten prüfen, speichern und entfernen | **Übernommen** unter **Suche → Prüfen und hinzufügen**. Ausgewählte Firmen und Abrufstand stehen im **Verlauf**. Beim Entfernen der Quelle bleiben gespeicherte Treffer erhalten. [Quellenauswahl](../native/ui/search_page.rs) und [Verlauf](../native/ui/history.rs). |
| Vorab eingerichtete Karriereseiten und Beispieldaten | **Ersetzt** durch die Wahl erkannter Arbeitgeberlisten, das Einlesen einzelner erlaubter Links und **Offline-Demo starten** mit drei Beispielstellen. Die alte Serverkonfiguration wird nicht eingelesen. [Suche](../native/ui/search_page.rs) und [Beispiele](../native/model.rs). |
| Suchlauf starten, abbrechen, prüfen und teilweise wiederholen | **Übernommen** unter **Live suchen**, **Gesamte Suche abbrechen**, **Quelle abbrechen** und **Verlauf → Fehlende Quellen mit aktuellem Profil wiederholen**. Einzelne fehlgeschlagene Quellen sind separat wählbar. Jede Wiederholung ist ein eigener Lauf. Der Verlauf zeigt Treffer, Ausschlussgründe und Fehler. `partial_results_do_not_disappear_on_error`. |
| Suchprofil und Wünsche | **Übernommen** sind Titel, Orte, Firmenausschlüsse und Kenntnisse. **Ersetzt** sind Sprach- und Gehaltswünsche durch Filter. Gewünschte und bestätigte Kenntnisse zählen zusammen. Eigene Felder für bevorzugte Firmen, getrennte Kenntnisprioritäten und Gehaltsobergrenze sind **entfallen**. [Suchprofil](../native/ui/search_page.rs) und [Profilfelder](../native/model.rs). |

## Lebenslauf, Unterlagen und Bewerbung

| Frühere Teilfunktion | Ergebnis und heutiger Weg |
| --- | --- |
| Profil aus Lebenslauf erstellen, vorhandene Lebensläufe verknüpfen und wechseln | **Neu** ist [Profil einfügen](rust-desktop.md#eigenes-profil-einfügen) beim Einstieg und unter **Lebenslauf**. Eigene Texte aus LinkedIn, XING und Greenhouse lassen sich lokal prüfen und als Lebenslauf speichern. Kontakt, Suchrolle und Ort sind getrennt wählbar. Dateien lassen sich je Profil importieren, ersetzen und löschen. Es gibt keine gemeinsame Sammlung früherer Lebensläufe zur Auswahl. [Verwaltung](../native/ui/resume.rs). |
| Originale, erkannte Angaben und erneute Analyse | **Ersetzt** durch das lokale Auslesen des vorhandenen Textes und **Kenntnisse bestätigen**. Fundstellen prüfen, Kenntnisse ergänzen oder abwählen. Die erneute KI-Auswertung des ganzen Lebenslaufs mit früheren Korrekturen ist **entfallen**. Neu eingelesene PDF- und DOCX-Dateien bis 10 MB lassen sich als Original speichern. `replacing_the_cv_keeps_everything_else`. |
| Stellenabgleich, Vorschläge annehmen oder ablehnen, Abschnitte ändern | **Ersetzt** durch die Anzeige gefundener und fehlender Begriffe, die Auswahl einzelner Textstellen oder des ganzen Lebenslaufs und die Bearbeitung je Stelle. Die frühere gemeinsame Vorschlagsrunde für mehrere Stellen ist **entfallen**. [Entwurfsprüfung](../native/documents/review.rs), `resume_to_reviewed_draft_and_delete`. |
| Freigabe und Belegprüfung | **Übernommen** mit der [Entscheidung vom 26.12.2026](anforderungsabgleich.md#a-06-lebenslauffakten-wirklich-bestätigen-lassen). Für Unterlagen gilt der eigene Lebenslauftext als bestätigt. Neue persönliche Angaben ohne Beleg müssen einzeln geprüft werden. Die Anzeige belegt nur Firma, Titel und Ansprechperson. Die abschließende Freigabe je Stelle bleibt nötig. |
| Arbeitsnotizen und Ausgaben | **Ersetzt** durch Prüfhilfen in der App. Markdown und Text enthalten den Entwurf ohne das frühere private Arbeitsblatt. Die App kann außerdem PDF, Anschreiben, Bewerbungsmappe und Mailentwurf ausgeben. Neue Ausgaben bleiben mit dem genauen Dateiinhalt bei der Stelle abrufbar. Ältere Fassungen können nur den Text enthalten. `letter_bundle_and_mail_draft`, `bundle_survives_replacement_deletion_and_restore_byte_for_byte`. |
| KI-Einstellungen und Verbindungstest | **Übernommen** sind Modellwahl und Verbindungstest unter **Einstellungen → OpenAI**. **Ersetzt** ist die automatische Verarbeitung mehrerer Treffer durch einzelne Anfragen zur Analyse oder Gesprächsvorbereitung. Der Schlüssel gilt für die Sitzung. Der Lebenslauf wird nur nach eigener Auswahl mitgeschickt. [Anfragen](../native/ai.rs), `analysis_without_cv_sends_only_job`. |
| Karte überspringen, Entscheidung ändern | **Ersetzt** wird „Skip“ durch **Zur Liste** und die Wahl einer anderen Stelle. Ignorierte Stellen lassen sich wiederherstellen. Eine Statuskorrektur kann eine versandte Bewerbung nicht zurückholen. [Stellendetails](../native/ui/details.rs), `sent_application_is_never_undone_by_accident`. |
| Formular ausfüllen oder einmal absenden | **Übernommen** für passende Greenhouse-, Lever- und Ashby-Formulare. Auch **Nur ausfüllen** kann Daten übertragen. Die Kontaktdaten bleiben heute im Profil gespeichert. Vor dem Öffnen sind Datei, Ziel und Angaben zu prüfen. [Unterstützte Formulare](../native/browser.rs), `consent_expires_after_contact_cv_posting_and_profile_changes`. |
| Im Browser fortfahren oder abbrechen | **Ersetzt** durch den manuellen Abschluss im sichtbaren Browser. Vor dem Öffnen fragt die App den aktuellen Status beim Arbeitgeber ab und wartet auf einen weiteren Klick. Bei Login, CAPTCHA oder Zusatzfragen endet die Automatik. Bei unklarem Versand bleibt die Sperre bis zur Klärung bestehen. [Ablauf und Grenzen](rust-browser.md#ablauf-und-grenzen), `offline_greenhouse_questions`. |

## Betrieb und Daten

**Ersetzt** sind die frühere Browseroberfläche und das Qt-Fenster durch ein
[Desktop-Fenster](../native/main.rs). Die [Suche](../native/search.rs) läuft im geöffneten
Programm. Der separate frühere Auftragsdienst und die Modellvergleichstests sind **entfallen**.
Die Web-API der alten App, Docker und PostgreSQL sind **bewusst entfallen**.
Für die optionale Websuche läuft ein lokaler SearXNG-Dienst.

**Übernommen** ist das Löschen von Profilen und Lebensläufen. Vor dem Löschen eines Profils
entsteht eine Sicherung. Die Sperre gegen doppelten Versand bleibt dabei bestehen. Auch
beim [Wiederherstellen einer Sicherung](../native/store/restore.rs) bleiben neuere Sperren
erhalten, siehe `restore_replaces_data_but_never_a_lock`. Beim Löschen des Lebenslaufs
kann man auch frühere Ausgaben und
Anlagen entfernen. Eigene Exporte und ältere Sicherungen enthalten diese Daten gegebenenfalls
weiterhin. [Einstellungen](../native/ui/settings.rs), [Speicherfunktionen](../native/store.rs).

## Wechsel mit einer alten Datenbank

Der Nutzer hat den Umfang der Übernahme **bewusst begrenzt**. Die frühere App schließen und
Datenbank sowie Originaldateien aufbewahren. In **Einstellungen → Alte Datenbank importieren**
eine geschlossene Kopie der SQLite-Datenbank mit Stand `0008_application_attempts` wählen.
**Sicherung wiederherstellen** ist für Sicherungen der heutigen App vorgesehen.

| Alte Daten | Was nach dem Import vorliegt |
| --- | --- |
| Suchprofile | Neue Profile mit dem Zusatz „(Import)“, Zieltiteln, Orten, Pflichtkenntnissen als gewünschten Kenntnissen und Firmenausschlüssen. Bei Firmennamen mit Komma oder Semikolon bleibt der längste Teil. Arbeitsmodell, Sprache und Mindestgehalt bitte neu einstellen. |
| Gespeicherte Quellen | Erkannte Firmenlisten und öffentliche Stellenlisten werden den importierten Profilen zugeordnet. Fehlen alte Profile, kommen die Quellen zum aktuellen oder zu einem neuen Profil. Für die Websuche SearXNG neu auswählen. |
| Lebensläufe | Nur der Text des aktiven Lebenslaufs je Profil kommt mit. Originaldateien, inaktive Lebensläufe, einzelne Fakten und frühere Bestätigungen bleiben zurück. Kenntnisse für die Passung neu prüfen. |
| Treffer und Notizen | Der Import übernimmt zuordenbare Anzeigen, Quelle, Link, Text, Funddaten und Notizen. Wiederholungen können zu einer Stelle zusammenfallen. Gleiche oder bereits enthaltene Notiztexte werden nicht erneut angehängt. Suchauszüge bleiben Hinweise. |
| Status | `unreviewed` → Neu, `ignored` → Ignoriert, `saved` und `shortlisted` → Merkliste, `check_submission` → Versand prüfen, `applied` → Beworben, `interview` → Gespräch, `offer` → Angebot, `rejected` → Absage. Bei Wiederholungen zählt der weiter fortgeschrittene Status. |
| Bewerbungsversuche | Übernommen werden die gesperrten Formularziele für alle Profile. Eine Sperre belegt keinen erfolgreichen Versand. Zeitpunkt und Profil des früheren Versuchs werden nicht als Verlauf übernommen. |
| Frühere Arbeitsergebnisse | Suchläufe, Entwürfe, Vorschlagshistorien und gesonderte Firmenrecherchen bleiben zurück. Bei den importierten Stellen fehlt die Zuordnung zum früheren Suchlauf. |

Der [Import](../native/store/legacy.rs) liest die Kopie nur und schreibt die übernommenen
Daten in einem Schritt. Beim Abbrechen bleibt der bisherige Arbeitsbereich erhalten. Ein Fehler oder ein bereits vorhandener gleichnamiger Import bricht
den Vorgang ab. Der Bericht zählt verarbeitete Zeilen. Wegen zusammengeführter Treffer kann
die Zahl der einzelnen Stellen kleiner sein.

Die [Importtests](../native/store/tests.rs) verwenden eine [Beispieldatenbank](../native/store/legacy_0008.sql).
Der Test `legacy_import_keeps_decisions_notes_and_locks` erwartet unter anderem zwei
übernommene Profile, einen aktiven Text aus vier Lebensläufen, zwei übernommene
Versandsperren und keinen der vier alten Entwürfe. Er vergleicht auch die Quelldatei
vor und nach dem Import. Weitere Belege sind `boards_survive_without_any_old_profile`,
`unusable_legacy_files_change_nothing` und `import_report_and_restore`.
