# Funktionsstand und Abnahme der Rust-App

Stand: 26.12.2026, Commit `e22a672`. Die Rust-App ersetzt die frühere Python-Version (Commit
`0267f08`), deren Code entfernt wurde. Die Kriterien stehen im
[Anforderungsabgleich](anforderungsabgleich.md). Die Prüfberichte zu
[UI](audit-ui.md) und [Standalone](audit-standalone.md) betreffen den alten Stand.

**Einordnung:** Vorabversion für einen Einzelplatz. Einzige Komponente mit
Python ist der mitgelieferte, getrennt laufende SearXNG-Dienst. Für die
Formularassistenz wird ein installierter Chrome oder Chromium benötigt.

## Bekannte Fehler dieses Stands

Korrekturen sind geschrieben, aber noch nicht zusammengeführt. Einzelheiten stehen in der
[Aufgabenliste](aufgaben.md) und der [Übergabe](uebergabe.md).

- **Treffer gehen verloren**, wenn das Fenster während einer Suche geschlossen wird oder das Speichern
  am Ende scheitert.
- Eine neue Suche kann selbst erfasste Stellen mit demselben Link überschreiben.
- Ein Lebenslauf lässt sich nur ersetzen, indem man ihn mit allen Entwürfen und Fassungen löscht.
- „Homeoffice kann nicht angeboten werden“ gilt als Homeoffice.
- „Köln, DE“ als Zielregion trifft jede Stelle mit der Angabe „DE“.
- Gespeicherte Stellen werden nach einer Profiländerung nicht neu bewertet.

## Funktionen und Grenzen

| Bereich | Stand | Grenze |
| --- | --- | --- |
| Suche | 8 Arbeitgeberplattformen, 6 Feeds, SearXNG, 28 externe Portale | Mehrseitig bis zu einer sichtbaren Obergrenze. Portale werden nur im Browser geöffnet. Recruitee verlangt laut Anbieter ab 10.02.2027 einen Token des Arbeitgebers. |
| Regeln je Quelle | Tabelle mit Zugriffsart, Obergrenze, Abrufabstand, Regel-Link und Prüfdatum; Abrufabstände gelten auch nach Neustart | Die Bedingungen von 24 externen Portalen sind nicht einzeln geprüft. |
| Protokoll | Je Quelle geladen, übernommen, gefiltert, verworfen, Dauer, Kürzung, ausgefallene Suchmaschinen | Ein Abbruch kann bis zu 20 Sekunden dauern, wenn ein Server nicht antwortet. |
| Bewertung | „Passung zum Profil“ mit Punkten je Bereich, Vergleich ganzer Wörter und deutscher Wortzusammensetzungen | Keine Synonyme (München/Munich). Verneinte Kenntnisse in Anzeigen können zählen. Keine Erfolgswahrscheinlichkeit. |
| Arbeitsmodell | Deutsch und Englisch, unklare Stellen bleiben sichtbar | Gespeicherte Stellen behalten ihre Einstufung bis zur nächsten Suche. |
| Filter | Alter, Arbeitszeit, Vertrag, Sprache, Quelle, Mindestgehalt; je Profil gespeichert | Viele Quellen liefern Sprache oder Gehalt nicht. |
| Dubletten | Gleiche Links und IDs werden zusammengeführt, ähnliche Stellen als „Mögliche Dublette“ verlinkt | Kein gemeinsamer Status, keine dauerhafte Trennung. |
| Bewerbungen | 11 Status, Datum, Weg, Verlauf, unveränderte Kopie des exportierten oder übergebenen Lebenslaufs, Wiedervorlage, ICS, Rückgängig | Keine Kontaktperson, keine weiteren Termine, keine Benachrichtigung. |
| Lebenslauf | TXT, Markdown, DOCX, Text-PDF; Entwurf je Stelle; Export als DOCX, MD, TXT | Ein aktiver Text je Profil, keine OCR, kein Originallayout. |
| KI | Optionale Einzelanalyse über die Responses API mit geprüften Zitaten | Keine KI-Vorschläge zum Umschreiben. Schlüssel und Antworten nur in der Sitzung. |
| Browserassistenz | Ausfüllen oder ein einzelner freigegebener Versand | [Grenzen](rust-browser.md). Der Status ist selbst zu bestätigen. |
| Sicherung | Sichern, geprüftes Wiederherstellen, automatische Sicherung vor Formatänderungen, CSV-Export | Kein CSV-Import. Automatische Sicherungen werden nicht aufgeräumt. |
| Alte Datenbank | Import von Profilen, aktivem CV-Text, Stellen, Status, Notizen, Sperren und Boards | [Umfang](rust-desktop.md). Keine Fakten, Entwürfe, inaktiven CVs oder PostgreSQL-Daten. |
| Bedienbarkeit | Namen und Rollen für Bildschirmleser, Tastaturbedienung, Kontrast, Layout bei 200 % | Nur simuliert geprüft, nicht mit einem echten Bildschirmleser. |

**Mit der Python-Version entfallen:** Web-API und Dashboard, Docker,
PostgreSQL, Hintergrunddienst, mehrstufige KI-Vorschläge mit Planungsnotizen,
OCR, mehrere Lebenslaufversionen und Modell-Evaluation.

## Abgleich mit den Anforderungen

| ID | Stand | Offen |
| --- | --- | --- |
| A-01 | Teilweise | Absagen („Homeoffice kann nicht angeboten werden“), Tage- und Prozentangaben. |
| A-02 | Teilweise | „Aktualisiert“ und Erfahrungsstufe fehlen. Lever und Ashby liefern keinen Firmennamen. |
| A-03 | Umgesetzt | – |
| A-04 | Teilweise | Webhinweise noch deutlicher von geprüften Stellen trennen. |
| A-05 | Teilweise | Bedingungen der meisten externen Portale prüfen. |
| A-06/07 | Teilweise | Beim Bestätigen fehlt die Fundstelle. Verneinte Kenntnisse, Synonyme und alle Berufsfelder sind nicht abgedeckt. |
| A-08 | Teilweise | Nur mit künstlichen Formularen geprüft. |
| A-09 | Bewusst reduziert | Kein vollständiger Bestandsimport. |
| B-01, B-03 | Offen | Umkreissuche, geplante Suchen. |
| B-02, B-04 | Teilweise | Zusammenführen über Quellen hinweg, „nicht mehr gefunden“. |
| B-05–B-07 | Teilweise | Kontakte, weitere Termine, Übernahme von `JobPosting`-Daten, CSV-Import. |
| B-08 | Offen | Nachweis für Behörden. |
| B-09, B-10 | Teilweise | Grund für ausgeschlossene Stellen anzeigen. |
| B-11 | Umgesetzt | – |
| B-12, C-01–C-06 | Offen | Hinweise auf unseriöse Anzeigen, Anschreiben, PDF-Ausgabe, Auswertungen. Für echte Bewerbungen sind C-01 und C-02 wichtiger als ihre Einstufung P2. |

## Prüfungen

**Zuletzt am 26.12.2026 unter Windows:** `cargo test` mit `e22a672`: 110 bestanden, 6 ignoriert. Die
ignorierten Browser-, Live- und Lasttests, Clippy und der Fenstertest liefen zuletzt mit `c0de40d`, also vor
der Aktualisierung der Bibliotheken, und bestanden dort.

```sh
cargo fmt --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked
cargo test --locked browser:: -- --ignored
cargo test --locked live_sources -- --ignored --nocapture
cargo test --locked live_searxng_pages -- --ignored --nocapture
cargo test --release --locked ui::load -- --ignored --nocapture
cargo run --locked -- --smoke-test
```

`browser::` braucht Chrome oder Chromium und nutzt nur lokale, künstliche
Formulare. Die Tests mit `live` rufen öffentliche Schnittstellen ohne
Bewerberdaten ab. `--smoke-test` arbeitet mit einer temporären Datenbank und
beendet sich nach drei Bildern.

**Last** (Windows, Release, Stand 24.12.2026, Beschreibungen mit durchschnittlich 4 KB):

| | 1.500 Stellen | 10.000 Stellen |
| --- | --- | --- |
| Alle Stellen aufnehmen und bewerten | 0,33 s | 2,4 s |
| Textfilter, erstes Bild | 6 ms | 51 ms |
| Textfilter, Folgebilder | 0,1 ms | 0,1 ms |
| Einmalig nach einem Lauf (Dublettensuche) | 20 ms | 317 ms |

Laden und Speichern der Datenbank sind darin nicht enthalten. Aufnahme, Import
und Wiederherstellung laufen im Oberflächenthread, bei sehr großen Beständen
steht das Fenster kurz still.

**Plattformen:** Die [CI](../.github/workflows/desktop.yml) baut und prüft
Windows, Ubuntu 24.04 und macOS. Maßgeblich ist das jeweilige CI-Ergebnis. Im letzten Lauf
(`c0de40d`) waren Windows und Ubuntu grün. Unter macOS bestanden die Tests, der SearXNG-Job bekam
keinen Rechner, deshalb entstand dort kein Paket.
Offen sind Herausgebersignatur, Notarisierung und ein Test mit echtem
Bildschirmleser. Die Assistenz wurde nie an echten Bewerbungsformularen getestet.
