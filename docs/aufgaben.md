# Aufgabenliste

Stand 27.12.2026. Die Rust-App liegt als 0.1.1 auf `master`. Die geprüften
[Pakete für drei Betriebssysteme](rust-abnahme.md#011-als-entwurf) sind als Entwurf gesichert.
Die [öffentliche Vorabversion 0.1.0](https://github.com/justStellaxo/Job-FAInder/releases/tag/v0.1.0)
enthält den Programmstand `e430454`. Windows und Linux sind feste Testplattformen.
Die [Abnahme](rust-abnahme.md) nennt die geprüften Abläufe und ihre Grenzen.

| Zeichen | Bedeutung |
| --- | --- |
| ✅ | umgesetzt, automatische Tests bestehen |
| 🟡 | umgesetzt, der genannte Teil ist ungeprüft |

## Entscheidung zu persönlichen Angaben

**A-06.2 · Soll der eigene Lebenslauf als persönliche Angabe genügen?**
Wir empfehlen, den selbst eingereichten Lebenslauf als eigene Aussage
anzuerkennen. Neu vorgeschlagene Angaben und noch offene Kenntnisse sollen
vor der Ausgabe einzeln bestätigt werden. Eine Stellenanzeige kann Firma,
Stellentitel und Ansprechperson belegen, aber keine Erfahrung der Person.

## Stand der Abnahme

- [50 Arbeitgeber](arbeitgeber.md), [Pinpoint](boards.md), [zehn Feeds](feeds.md)
  und die [Websuche](quellenpruefung.md) liefern Stellen oder Suchhinweise.
  [116 weitere Portale](portale.md) lassen sich gezielt im Browser öffnen.
- Windows und Linux prüfen die entpackten Pakete mit echter lokaler Suche und
  getrennter Offline-Demo. Unter Windows läuft die Demo im minimierten Fenster.
- [Bewerbungsmappe und Mailentwurf](dokumentenpruefung.md) wurden unter Linux und Windows
  mit einer extern erzeugten Anlage und Thunderbird geprüft. Kein Versand.
- Unter Linux wurden [Dateidialoge unter X11, Sway und Weston](rust-abnahme.md#dateidialoge-unter-linux)
  sowie die [Bedienung mit Orca](screenreaderpruefung.md) unter X11 geprüft.
- Der [Lasttest](rust-abnahme.md#lastmessungen) prüfte die Sicherung und
  Wiederherstellung von 50.000 fiktiven Stellen sowie die Suche in diesem Bestand.
- Beim [Versionswechsel von 0.1.0 auf 0.1.1](rust-abnahme.md#versionswechsel-unter-linux)
  blieben Profil, Bewerbungen, Dateianlage, Notizen und Versandsperre erhalten.

## 1. Datenverlust und falsche Treffer

| Aufgabe | Stand |
| --- | --- |
| Treffer nach jeder Quelle speichern, Nachfrage beim Schließen während der Suche | ✅ [Schließdialog, Prozessabbruch und Wiederholung](rust-abnahme.md#abbruch-und-wiederholung-einer-suche) im entpackten Linux-Paket geprüft |
| Selbst erfasste Stellen nicht überschreiben, volle Anzeigen nicht durch Ausschnitte ersetzen | ✅ |
| Lebenslauf ersetzen, ohne Entwürfe, Fassungen und Kenntnisse zu verlieren | ✅ |
| Neubewertung nach Profiländerung, mit Grund bei ausgeschlossenen Stellen | ✅ |
| Homeoffice-Absagen, Tage und Prozentangaben richtig lesen | ✅ |
| „Köln, DE“ nicht als „irgendwo in Deutschland“ werten, Orte zweisprachig | ✅ |
| Links mit unterschiedlichem `#`-Teil getrennt halten | ✅ |
| Dublettengruppen nach gleich langen Textänderungen neu prüfen und Trennungen gemeinsam speichern | ✅ |
| Ignorierte ausblenden mit Anzahl, Mindestpassung, Filter merken, „Nächste“ in Sortierung | ✅ |

## 2. Stellen finden

| Aufgabe | Stand |
| --- | --- |
| Arbeitgeberboard aus einer Adresse erkennen und vor dem Speichern prüfen | ✅ Erkennung, Listen und Probeabrufe bei öffentlichen Boards |
| softgarden als weitere Plattform, Lever mit EU-Zugang | ✅ Abrufe einschließlich [Einzelanzeigen](quellenpruefung.md) |
| Stelle über ihren Link übernehmen, mit Vorschau | ✅ Vorschau mit Titel, Firma und Text bei softgarden und Lever EU |
| Websuche auf Deutsch, je Zieltitel eine Anfrage, Treffer als „Suchhinweis“ | ✅ [Suchlauf und Gegenprobe](quellenpruefung.md#suche-im-web-und-versionsabfrage) mit getrennten Hinweisen und ausgelassenen Infoseiten. Einzelne Suchmaschinen fielen aus. |
| Portalliste für Deutschland, Österreich und die Schweiz | ✅ [116 Links in sieben Gruppen](portale.md). 96 öffnen eine feste Seite. Die Webprüfung dokumentiert auch unbestätigte Parameter und Zugangsbeschränkungen. |
| Startquellen mit einem Klick, verständliche Fehlermeldungen | ✅ |
| Adzuna mit eigenem Schlüssel | 🟡 [Quellenlogo, Symbol und Links](adzuna.md) und [API-Beispiele](adzunapruefung.md) geprüft. Der [optionale Live-Test](lokale-abnahme.md) benötigt gültige Zugangsdaten. |
| Jobalarm-Mails (`.eml`) lokal einlesen | ✅ [47 Titel und Links](jobalarmpruefung.md) aus sechs anonymisierten Originalmails und vier HTML-Auszügen sowie zwei Stellen aus der [PeelJobs-Vorlage](dokumentenpruefung.md). Übernahme erst nach Bestätigung. |
| Umkreissuche mit GeoNames für DE, AT, CH und LI | ✅ |
| Berufssynonyme DE/EN mit allen Geschlechterformen | ✅ [Fünf Testprofile und regionale Berufsbezeichnungen](berufspruefung.md) |
| Kenntnisse gerechter werten, Verneinungen nicht zählen | ✅ |
| Erfahrungsstufe, Arbeitszeit, Vertrag, Sprache und Gehalt aus dem Text | ✅ |
| Aktualisierung laut Quelle und selbst erkannte Textänderung in Trefferliste, Details und CSV unterscheiden | ✅ |
| Gehaltsorientierung nach Arbeitsort | ✅ [Deutschland und alle 16 Bundesländer](rust-desktop.md#gehaltsorientierung-in-deutschland), getrennt von der Vergütung der Stelle |

## 3. Bewerben

| Aufgabe | Stand |
| --- | --- |
| Original-Lebenslauf unverändert aufbewahren | ✅ |
| Lebenslauf, Anschreiben und Mappe als PDF | ✅ Alle vier Seiten einschließlich zweier externer Anlagenseiten pixelgleich mit den Einzeldokumenten |
| E-Mail-Entwurf mit Anhängen | 🟡 [Thunderbird unter Windows und Linux](dokumentenpruefung.md) geprüft. Outlook und die frühere Mail-App fehlen auf dem Testsystem. |
| Warnung bei Angaben, die nicht im Lebenslauf stehen | ✅ |
| Kontaktdaten je Profil, Unterlagen-Checkliste, Gesprächsvorbereitung | ✅ |
| Ausfüllen und Absenden im Browser getrennt | ✅ [Leere Lever-Originalvorlage und nachgebildete Greenhouse-Fragen](formularpruefung.md) in Chrome lokal ausgefüllt. Pflichtfragen und CAPTCHA blieben offen. Keine Eingaben auf fremden Seiten. |
| Warnung vor Doppelbewerbungen, auch profilübergreifend | ✅ |
| Anzeigentext beim Bewerben festhalten | ✅ |
| Kontakte und Termine mit Uhrzeit, Kalenderdatei, Termine der nächsten 7 Tage auf der Startseite | ✅ [Drei Kalenderdateien](dokumentenpruefung.md#monatsnachweis-und-kalender) einschließlich Winter- und Sommerzeit unabhängig eingelesen |
| Stelle ohne Link und Initiativbewerbung | ✅ |
| CSV mit Bewerbungsdatum und -weg, CSV-Import mit Vorschau | ✅ |
| Nachweis der Eigenbemühungen je Monat als CSV, PDF und Word | ✅ [Neun Exporte](dokumentenpruefung.md#monatsnachweis-und-kalender) aus der Linux-Oberfläche geprüft, DOCX zusätzlich in LibreOffice Writer geöffnet |
| Hinweise auf unseriöse Anzeigen | ✅ |
| „Anzeige noch offen?“ vor der Bewerbung | ✅ Erneuter Abruf beider echten Boards. Verschwundene und unvollständige Anzeigen mit Testdaten geprüft. |
| Sicherung vor dem Löschen eines Profils | ✅ |

## 4. Regelbetrieb

| Aufgabe | Stand |
| --- | --- |
| App während einer Suche bedienbar, KI und Recherche abbrechbar | ✅ |
| Geplante Suche, standardmäßig aus | ✅ Drei gespeicherte Treffer bei minimiertem Windows-Fenster, kein zweiter Lauf nach Wiederherstellung |
| „Neu“, „Geändert“ und „Nicht mehr gefunden“ | ✅ |
| Firmen beobachten | ✅ |
| Dublettengruppen mit gemeinsamem Status, trennbar | ✅ |

## 5. Veröffentlichung

| Aufgabe | Stand |
| --- | --- |
| Bibliotheken mit gemeldeten Schwachstellen aktualisiert | ✅ `quick-xml 0.30` kommt nur unter Linux über egui herein und ist in `.cargo/audit.toml` begründet ausgenommen |
| Programmsymbol, Versionsangaben und Version aus einer Quelle | ✅ |
| Bedienungsanleitung, Funktionsstand und [CHANGELOG](../CHANGELOG.md) | ✅ |
| Prüfung der Abhängigkeiten und Release-Entwurf in GitHub Actions | ✅ [Audit zu 0.1.1](https://github.com/justStellaxo/Job-FAInder/actions/runs/52042835213) und [Entwurf v0.1.0](https://github.com/justStellaxo/Job-FAInder/actions/runs/52020846747) mit geprüften Archiven und SHA-256-Dateien für alle drei Plattformen. 0.1.0 als Vorabversion veröffentlicht. |
| Versionssuche auf Klick | ✅ Nach Freigabe über die öffentliche GitHub-API geprüft. Die App meldet „Version 0.1.0 ist aktuell.“ |
| Paketbau für Windows mit dem neuen Stand | ✅ [ZIP 0.1.1](https://github.com/justStellaxo/Job-FAInder/actions/runs/52042807614) entpackt, mit lokaler SearXNG-Abfrage und echtem Fenster auf dem Windows-Testsystem geprüft |
| Durchklicken der App mit einem Testprofil | ✅ Offline-Ablauf in egui und echte Fenster. [Windows](https://github.com/justStellaxo/Job-FAInder/actions/runs/52042807614) mit UI Automation und Sichtprüfung der Fensterbilder. Linux mit Maus, Tastatur und [Orca](screenreaderpruefung.md). |
| Paketbau für Linux | ✅ [Archiv 0.1.1](https://github.com/justStellaxo/Job-FAInder/actions/runs/52042807614) mit SearXNG, grafischer Profilerstellung und Neustart unter Ubuntu 24.04 und 26.04 geprüft |
| macOS-Paket | ✅ [Apple-Silicon-Archiv 0.1.1](https://github.com/justStellaxo/Job-FAInder/actions/runs/52042832604) entpackt, Ad-hoc-Signatur, natives Fenster und lokale Suche geprüft. Keine Herausgebersignatur. |
| Signatur (Windows) und Notarisierung (macOS) | 🟡 [Optionale Signierung und Notarisierung](signierung.md) implementiert, zehn Paket- und Signaturtests erfolgreich. Echte Zertifikate fehlen. |

## Noch fehlende Prüfmittel

- Ein eigener Adzuna-Zugang für eine echte Suchanfrage.
- Eine lokale Windows-Sitzung mit Outlook und gegebenenfalls der alten Mail-App.
- Für eine zusätzliche Prüfung der Anbieterskripte und Uploads wäre eine
  freigegebene Testumgebung des Anbieters nötig. Die lokale Prüfung hatte keinen Netzwerkzugang.
- Windows-Herausgeberzertifikat, Apple Developer ID und ein Schlüsselbundprofil für die Notarisierung.

## Bewusst nicht vorgesehen

- Auslesen von LinkedIn, StepStone, Indeed, XING, Bundesagentur für Arbeit oder jobs.ch
- eigene Browser-Erweiterung, automatische oder gesammelte Bewerbungen
- Umgehen von CAPTCHA, Anmeldung, `robots.txt` oder Abruflimits
- „ATS-Score“ oder Aussagen zur Erfolgswahrscheinlichkeit
