# Aufgabenliste

Stand 26.12.2026. Die Rust-App liegt als 0.1.1 auf `master`. Die [öffentliche Vorabversion 0.1.0](https://github.com/justStellaxo/Job-FAInder/releases/tag/v0.1.0)
enthält den Programmstand `e430454`. Windows und Linux sind feste Testplattformen.
Die [Abnahme](rust-abnahme.md) nennt die geprüften Abläufe und ihre Grenzen.

| Zeichen | Bedeutung |
| --- | --- |
| ✅ | umgesetzt, automatische Tests bestehen |
| 🟡 | umgesetzt, der genannte Teil ist ungeprüft |

## Stand der Abnahme

- [30 Arbeitgeber](arbeitgeber.md), [Pinpoint](boards.md), [neun Feeds](feeds.md)
  und die [Websuche](quellenpruefung.md) liefern Stellen oder Suchhinweise.
  [116 weitere Portale](portale.md) lassen sich gezielt im Browser öffnen.
- Windows und Linux prüfen die entpackten Pakete mit echter lokaler Suche und
  getrennter Offline-Demo. Unter Windows läuft die Demo im minimierten Fenster.
- [Bewerbungsmappe und Mailentwurf](dokumentenpruefung.md) wurden unter Linux und Windows
  mit einer extern erzeugten Anlage und Thunderbird geprüft. Kein Versand.

## 1. Datenverlust und falsche Treffer

| Aufgabe | Stand |
| --- | --- |
| Treffer nach jeder Quelle speichern, Nachfrage beim Schließen während der Suche | ✅ |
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
| Websuche auf Deutsch, je Zieltitel eine Anfrage, Treffer als „Suchhinweis“ | ✅ SearXNG lieferte zehn Suchhinweise für Rust in Berlin. Einzelne Suchmaschinen fielen aus. |
| Portalliste für Deutschland, Österreich und die Schweiz | ✅ [116 Links in sieben Gruppen](portale.md). 96 öffnen eine feste Seite. Die Webprüfung dokumentiert auch unbestätigte Parameter und Zugangsbeschränkungen. |
| Startquellen mit einem Klick, verständliche Fehlermeldungen | ✅ |
| Adzuna mit eigenem Schlüssel | 🟡 [Quellenlogo, Symbol und Links](adzuna.md) geprüft. Der [optionale Live-Test](lokale-abnahme.md) benötigt gültige Zugangsdaten. |
| Jobalarm-Mails (`.eml`) lokal einlesen | 🟡 Mehrteilige Testmails und die [PeelJobs-Vorlage](dokumentenpruefung.md) mit erfundenen Daten geprüft. [Dateiprüfung mit erwarteter Trefferzahl](lokale-abnahme.md) vorhanden. Echte Portalnachrichten fehlen. |
| Umkreissuche mit GeoNames für DE, AT, CH und LI | ✅ |
| Berufssynonyme DE/EN mit allen Geschlechterformen | ✅ |
| Kenntnisse gerechter werten, Verneinungen nicht zählen | ✅ |
| Erfahrungsstufe, Arbeitszeit, Vertrag, Sprache und Gehalt aus dem Text | ✅ |
| Aktualisierung laut Quelle und selbst erkannte Textänderung in Trefferliste, Details und CSV unterscheiden | ✅ |

## 3. Bewerben

| Aufgabe | Stand |
| --- | --- |
| Original-Lebenslauf unverändert aufbewahren | ✅ |
| Lebenslauf, Anschreiben und Mappe als PDF | ✅ Alle vier Seiten einschließlich zweier externer Anlagenseiten pixelgleich mit den Einzeldokumenten |
| E-Mail-Entwurf mit Anhängen | 🟡 [Thunderbird unter Windows und Linux](dokumentenpruefung.md) geprüft. Outlook und die frühere Mail-App fehlen auf dem Testsystem. |
| Warnung bei Angaben, die nicht im Lebenslauf stehen | ✅ |
| Kontaktdaten je Profil, Unterlagen-Checkliste, Gesprächsvorbereitung | ✅ |
| Browserassistenz: Ausfüllen vom Absenden getrennt | 🟡 Echte Lever-Felder lesend geprüft. Lokale Chrome-Tests einschließlich [Greenhouse-Fragen](formularpruefung.md) und weiterer Uploads. Keine Eingabe in öffentliche Formulare. |
| Warnung vor Doppelbewerbungen, auch profilübergreifend | ✅ |
| Anzeigentext beim Bewerben festhalten | ✅ |
| Kontakte und Termine mit Uhrzeit, Kalenderdatei, Termine der nächsten 7 Tage auf der Startseite | ✅ |
| Stelle ohne Link und Initiativbewerbung | ✅ |
| CSV mit Bewerbungsdatum und -weg, CSV-Import mit Vorschau | ✅ |
| Nachweis der Eigenbemühungen je Monat als CSV, PDF und Word | ✅ |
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
| Prüfung der Abhängigkeiten und Release-Entwurf in GitHub Actions | ✅ [Audit](https://github.com/justStellaxo/Job-FAInder/actions/runs/52018979864) und [Entwurf v0.1.0](https://github.com/justStellaxo/Job-FAInder/actions/runs/52020846747) mit geprüften Archiven und SHA-256-Dateien für alle drei Plattformen. Als Vorabversion veröffentlicht. |
| Versionssuche auf Klick | ✅ Nach Freigabe über die öffentliche GitHub-API geprüft. Die App meldet „Version 0.1.0 ist aktuell.“ |
| Paketbau für Windows mit dem neuen Stand | ✅ Entpacktes ZIP mit lokaler SearXNG-Abfrage und echtem Fenster im Windows-Runner geprüft |
| Durchklicken der App mit einem Testprofil | ✅ Offline-Ablauf in egui auf beiden Plattformen, echte Fenster mit Testprofil. Unter Windows fehlt noch die manuelle Sichtprüfung. |
| Paketbau für Linux | ✅ Archiv mit SearXNG, grafischer Profilerstellung und Neustart unter Ubuntu 24.04 und 26.04 geprüft |
| macOS-Paket | ✅ [Apple-Silicon-Archiv](https://github.com/justStellaxo/Job-FAInder/actions/runs/52021234353) mit nativem Fenster und lokaler Suche. Keine Herausgebersignatur. |
| Signatur (Windows) und Notarisierung (macOS) | 🟡 [Optionale Signierung und Notarisierung](signierung.md) implementiert, neun Offline-Tests erfolgreich. Echte Zertifikate fehlen. |

## Noch fehlende Prüfmittel

- Ein eigener Adzuna-Zugang für eine echte Suchanfrage und anonymisierte Original-Jobalarme.
- Eine lokale Windows-Sitzung mit Outlook und gegebenenfalls der alten Mail-App.
- Ein ausdrücklich freigegebenes Testformular für einen externen Ausfülltest.
- Windows-Herausgeberzertifikat, Apple Developer ID und ein Schlüsselbundprofil für die Notarisierung.

## Bewusst nicht vorgesehen

- Auslesen von LinkedIn, StepStone, Indeed, XING, Bundesagentur für Arbeit oder jobs.ch
- eigene Browser-Erweiterung, automatische oder gesammelte Bewerbungen
- Umgehen von CAPTCHA, Anmeldung, `robots.txt` oder Abruflimits
- „ATS-Score“ oder Aussagen zur Erfolgswahrscheinlichkeit
