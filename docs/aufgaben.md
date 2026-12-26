# Aufgabenliste

Stand: 26.12.2026, **pausiert**. Grundlage ist die Prüfung von Commit `c0de40d` am selben Tag
(Code gegen den [Anforderungsabgleich](anforderungsabgleich.md), dazu eine Marktrecherche).
Umgesetzt wird zuerst nur für Windows.

> **Noch nichts davon steckt in der App auf `rust/standalone-rework`.** Dort liegt nur das
> Fundament (`e22a672`). Die Funktionen liegen auf fünf lokalen Arbeitszweigen, die noch nicht
> zusammengeführt und nicht gepusht sind. Wie es weitergeht, steht in der [Übergabe](uebergabe.md).

## Bedeutung

| Zeichen | Bedeutung |
| --- | --- |
| ✅ | geschrieben, zugehörige Tests auf dem Arbeitszweig bestanden |
| 🟡 | geschrieben, Kern getestet, ein genannter Teil ungeprüft |
| 📝 | geschrieben, noch nie kompiliert oder getestet |
| ⬜ | offen |

Kein Punkt wurde bisher in der laufenden App ausprobiert.

## 1. Datenverlust und falsche Treffer

| Aufgabe | Stand | Zweig |
| --- | --- | --- |
| Treffer nach jeder Quelle speichern, Nachfrage beim Schließen während der Suche | ✅ | betrieb |
| Selbst erfasste Stellen nicht überschreiben | ✅ | betrieb |
| Lebenslauf ersetzen, ohne Entwürfe, Fassungen und Kenntnisse zu verlieren | ✅ | unterlagen |
| Neubewertung nach Profiländerung | ✅ | betrieb, Verfahren aus bewerten 📝 |
| Homeoffice-Absagen, Tage und Prozentangaben richtig lesen | 📝 | bewerten |
| „Köln, DE“ nicht als „irgendwo in Deutschland“ werten, Orte zweisprachig | 📝 | bewerten |
| Links mit unterschiedlichem `#`-Teil getrennt halten | 📝 | bewerten |
| „permanent contract“ ist nicht befristet, „Trainee“ keine Ausbildung | 📝 | bewerten |
| Ignorierte ausblenden mit Anzahl, Mindestpassung, Filter merken, „Nächste“ in Sortierung | 📝 | bewerten |

## 2. Stellen finden

| Aufgabe | Stand | Zweig |
| --- | --- | --- |
| Arbeitgeberboard aus einer Adresse erkennen und vor dem Speichern prüfen | 📝 | finden |
| softgarden als weitere Plattform, Lever mit EU-Zugang | 📝 | finden |
| Stelle über ihren Link übernehmen (`JobPosting`), mit Vorschau | 📝 | finden |
| Websuche auf Deutsch, je Zieltitel eine Anfrage, Treffer als „Suchhinweis“ | 📝 | finden |
| Portalliste für Deutschland, Österreich und die Schweiz | 📝 | finden |
| Startquellen mit einem Klick, verständliche Fehlermeldungen | 📝 | finden |
| Adzuna mit eigenem Schlüssel | 📝 | finden; Kennzeichnung in der Trefferliste ⬜ |
| Jobalarm-Mails (`.eml`) lokal einlesen | 📝 | finden |
| Umkreissuche mit GeoNames für DE, AT, CH und LI | 📝 | bewerten; Regler auf der Suchseite ⬜ |
| Berufssynonyme DE/EN mit allen Geschlechterformen | 📝 | bewerten |
| Kenntnisse gerechter werten, Verneinungen nicht zählen | 📝 | bewerten |
| Erfahrungsstufe, Arbeitszeit, Vertrag, Sprache und Gehalt aus dem Text | 📝 | bewerten |
| Grund für ausgeschlossene Stellen | 🟡 | betrieb nennt sie pauschal, genauer Grund aus bewerten 📝 |

## 3. Bewerben

| Aufgabe | Stand | Zweig |
| --- | --- | --- |
| Original-Lebenslauf unverändert aufbewahren | ✅ | unterlagen |
| PDF-Ausgabe | 🟡 | unterlagen; Aussehen nicht angesehen |
| Anschreiben mit Export | 🟡 | unterlagen; Oberfläche teilweise ungeprüft |
| Anlagen und Bewerbungsmappe als eine PDF | 🟡 | unterlagen; Oberfläche ungeprüft |
| E-Mail-Entwurf mit Anhängen | 🟡 | unterlagen; Oberfläche und Mailprogramm ungeprüft |
| Warnung bei Angaben, die nicht im Lebenslauf stehen | 🟡 | unterlagen; Korrektur ungeprüft |
| Kontaktdaten je Profil, Unterlagen-Checkliste, Gesprächsvorbereitung | 🟡 | unterlagen |
| Browserassistenz: Ausfüllen vom Absenden getrennt | 🟡 | verfolgen; **Formularskript nie in einem Browser gelaufen** |
| Warnung vor Doppelbewerbungen, auch profilübergreifend | ✅ | verfolgen |
| Anzeigentext beim Bewerben festhalten | 🟡 | verfolgen; Anzeige in der Oberfläche ungeprüft |
| Kontakte und Termine mit Uhrzeit, Kalenderdatei | ✅ | verfolgen |
| Stelle ohne Link und Initiativbewerbung | 🟡 | verfolgen; Formular nicht durchgeklickt |
| CSV mit Bewerbungsdatum und -weg, CSV-Import mit Vorschau | ✅ | verfolgen |
| Nachweis der Eigenbemühungen je Monat | ✅ | verfolgen; Seite dafür in betrieb |
| Hinweise auf unseriöse Anzeigen | ✅ | verfolgen |
| „Anzeige noch offen?“ vor der Bewerbung | 🟡 | verfolgen; Abruf ungeprüft |
| Sicherung vor dem Löschen eines Profils | ✅ | verfolgen |

## 4. Regelbetrieb

| Aufgabe | Stand | Zweig |
| --- | --- | --- |
| App während einer Suche bedienbar, KI und Recherche abbrechbar | ✅ | betrieb |
| Geplante Suche, standardmäßig aus | ✅ | betrieb; minimiertes Fenster ungeprüft |
| „Neu“, „Geändert“ und „Nicht mehr gefunden“ | 🟡 | betrieb; Anzeige in der Liste aus bewerten 📝 |
| Firmen beobachten | 🟡 | betrieb; nur der Kern ist getestet |
| Dublettengruppen mit gemeinsamem Status, trennbar | 📝 | bewerten, Knopf in verfolgen |

## 5. Veröffentlichung

| Aufgabe | Stand | Zweig |
| --- | --- | --- |
| Bibliotheken mit gemeldeten Schwachstellen aktualisiert | ✅ | Fundament |
| Programmsymbol und Versionsangaben unter Windows | ✅ | Fundament |
| Version aus einer Quelle, Prüfsummen, Lizenzhinweis GeoNames im Paket | 🟡 | betrieb; Paketbau nicht gelaufen |
| Prüfung der Abhängigkeiten und Release-Entwurf in GitHub Actions | 🟡 | betrieb; nur Syntax geprüft, nie ausgeführt |
| Versionssuche auf Klick | 🟡 | betrieb; Abruf ungeprüft |
| Bedienungsanleitung und Funktionsstand nach dem Zusammenführen nachziehen | ⬜ | |
| CHANGELOG | ⬜ | |
| Lasttest mit 10.000 Stellen, Paketbau und Fenstertest für Windows | ⬜ | |
| macOS-Paket | ⬜ | später |
| Signatur (Windows) und Notarisierung (macOS) | ⬜ | braucht ein Zertifikat |

## Entscheidungen und Schritte beim Nutzer

- Übernahme nach `master` freigeben. Vorher wird nichts gemergt.
- Pushen der Arbeitszweige oder erst des zusammengeführten Stands.
- Für Adzuna einen eigenen Schlüssel anlegen, falls die Quelle gewünscht ist.
- Zertifikat für signierte Pakete, falls die App verteilt werden soll.
- macOS-Lauf in GitHub Actions neu starten, sobald macOS an der Reihe ist.

## Bewusst nicht vorgesehen

- Auslesen von LinkedIn, StepStone, Indeed, XING, Bundesagentur für Arbeit oder jobs.ch
- eigene Browser-Erweiterung, automatische oder gesammelte Bewerbungen
- Umgehen von CAPTCHA, Anmeldung, `robots.txt` oder Abruflimits
- „ATS-Score“ oder Aussagen zur Erfolgswahrscheinlichkeit
