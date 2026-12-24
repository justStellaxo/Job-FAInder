# Arbeitsstand bei der Pause · 24.12.2026

**Auf Wunsch pausiert.** Branch `rust/standalone-rework`, Basis `0267f08`
auf `master`. Vor dieser Notiz waren 39 Dateien im Git-Index vorgemerkt.
Diese Notiz ist separat im Arbeitsverzeichnis abgelegt. Kein neuer Commit,
kein Push, kein veröffentlichter Build. Für den Branch wurde lediglich
`git push --dry-run` geprüft. Die bisherige Python-/Qt-App ist erhalten.
Alle beauftragten Subagenten haben ihre Ergebnisse geliefert.

## Was vorliegt

- [UI und Workflows des Altstands](audit-ui.md): 30 Befunde, davon 8 hoch,
  15 mittel, 7 niedrig. Der Demoablauf funktioniert. Probleme betreffen u. a.
  die Suchkriterien, ungespeicherte Entwürfe, Zeitüberschreitungen und
  den Übergang an Chrome.
- [Standalone und Backend des Altstands](audit-standalone.md): Windows-Paket
  neu gebaut und gestartet, 164 Offline-Tests bestanden. Vier P1-Befunde:
  zwei Fälle bei der CV-Löschung, unbelegte KI-Aussagen im Word-Export,
  unerwartete Firmenrecherche. Die Prüfungen verwendeten unterschiedliche
  Browserumgebungen; der Chrome-Start gelang nicht in jeder Umgebung.
  Die beiden Prüfberichte beziehen sich auf denselben Ausgangscommit.
- [Marktvergleich und Sollstand](anforderungsabgleich.md): 27 Anforderungen
  mit Abnahmekriterien, davon 9 P0, 12 P1 und 6 P2.
- [Rust-Abnahme](rust-abnahme.md): Vergleich der Funktionen und Lücken.
  Die Vorabversion umfasst eine native egui-Oberfläche, lokale SQLite-Daten,
  Suchprofile, 8 Arbeitgeberplattformen, 6 Feeds, 28 externe Portale, SearXNG,
  CV-Import und -Export, optionale OpenAI-Einzelanalyse, Status, Notizen,
  Wischentscheidungen, Browserassistenz, Sicherung und Teilimport.
- [Betrieb und Datenwechsel](rust-desktop.md) · [Browserassistenz](rust-browser.md)
  · [SearXNG-Build](../packaging/searxng/README.md).

## Was geprüft wurde

| Prüfung | Ergebnis |
| --- | --- |
| `cargo test --locked --quiet -- --include-ignored` | Letzter Lauf unter Windows x64: **55 bestanden, 0 fehlgeschlagen**. Enthält lokale Chrome-Formulare und einen öffentlichen Greenhouse-Lesezugriff. Bei der protokollierten Live-Probe lieferte Contentful 12 Stellen. |
| `cargo clippy --locked --quiet --all-targets -- -D warnings` | Erfolgreich. Rust-Code mit `cargo fmt` formatiert. |
| `cargo build --release --locked -j 5` | Erfolgreich. Lokales Programm: `target/release/jobfinder.exe`. |
| `cargo run --locked --bin jobfinder -- --smoke-test` | Temporärer Windows-Fensterstart mit Debug-Symbolen erfolgreich. Auch ein Release-Fenstertest war erfolgreich. Die letzten kleinen Änderungen danach wurden kompiliert und im Testlauf geprüft. |
| RustRover | [JobFINDER (Debug)](../.run/JobFINDER.run.xml) führt `cargo run --locked --bin jobfinder` im Projektverzeichnis aus. XML geprüft, PDB erzeugt. IDE-Debugger und Haltepunkte nicht interaktiv geprüft. |
| `py -3.12 packaging/searxng/smoke.py` | Windows-Suchdienst isoliert gestartet. JSON, Host-Prüfung, lokale Antwort und Abschaltung über stdin erfolgreich. Separate Online-Probe des Subagenten: 13 Webtreffer, Brave begrenzt. |
| `cargo run --locked --bin jobfinder -- --check-searxng` | Rust startet den Dienst und erhält über die lokale JSON-Abfrage `sum 17 25` die Antwort 42. |
| Ruff | Python-Prüfung erfolgreich. |

Die echte OpenAI-API wurde nicht belastet und es wurden keine Bewerbungen
versendet. Die übrigen Anbieter wurden überwiegend mit Testantworten geprüft.
Ein vorübergehender MSVC-Linkfehler bei überlappenden Testläufen trat bei
getrennter Wiederholung nicht mehr auf.

## Offene Schritte bei Wiederaufnahme

1. **Windows-Paket fertigstellen.** App und Dienst liegen getrennt unter
   `target/release/` und `dist/searxng/`. Das Release-Programm erwartet
   `searxng/` neben der EXE. Die Debug-Version findet den Dienst zusätzlich
   im `dist`-Ordner. `py -3.12 packaging/bundle.py` wurde noch nicht ausgeführt.
   Archiv und Prüfsumme erzeugen, anschließend aus dem entpackten Verzeichnis
   `jobfinder.exe --smoke-test` und `jobfinder.exe --check-searxng` prüfen.
   Ein vorhandenes `dist/JobFINDER/` gehört zur bisherigen Qt-Version.
2. **Funktionslücken bewerten.** Vor der Ablösung des Altstands insbesondere
   Datenübernahme und Rücksicherung, fehlende CV-Historien, OCR, Paginierung,
   externe Quellenregeln, Bildschirmleser und Lastverhalten prüfen.
   Einen vorhandenen produktiven Datenbestand ausschließlich als Kopie testen.
3. **Git und CI.** Nach Freigabe zur Fortsetzung die Notiz und den Index
   prüfen, `git diff --cached --check` wiederholen, committen und den neuen
   Branch nach `origin` pushen. Die [CI-Matrix](../.github/workflows/desktop.yml)
   für Windows, Ubuntu 24.04 und macOS ist vorbereitet. Ubuntu und macOS
   wurden bislang nicht nativ gebaut oder gestartet. Signatur und Notarisierung
   stehen aus. Keine Binärpakete, `.env` oder privaten Daten einchecken.
