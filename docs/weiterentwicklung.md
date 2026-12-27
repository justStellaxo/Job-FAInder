# Bedienung und weitere Prüfungen nach 0.1.2

Stand 27.12.2026. Dieser Plan gehört zum Entwicklungszweig. Die öffentliche
Vorabversion 0.1.2 enthält die folgenden Änderungen noch nicht. Die
[172 Abnahmekriterien](abnahme-kriterien.md) und die
[ausstehenden Prüfungen mit externen Mitteln](aufgaben.md) bleiben separat
nachvollziehbar.

## Weg durch die App

Drei getrennte Durchgänge haben die Suche, die Bearbeitung einer Bewerbung
und die Gestaltung der gesamten App untersucht. Grundlage waren die Abläufe
im Programm, Tests und die Bildschirmbilder von 0.1.2. Das ist eine
technische Prüfung. Eine Beobachtung mit Testpersonen steht aus.

1. **Einsteigen.** Ein Profil anlegen oder vorhandene Daten übernehmen. Die
   App erklärt kurz, was sie auf diesem Rechner speichert. Das Ausprobieren
   funktioniert auch ohne Netzwerk.
2. **Suchen.** Rolle und Ort eingeben, Quellen prüfen und die Suche starten.
   Eine gespeicherte Suche lässt sich wiederverwenden. Vor dem Start ist
   erkennbar, welche Dienste Suchbegriffe erhalten. Eigene Anzeigen und
   Mailhinweise bleiben bis zur Übernahme im aktiven Profil.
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

## Was zuerst bearbeitet wird

| Reihenfolge | Aufgabe | Beleg oder nächster Prüfschritt |
| --- | --- | --- |
| 1 | Pflichtfragen, Einwilligung und Formularwechsel | [Lokale Browserprüfung](formularpruefung.md), `an_open_question_overrides_an_inconsistent_completion_flag` |
| 1 | Schließen bei laufender Übergabe | `closing_cannot_discard_a_required_task_or_decide_in_the_background` |
| 1 | Lebenslauf und Anlage gemeinsam mit dem Profil speichern | `failed_cv_replacement_keeps_the_old_profile_and_file_until_retry`, `failed_profile_writes_leave_no_cv_or_attachment_even_when_delete_is_blocked` |
| 1 | Angefangene Stellen, Jobalarme und Tabellen trennen | `only_the_originating_profile_can_accept_a_pending_link_or_job`, `a_csv_preview_can_only_be_imported_from_its_own_profile` |
| 1 | Verneinungen und zusätzliche persönliche Aussagen | `a_wrapped_denial_is_a_quote_only_with_its_context`, `a_new_clause_beside_a_quote_is_checked_in_each_document` |
| 1 | Dateien, Versionswechsel, geänderte Anzeigen, Empfänger und fremde Fundorte | Schreibfehler, alte Version, geänderte Bedingungen, gleiche Titel mit verschiedenen Adressen durchspielen |
| 2 | Verlässliche Quellen und Treffer | Teilantworten, Drosselung, Abbruch, Standorte, Arbeitsmodell, Gehalt und verneinte Anforderungen prüfen |
| 2 | Suchen, Auswählen und Wiederaufnehmen | Suchvorgaben wechseln, Seitenwechsel, Rückkehr zur markierten Zeile, Benachrichtigung mit Filtern prüfen |
| 2 | Bewerbungen, Fristen, Nachweise | Entwürfe und zwei Bewerbungen derselben Gruppe nach Neustart finden, Termin und Monatsnachweis bearbeiten |
| 3 | Gestaltung und Lesbarkeit aller Seiten | Neue Bildschirmbilder für große und kleine Fenster, Tastatur, Vergrößerung und Bildschirmleser prüfen |
| 4 | Auslieferung | 5.000 Stellen messen, Paketwechsel und alle Plattformläufe am selben Stand nachweisen. Nur einen Entwurf vorbereiten |

## Prüfungen am 27.12.2026

- Die Linux-Programme 0.1.0 und 0.1.2 wurden mit je einem eigenen
  Testprofil über `packaging/linux/upgrade.py` geprüft. Der neue
  Entwicklungsstand sicherte jeweils das alte Format 2 vor der Umstellung.
  Nach dem Neustart stimmten Profil, Stellen, Suchlauf, Bewerbung, Notizen,
  Datei und Sperre mit der Ausgangskopie überein. Beide älteren Programme
  lehnten den neuen Stand 3 ab und ließen die Datei bytegleich.
- Der Test `first_steps_and_search_actions_remain_visible_with_three_notices`
  prüft Einstieg und Suchaktionen bei 850 × 590. Im isolierten Linux-Fenster
  bestätigte Orca die Reihenfolge vom Fehler beim Anlegen über die
  Offline-Demo bis zur Bearbeitung der Notizen.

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
