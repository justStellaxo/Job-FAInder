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
| Suche | 10 Arbeitgeberplattformen mit 11 Zugängen, 30 Arbeitgeber zur Auswahl, 9 Feeds, SearXNG, Adzuna mit eigenem Schlüssel, 116 externe Portale | Mehrseitig bis zu einer sichtbaren Obergrenze. Portale werden nur im Browser geöffnet. Recruitee verlangt laut Anbieter ab 10.02.2027 einen Token des Arbeitgebers. |
| Eigene Stellen | Von Hand, aus einem Link, aus Jobalarm-Mails, aus CSV-Tabellen | Gelesen werden nur Seiten mit `JobPosting`-Daten oder erkennbarem Board. |
| Regeln je Quelle | Tabelle mit Zugriffsart, Obergrenze, Abrufabstand, Regel-Link und Prüfdatum; Abrufabstände gelten auch nach Neustart | Für einen Teil der Portale fehlen belastbare Nutzungsbedingungen. |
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
| Browserassistenz | Ausfüllen oder ein einzelner freigegebener Versand | [Grenzen](rust-browser.md). Die Feldstruktur eines öffentlichen Formulars wurde geprüft. Ausfüllen ausschließlich in lokalen Tests. |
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
| A-02 | Teilweise | Aktualisierungsdatum der Quelle sichtbar und exportierbar. Bei Lever, Ashby, Personio und Pinpoint kann die Board-ID stehen bleiben, wenn kein Arbeitgebername hinterlegt ist. |
| A-04 | Umgesetzt | Einzelne Suchmaschinen können ausfallen. |
| A-05 | Teilweise | Bedingungen der meisten externen Portale prüfen. |
| A-06 | Umgesetzt | – |
| A-07 | Teilweise | Die Berufsliste deckt nicht alle Felder ab. |
| A-08 | Teilweise | Nur mit künstlichen Formularen geprüft. |
| A-09 | Bewusst reduziert | Kein vollständiger Bestandsimport. |
| B-01 bis B-12 | Umgesetzt | Vorschau und erneuter Abruf bei softgarden und Lever EU geprüft. |
| C-01 bis C-04, C-06 | Umgesetzt | Externe PDF-Anlage geprüft. Thunderbird unter Windows und Linux geprüft. Outlook und Windows-Mail offen. |
| C-05 | Teilweise | Nur ein Link zum Entgeltatlas. |

## Prüfungen

**Linux, 26.12.2026, Branch `rust/standalone-rework`**. Unter Ubuntu 26.04 bestanden
226 reguläre Rust-Tests auf `e430454`, Formatierung und Clippy. Die zwölf optionalen
Tests laufen einzeln, unter anderem für Chrome, Quellen, Dokumente und Last.

- Offline-Ablauf im nativen Debug-Fenster mit Xvfb und xdotool, ohne Netzwerk und mit eigener
  Testdatenbank. Profil angelegt, „Rust“ und „Berlin“ eingegeben, Offline-Demo mit drei Treffern
  gestartet. „Rust Developer“ mit Notiz gemerkt und nach Neustart unter „Bewerbungen“ mit
  unveränderter Notiz wiedergefunden. „Frontend Engineer“ mit Alt+I ignoriert, mit Strg+Z
  zurückgenommen und den Suchverlauf mit Strg+6 geöffnet. Pfeile und Einzahl nach Korrektur geprüft.
- Anschreiben und Lebenslauf mit fiktiven Daten, Umlauten, Fettdruck und Liste als PDF ausgegeben.
  Beide Seiten mit Poppler bei 83 dpi angesehen. Die einzeln gerenderten Seiten waren pixelgleich
  mit den jeweiligen Seiten der Mappe.
- Vierseitige Mappe einschließlich externer Anlage und Entwurf mit Thunderbird unter Linux
  [geprüft](dokumentenpruefung.md). Öffentliche [Board- und Feedabrufe](quellenpruefung.md)
  mit neutralen Daten, keine Bewerbung. Die lokale Websuche und der GitHub-Versionsvergleich
  lieferten echte Antworten.
- Der [Linux-Pakettest](../packaging/linux/smoke.py) entpackt das Archiv in einen frischen Ordner,
  prüft SearXNG aus einem anderen Arbeitsverzeichnis und erstellt im X11-Fenster ein Profil per
  Maus und Tastatur. Er hinterlegt einen Demo-Zeitplan in der Testdatenbank und prüft nach zwei
  Neustarts genau einen Lauf mit drei gespeicherten Treffern. Der ältere Stand mit minütlicher
  Prüfung verpasste das kurze Testfenster. `e430454` bestand unter Ubuntu 24.04 und 26.04
  mit Xvfb und Softwaregrafik. Ein nativer Wayland-Test steht aus.
- Im entpackten Linux-Paket zu `e430454` wurden zusätzlich „rust“ und „berlin“ eingegeben,
  die Offline-Demo gestartet und anschließend die Startquellen aktiviert. Nach dem Neustart
  blieben die drei Demo-Treffer, beide Eingaben, SearXNG und alle neun Feeds gespeichert.
  Beim Aktivieren der Startquellen wurde keine Suche ausgelöst.
- Unter Windows öffnet der [Pakettest](../packaging/windows/smoke.py) die entpackte EXE
  mit einer für den Test bereitgestellten Mesa-Laufzeit. Der
  [Lauf zu 7ce5d5c](https://github.com/justStellaxo/Job-FAInder/actions/runs/52019760242)
  prüfte das minimierte Fenster und die gespeicherten Demo-Treffer. Die Grafikbibliotheken
  des Testrechners sind kein Bestandteil des ZIP.
- Im [Plattformlauf zu e430454](https://github.com/justStellaxo/Job-FAInder/actions/runs/52020820462)
  bestanden unter Windows und Ubuntu jeweils 226 reguläre Tests und zwei zusätzliche
  Chrome-Tests. Der Oberflächentest `click_through_offline_workflow` klickt in egui durch
  die Profilanlage, die Demo, Merken, Ignorieren und Bewerbungen. Er prüft die Merkliste
  nach dem Neustart und öffnet jede Hauptansicht.
- Die Chrome-Tests prüfen ausschließlich lokale Formulare. Die Feldkombination aus einer
  öffentlich aufrufbaren Lever-Stelle wurde lokal nachgebildet. Der zweite Upload und
  die Sicherheitsabfrage blieben unangetastet. Externe Formulare erhielten keine Daten.

```sh
cargo fmt --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked
cargo test --locked browser:: -- --ignored
# Mindestabstände vor Wiederholung beachten, insbesondere Remotive (6 Stunden).
cargo test --locked live_sources -- --ignored --nocapture
cargo test --locked live_employer_choices -- --ignored --nocapture
cargo test --locked live_pinpoint_board -- --ignored --nocapture
cargo test --locked live_version_check -- --ignored --nocapture
cargo test --locked live_searxng_pages -- --ignored --nocapture
cargo test --release --locked ui::load -- --ignored --nocapture
cargo run --locked -- --smoke-test
# Ubuntu 24.04 oder neuer mit Xvfb, xauth, python3-xlib und genau einem Linux-Archiv in dist/
xvfb-run -a /usr/bin/python3 packaging/linux/smoke.py
```

`browser::` braucht Chrome oder Chromium und nutzt nur lokale, künstliche
Formulare. Die Tests mit `live` rufen öffentliche Schnittstellen ohne
Bewerberdaten ab. `--smoke-test` arbeitet mit einer temporären Datenbank und
beendet sich nach drei Bildern.

## Paketprüfung und Freigabe

Der [Abhängigkeitscheck](https://github.com/justStellaxo/Job-FAInder/actions/runs/52018979864)
bestand mit den dokumentierten Ausnahmen für die Build-Abhängigkeit `quick-xml 0.30`.
Der [Entwurf zu e430454](https://github.com/justStellaxo/Job-FAInder/actions/runs/52020846747)
wurde als unveröffentlichte Vorabversion `v0.1.0` erstellt. Beide Archive ließen sich nach
dem Hochladen mit den beigefügten SHA-256-Dateien verifizieren. Der entpackte Linux-Inhalt
war bytegleich mit den Dateien aus dem separaten Plattformlauf. In der anonymen
Versionsabfrage blieb der Entwurf unsichtbar.

Am 26.12.2026 wurde [v0.1.0](https://github.com/justStellaxo/Job-FAInder/releases/tag/v0.1.0)
als öffentliche Vorabversion freigegeben. Die sechs Dateien und ihre SHA-256-Werte
wurden vor der Freigabe abgeglichen. Der Tag verweist auf `e430454` und liegt in der
Historie von `master`. Die anonyme API lieferte anschließend alle sechs Downloadlinks.
Die Versionsprüfung meldete „Version 0.1.0 ist aktuell.“

Unter macOS auf Apple Silicon bestand der [Paketbau zu f3b1d7e](https://github.com/justStellaxo/Job-FAInder/actions/runs/52018977052)
nach Wiederholung eines Jobs, dem GitHub zunächst keinen Runner zuordnen konnte.
Der [Lauf zu e430454](https://github.com/justStellaxo/Job-FAInder/actions/runs/52021234353)
bestand ebenfalls mit 226 regulären Tests, beiden Chrome-Tests, Clippy, dem Fensterstart,
SearXNG und dem Paketbau. Das Archiv für Apple Silicon wurde nach Prüfung der
SHA-256-Datei, der Versionsangabe und der ausführbaren Programme separat demselben
Entwurf hinzugefügt. Alle drei Pakete enthalten den gleichen Rust-Quellstand.

Die macOS-App nutzt eine Ad-hoc-Signatur. Die [Signierung mit Zertifikat](signierung.md)
wurde mit simulierten Werkzeugen geprüft.

## Lastmessungen

**Last** (Windows, Release, Leerlauf-Priorität, Stand 26.12.2026, Beschreibungen mit durchschnittlich 4 KB):

| | 1.500 Stellen | 10.000 Stellen |
| --- | --- | --- |
| Alle Stellen aufnehmen und bewerten | 1,4 s | 4,1 s |
| Alle Stellen nach einer Profiländerung neu bewerten | 0,25 s | 1,6 s |
| Trefferliste, erstes Bild | 57 ms | 76 ms |
| Trefferliste, Folgebilder | 1,3 ms | 7 ms |
| Textfilter, erstes Bild | 6 ms | 42 ms |

**Last unter Ubuntu 26.04, Stand e430454**. Wegen der Speichergrenzen lief die
vorhandene Debug-Testdatei mit einem Testthread und niedrigster Priorität.
Das Profil hatte fünf Kenntnisse und die Beschreibungen waren durchschnittlich 4 KB groß.
Die Zeiten sind wegen der fehlenden Optimierung nicht mit dem Windows-Release vergleichbar.

| Vorgang | 1.500 Stellen | 10.000 Stellen |
| --- | ---: | ---: |
| Aufnehmen und bewerten | 2,74 s | 15,56 s |
| Erneut abrufen, aus lokalen Testdaten | 2,78 s | 18,30 s |
| Nach Profiländerung neu bewerten | 0,79 s | 5,27 s |
| Trefferliste, erstes Bild | 234 ms | 267 ms |
| Trefferliste, Folgebild | 1,10 ms | 1,19 ms |
| Textfilter, erstes Bild | 46 ms | 301 ms |

Laden und Speichern der Datenbank sind darin nicht enthalten. Neubewertung, Import und
Wiederherstellung laufen im Oberflächenthread. Bei sehr großen Beständen steht das Fenster dabei kurz
still.

Die [CI](../.github/workflows/desktop.yml) baut und prüft Windows und Ubuntu 24.04
bei Codeänderungen. Reine Änderungen der Abnahmeberichte lösen keinen Paketbau aus.
macOS läuft nach Start von Hand. Maßgeblich ist das jeweilige CI-Ergebnis.
Offen sind Herausgebersignatur, Notarisierung und ein Test mit echtem Bildschirmleser.
