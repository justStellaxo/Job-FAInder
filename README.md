# JobFINDER

Desktop-App für die persönliche Stellensuche: Quellen durchsuchen, Treffer
bewerten, Unterlagen erstellen und Bewerbungen verfolgen. Geschrieben in Rust
mit egui und SQLite. Alle Daten liegen lokal. **Vorabversion.**

Die App braucht weder Webserver noch Docker oder API-Schlüssel. Nur die
Websuche nutzt ein fremdes Programm: SearXNG liegt mit eigener Python-Laufzeit
im Paket, läuft als getrennter Prozess auf `127.0.0.1` und startet nur bei Bedarf.

Die **Vorabversion 0.1.2** bietet [50 Arbeitgeber](docs/arbeitgeber.md),
zehn Stellenfeeds einschließlich [Karriere.NRW](docs/feeds.md) und
[116 externe Portale](docs/portale.md). Die Portale öffnen sich auf Klick im Browser.

Die [Einzelprüfung](docs/abnahme-kriterien.md) nennt für alle 172 Anforderungen
die Tests, Entscheidungen und noch offenen Prüfungen. Die
[Änderungsliste](CHANGELOG.md) beschreibt auch den Wechsel von älteren Versionen.

## Vorabversion 0.1.2 herunterladen

| System | Paket | Start nach dem vollständigen Entpacken |
| --- | --- | --- |
| Windows x64 | [ZIP](https://github.com/justStellaxo/Job-FAInder/releases/download/v0.1.2/JobFINDER-0.1.2-Windows-AMD64.zip) | `JobFINDER\jobfinder.exe` |
| Linux x86_64 | [TAR.GZ](https://github.com/justStellaxo/Job-FAInder/releases/download/v0.1.2/JobFINDER-0.1.2-Linux-x86_64.tar.gz) | `./JobFINDER/jobfinder` |
| macOS mit Apple Silicon | [TAR.GZ](https://github.com/justStellaxo/Job-FAInder/releases/download/v0.1.2/JobFINDER-0.1.2-Darwin-arm64.tar.gz) | `JobFINDER.app` |

Die [Release-Seite](https://github.com/justStellaxo/Job-FAInder/releases/tag/v0.1.2)
enthält die zugehörigen SHA-256-Dateien. Die Pakete haben keine Herausgebersignatur.
macOS verwendet eine Ad-hoc-Signatur ohne Notarisierung. Beim Start sind
Sicherheitswarnungen oder eine Blockierung möglich. Für den ersten Test ein
Profil anlegen und **Offline-Demo starten** wählen. Bestehende Daten vor einem
Wechsel [sichern](docs/rust-desktop.md).

## Entwickeln

```sh
cargo run --locked
cargo test --locked
cargo build --locked --release
```

**RustRover:** Das Projektverzeichnis öffnen und **JobFINDER (Debug)** auswählen.
Die geteilte [Run-Konfiguration](.run/JobFINDER.run.xml) startet
`cargo run --locked --bin jobfinder`.

Der Cargo-Build allein enthält die App. Für die Websuche in der Entwicklung
[SearXNG bauen](packaging/searxng/README.md), dann findet die Debug-Version es
unter `dist/searxng/`. Alternativ in den Einstellungen eine eigene lokale
SearXNG-Adresse mit JSON-Unterstützung eintragen.

## Paket bauen

Auf dem jeweiligen Zielsystem mit CPython 3.12 (unter Windows ggf. `py -3.12`
statt `python`):

```sh
cargo build --locked --release
python packaging/searxng/build.py
python packaging/searxng/smoke.py
python packaging/bundle.py
```

Archiv und Prüfsumme liegen danach unter `dist/`. Python ist nur zum Bauen
nötig, nicht zum Starten.

Windows und Linux sind feste Testplattformen. GitHub Actions prüft sowohl
die Rust-App als auch den Betrieb aus dem entpackten Archiv. Den
[macOS-Bau](.github/workflows/desktop.yml) startet man separat.
Die Option `create_draft` im selben Workflow erzeugt für Windows und Linux
einen unveröffentlichten Vorabentwurf zur Version in `Cargo.toml`.
Die Veröffentlichung bleibt manuell. Für den lokalen Paketbau gibt es eine
[Anleitung zu Signierung und Notarisierung](docs/signierung.md).

Laufen auf einem Windows-Rechner noch andere Programme mit Vorrang, baut
[`quiet.ps1`](packaging/windows/quiet.ps1) mit niedrigster Priorität und zwei Jobs.

## Aufbau

| Ordner | Inhalt |
| --- | --- |
| `native/` | Die App: Oberfläche, Suche, Bewertung, Speicher, Lebenslauf, KI, Browser |
| `packaging/` | Paketbau und SearXNG-Dienst |
| `docs/` | Bedienung, Abnahme, Prüfberichte |

- [Bedienung, Daten und Sicherung](docs/rust-desktop.md)
- [Arbeitgeber](docs/arbeitgeber.md), [Pinpoint](docs/boards.md), [weitere Feeds](docs/feeds.md), [Adzuna](docs/adzuna.md) und [externe Portale](docs/portale.md)
- [Quellenprüfung](docs/quellenpruefung.md) und [Dokumentenprüfung](docs/dokumentenpruefung.md)
- [Jobalarme](docs/jobalarmpruefung.md), [Berufsbezeichnungen](docs/berufspruefung.md) und [Linux mit Orca](docs/screenreaderpruefung.md)
- [Formularprüfung](docs/formularpruefung.md) und [lokale Abnahme mit eigenen Testdaten](docs/lokale-abnahme.md)
- [Bewerbungsassistenz und Grenzen](docs/rust-browser.md)
- [Funktionsstand und Prüfungen](docs/rust-abnahme.md)
- [Aufgabenliste](docs/aufgaben.md) und [Änderungen](CHANGELOG.md)
- [Anforderungen und Marktvergleich](docs/anforderungsabgleich.md)

## Lizenz

Copyright (C) 2026 justStellaxo

JobFINDER ist freie Software unter der
[GNU Affero General Public License](LICENSE), Version 3 oder nach Wahl jeder
späteren Version (`AGPL-3.0-or-later`). Es gibt **keine Gewährleistung**.
Wer eine veränderte Fassung weitergibt oder über ein Netzwerk anbietet, muss
deren Quellcode bereitstellen. SearXNG und die Rust-Bibliotheken behalten ihre
eigenen Lizenzen. Für die bisherigen Pakete der Reihe 0.1.x gibt es zwei
[ergänzende Schriftlizenzen für Hack und Emoji Icon Font](docs/schriftlizenzen-0.1.txt).
Bei neu gebauten Paketen stehen sie in `licenses/rust-crates.txt`. Die Ortsdaten in
`native/data/places.zip` stammen von [GeoNames](https://www.geonames.org)
([CC BY 4.0](https://creativecommons.org/licenses/by/4.0/)) und wurden gekürzt.

## Frühere Python-Version

Die Web- und Qt-App wurde entfernt. Ihr letzter Stand ist Commit `0267f08`.
Ihre Unterlagen liegen unter [`docs/archiv/`](docs/archiv/), die Prüfberichte zu
[UI](docs/audit-ui.md) und [Standalone](docs/audit-standalone.md) beschreiben
ebenfalls diesen alten Stand. Eine alte Datenbank lässt sich in den
Einstellungen teilweise importieren.
