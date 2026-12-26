# Aufgabenliste

Stand: 26.12.2026. Alle fünf Arbeitszweige sind in `rust/standalone-rework` zusammengeführt.
Umgesetzt und geprüft wird zuerst nur für Windows. Grundlage ist die Prüfung von Commit `c0de40d`
gegen den [Anforderungsabgleich](anforderungsabgleich.md), dazu eine Marktrecherche.

| Zeichen | Bedeutung |
| --- | --- |
| ✅ | umgesetzt, automatische Tests bestehen |
| 🟡 | umgesetzt, der genannte Teil ist ungeprüft |
| ⬜ | offen |

**Noch niemand hat die neuen Funktionen in der laufenden App durchgeklickt.** Die Oberfläche wird bisher
nur simuliert bedient. Neue Quellen wurden nur mit gespeicherten Beispielantworten geprüft.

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
| Ignorierte ausblenden mit Anzahl, Mindestpassung, Filter merken, „Nächste“ in Sortierung | ✅ |

## 2. Stellen finden

| Aufgabe | Stand |
| --- | --- |
| Arbeitgeberboard aus einer Adresse erkennen und vor dem Speichern prüfen | 🟡 Abruf bei echten Anbietern |
| softgarden als weitere Plattform, Lever mit EU-Zugang | 🟡 Abruf bei echten Anbietern |
| Stelle über ihren Link übernehmen, mit Vorschau | 🟡 echte Karriereseiten |
| Websuche auf Deutsch, je Zieltitel eine Anfrage, Treffer als „Suchhinweis“ | 🟡 echter Suchlauf |
| Portalliste für Deutschland, Österreich und die Schweiz | 🟡 Suchadressen von StepStone, Welcome to the Jungle und englishjobs.de sind abgeleitet, Startseiten von meinestadt.de und hokify nicht aufgerufen |
| Startquellen mit einem Klick, verständliche Fehlermeldungen | ✅ |
| Adzuna mit eigenem Schlüssel | 🟡 Abruf mit echtem Schlüssel. Der Link „Jobs by Adzuna“ steht an jeder Anzeige; das Logo und das Symbol für Schätzgehälter fehlen noch |
| Jobalarm-Mails (`.eml`) lokal einlesen | 🟡 echte Mails der Portale |
| Umkreissuche mit GeoNames für DE, AT, CH und LI | ✅ |
| Berufssynonyme DE/EN mit allen Geschlechterformen | ✅ |
| Kenntnisse gerechter werten, Verneinungen nicht zählen | ✅ |
| Erfahrungsstufe, Arbeitszeit, Vertrag, Sprache und Gehalt aus dem Text | ✅ |

## 3. Bewerben

| Aufgabe | Stand |
| --- | --- |
| Original-Lebenslauf unverändert aufbewahren | ✅ |
| Lebenslauf, Anschreiben und Mappe als PDF | 🟡 Aussehen nicht angesehen |
| E-Mail-Entwurf mit Anhängen | 🟡 Öffnen in Outlook, Thunderbird und der Windows-Mail-App |
| Warnung bei Angaben, die nicht im Lebenslauf stehen | ✅ |
| Kontaktdaten je Profil, Unterlagen-Checkliste, Gesprächsvorbereitung | ✅ |
| Browserassistenz: Ausfüllen vom Absenden getrennt | 🟡 in Chrome mit künstlichen Formularen geprüft, nie mit echten |
| Warnung vor Doppelbewerbungen, auch profilübergreifend | ✅ |
| Anzeigentext beim Bewerben festhalten | ✅ |
| Kontakte und Termine mit Uhrzeit, Kalenderdatei, Termine der nächsten 7 Tage auf der Startseite | ✅ |
| Stelle ohne Link und Initiativbewerbung | ✅ |
| CSV mit Bewerbungsdatum und -weg, CSV-Import mit Vorschau | ✅ |
| Nachweis der Eigenbemühungen je Monat als CSV, PDF und Word | ✅ |
| Hinweise auf unseriöse Anzeigen | ✅ |
| „Anzeige noch offen?“ vor der Bewerbung | 🟡 echter Abruf |
| Sicherung vor dem Löschen eines Profils | ✅ |

## 4. Regelbetrieb

| Aufgabe | Stand |
| --- | --- |
| App während einer Suche bedienbar, KI und Recherche abbrechbar | ✅ |
| Geplante Suche, standardmäßig aus | 🟡 minimiertes Fenster |
| „Neu“, „Geändert“ und „Nicht mehr gefunden“ | ✅ |
| Firmen beobachten | ✅ |
| Dublettengruppen mit gemeinsamem Status, trennbar | ✅ |

## 5. Veröffentlichung

| Aufgabe | Stand |
| --- | --- |
| Bibliotheken mit gemeldeten Schwachstellen aktualisiert | ✅ `quick-xml 0.30` kommt nur unter Linux über egui herein und ist in `.cargo/audit.toml` begründet ausgenommen |
| Programmsymbol, Versionsangaben und Version aus einer Quelle | ✅ |
| Bedienungsanleitung, Funktionsstand und [CHANGELOG](../CHANGELOG.md) | ✅ |
| Prüfung der Abhängigkeiten und Release-Entwurf in GitHub Actions | 🟡 Release-Entwurf nie ausgeführt |
| Versionssuche auf Klick | 🟡 echter Abruf |
| Paketbau für Windows mit dem neuen Stand | 🟡 in der CI gebaut, noch nicht entpackt und gestartet |
| Durchklicken der App mit einem Testprofil | ⬜ |
| macOS-Paket | ⬜ später |
| Signatur (Windows) und Notarisierung (macOS) | ⬜ braucht ein Zertifikat |

## Entscheidungen und Schritte beim Nutzer

- Übernahme nach `master` freigeben. Vorher wird dort nichts geändert.
- Für Adzuna einen eigenen Schlüssel anlegen, falls die Quelle gewünscht ist.
- Zertifikat für signierte Pakete, falls die App verteilt werden soll.
- macOS-Lauf in GitHub Actions von Hand starten, sobald macOS an der Reihe ist.

## Bewusst nicht vorgesehen

- Auslesen von LinkedIn, StepStone, Indeed, XING, Bundesagentur für Arbeit oder jobs.ch
- eigene Browser-Erweiterung, automatische oder gesammelte Bewerbungen
- Umgehen von CAPTCHA, Anmeldung, `robots.txt` oder Abruflimits
- „ATS-Score“ oder Aussagen zur Erfolgswahrscheinlichkeit
