# Funktionsstand und Abnahme der Rust-App

Stand: 26.12.2026. Die
Rust-App ersetzt die frühere Python-Version (Commit `0267f08`), deren Code entfernt wurde. Die Kriterien
stehen im [Anforderungsabgleich](anforderungsabgleich.md). Die Prüfberichte zu
[UI](audit-ui.md) und [Standalone](audit-standalone.md) betreffen den alten Stand.

**Einordnung:** Vorabversion für einen Einzelplatz. Einzige Komponente mit
Python ist der mitgelieferte, getrennt laufende SearXNG-Dienst. Für die
Formularassistenz wird ein installierter Chrome oder Chromium benötigt.

## Funktionen und Grenzen

Was umgesetzt, aber noch nicht unter echten Bedingungen geprüft ist, steht in der
[Aufgabenliste](aufgaben.md).

| Bereich | Stand | Grenze |
| --- | --- | --- |
| Suche | 9 Arbeitgeberplattformen (Lever auch mit EU-Zugang), 6 Feeds, SearXNG, Adzuna mit eigenem Schlüssel, 31 externe Portale | Mehrseitig bis zu einer sichtbaren Obergrenze. Portale werden nur im Browser geöffnet. Recruitee verlangt laut Anbieter ab 10.02.2027 einen Token des Arbeitgebers. |
| Eigene Stellen | Von Hand, aus einem Link, aus Jobalarm-Mails, aus CSV-Tabellen | Gelesen werden nur Seiten mit `JobPosting`-Daten oder erkennbarem Board. |
| Regeln je Quelle | Tabelle mit Zugriffsart, Obergrenze, Abrufabstand, Regel-Link und Prüfdatum; Abrufabstände gelten auch nach Neustart | Die Bedingungen von 24 externen Portalen sind nicht einzeln geprüft. |
| Protokoll | Je Quelle geladen, übernommen, gefiltert mit Grund, verworfen, Dauer, Kürzung, ausgefallene Suchmaschinen | Ein Abbruch kann bis zu 20 Sekunden dauern, wenn ein Server nicht antwortet. |
| Regelbetrieb | Geplante Suche, neue, geänderte und nicht mehr gefundene Stellen | Nur bei geöffneter App. „Nicht mehr gefunden“ nur nach vollständigem Abruf eines Arbeitgeberboards. |
| Bewertung | „Passung zum Profil“ mit Punkten je Bereich, Berufe in Deutsch und Englisch, Umkreis, verneinte Kenntnisse zählen nicht, Neubewertung nach Profiländerung | Feste Regeln und Wortlisten, nicht jeder Beruf ist enthalten. Keine Erfolgswahrscheinlichkeit. |
| Arbeitsmodell | Deutsch und Englisch, auch Absagen, Tage und Prozentangaben; unklare Stellen bleiben sichtbar | Einfache Regeln, Irrtum möglich. |
| Filter | Status, Passung, Umkreis, Alter, Arbeitszeit, Vertrag, Sprache, Stufe, Quelle, Gehalt; je Profil gespeichert | Angaben „aus Text erkannt“ können falsch sein. |
| Dubletten | Gruppen über Quellen hinweg mit gemeinsamem Status, dauerhaft trennbar | Bei sehr kurzen Texten reichen übereinstimmende Angaben zu Titel, Firma und Ort. |
| Bewerbungen | 11 Status, Datum, Weg, Fundort, Kontakte, Termine, Verlauf, festgehaltene Anzeige und Fassungen, Warnung vor Doppelbewerbung, Kalenderdatei, Rückgängig | Keine Systembenachrichtigung. |
| Nachweis | Übersicht je Monat als CSV, PDF oder Word, Zahlen je Monat und Fundort | Kein amtliches Formular. |
| Unterlagen | Original als PDF oder DOCX, Entwurf je Stelle, Anschreiben, Anlagen, Mappe als eine PDF, E-Mail-Entwurf, Checkliste | Keine OCR, ein aktiver Lebenslauf je Profil. PDFs nur mit westeuropäischen Zeichen. |
| KI | Optionale Einzelanalyse und Gesprächsvorbereitung über die Responses API mit geprüften Zitaten | Keine KI-Vorschläge zum Umschreiben. Der Schlüssel gilt nur für die Sitzung. |
| Browserassistenz | Ausfüllen oder ein einzelner freigegebener Versand | [Grenzen](rust-browser.md). Nie an echten Formularen getestet. |
| Sicherung | Sichern, geprüftes Wiederherstellen, automatische Sicherung vor Formatänderungen und vor dem Löschen eines Profils, CSV-Export und -Import | Automatische Sicherungen werden nicht aufgeräumt. |
| Alte Datenbank | Import von Profilen, aktivem CV-Text, Stellen, Status, Notizen, Sperren und Boards | [Umfang](rust-desktop.md). Keine Fakten, Entwürfe, inaktiven CVs oder PostgreSQL-Daten. |
| Bedienbarkeit | Namen und Rollen für Bildschirmleser, Tastaturbedienung, Kontrast, Layout bei 200 % | Nur simuliert geprüft, nicht mit einem echten Bildschirmleser. |

**Mit der Python-Version entfallen:** Web-API und Dashboard, Docker,
PostgreSQL, Hintergrunddienst, mehrstufige KI-Vorschläge mit Planungsnotizen,
OCR, mehrere Lebenslaufversionen und Modell-Evaluation.

## Abgleich mit den Anforderungen

| ID | Stand | Offen |
| --- | --- | --- |
| A-01, A-03 | Umgesetzt | – |
| A-02 | Teilweise | Aktualisierungsdatum der Quelle sichtbar und exportierbar. Bei Lever und Ashby kann die Board-ID stehen bleiben, wenn kein Arbeitgebername hinterlegt ist. |
| A-04 | Umgesetzt | Echter Suchlauf mit dem neuen Stand. |
| A-05 | Teilweise | Bedingungen der meisten externen Portale prüfen. |
| A-06 | Umgesetzt | – |
| A-07 | Teilweise | Die Berufsliste deckt nicht alle Felder ab. |
| A-08 | Teilweise | Nur mit künstlichen Formularen geprüft. |
| A-09 | Bewusst reduziert | Kein vollständiger Bestandsimport. |
| B-01 bis B-12 | Umgesetzt | Abruf von `JobPosting`-Daten auf echten Seiten prüfen (B-06). |
| C-01 bis C-04, C-06 | Umgesetzt | Muster-PDFs angesehen. Sichtprüfung mit externen Anlagen steht aus (C-02). |
| C-05 | Teilweise | Nur ein Link zum Entgeltatlas. |

## Prüfungen

**Linux, 26.12.2026, Branch `rust/standalone-rework`**. 211 Tests bestanden, sechs optionale
Tests ausgelassen (Browser, Live-Quellen und Last). Formatierung, Clippy und Fenstertest bestanden.

- Offline-Ablauf im nativen Debug-Fenster mit Xvfb und xdotool, ohne Netzwerk und mit eigener
  Testdatenbank. Profil angelegt, „Rust“ und „Berlin“ eingegeben, Offline-Demo mit drei Treffern
  gestartet. „Rust Developer“ mit Notiz gemerkt und nach Neustart unter „Bewerbungen“ mit
  unveränderter Notiz wiedergefunden. „Frontend Engineer“ mit Alt+I ignoriert, mit Strg+Z
  zurückgenommen und den Suchverlauf mit Strg+6 geöffnet. Pfeile und Einzahl nach Korrektur geprüft.
- Anschreiben und Lebenslauf mit fiktiven Daten, Umlauten, Fettdruck und Liste als PDF ausgegeben.
  Beide Seiten mit Poppler bei 83 dpi angesehen. Die einzeln gerenderten Seiten waren pixelgleich
  mit den jeweiligen Seiten der Mappe.
- Windows-ZIP unter Linux mit Testdateien und simuliertem Programmstart geprüft. Ein unvollständiges
  ZIP wurde abgewiesen. Der Windows-Paketbau startet die entpackte EXE mit `--check-searxng`.
  Die Prüfung öffnet kein Fenster.

**Zuletzt am 26.12.2026 unter Windows** mit dem zusammengeführten Stand: 206 Tests bestanden, Clippy
ohne Befund, beide Browser-Tests in Chrome bestanden, Fenstertest der Release-Version bestanden. Die CI
hat denselben Code unter Windows und Ubuntu geprüft und beide Pakete gebaut (`1b754ef`).
**Nicht gelaufen** sind die Tests mit `live`, die echte Anbieter abrufen. Die gebauten Pakete hat noch
niemand installiert.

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

**Last** (Windows, Release, Leerlauf-Priorität, Stand 26.12.2026, Beschreibungen mit durchschnittlich 4 KB):

| | 1.500 Stellen | 10.000 Stellen |
| --- | --- | --- |
| Alle Stellen aufnehmen und bewerten | 1,4 s | 4,1 s |
| Alle Stellen nach einer Profiländerung neu bewerten | 0,25 s | 1,6 s |
| Trefferliste, erstes Bild | 57 ms | 76 ms |
| Trefferliste, Folgebilder | 1,3 ms | 7 ms |
| Textfilter, erstes Bild | 6 ms | 42 ms |

Laden und Speichern der Datenbank sind darin nicht enthalten. Neubewertung, Import und
Wiederherstellung laufen im Oberflächenthread. Bei sehr großen Beständen steht das Fenster dabei kurz
still.
**Plattformen:** Die [CI](../.github/workflows/desktop.yml) baut und prüft bei jedem Push Windows und
Ubuntu 24.04. macOS läuft nur nach Start von Hand. Maßgeblich ist das jeweilige CI-Ergebnis.
Offen sind Herausgebersignatur, Notarisierung und ein Test mit echtem Bildschirmleser.
