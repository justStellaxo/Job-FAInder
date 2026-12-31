# JobFINDER

Mit JobFINDER suchst du Stellen, vergleichst Angebote, bereitest Unterlagen
vor und behältst Bewerbungen und Termine im Blick. Die Desktop-App speichert
deine Profile lokal. Sie ist in Rust mit egui und SQLite geschrieben.

## Vorabversion 0.4.0 herunterladen

**Beim Wechsel von 0.2.0 oder 0.1.x** die bisherige App schließen und den
[gesamten Datenordner sichern](docs/rust-desktop.md#wechsel-auf-040).
Die neue Version aktualisiert die Datenbank beim ersten Start. Danach
kann die ältere App diesen Arbeitsbereich nicht mehr öffnen.

| System | Paket | Start nach dem vollständigen Entpacken |
| --- | --- | --- |
| Windows x64 | [ZIP](https://github.com/justStellaxo/Job-FAInder/releases/download/v0.4.0/JobFINDER-0.4.0-Windows-AMD64.zip) | `JobFINDER\jobfinder.exe` |
| Linux x86_64 | [TAR.GZ](https://github.com/justStellaxo/Job-FAInder/releases/download/v0.4.0/JobFINDER-0.4.0-Linux-x86_64.tar.gz) | `./JobFINDER/jobfinder` |
| macOS mit Apple Silicon, **noch 0.2.0** | [TAR.GZ](https://github.com/justStellaxo/Job-FAInder/releases/download/v0.2.0/JobFINDER-0.2.0-Darwin-arm64.tar.gz) | `JobFINDER.app` |

Auf der [Release-Seite](https://github.com/justStellaxo/Job-FAInder/releases/tag/v0.4.0)
findest du die Pakete für Windows und Linux und ihre SHA-256-Prüfsummen.
Für macOS gibt es 0.4.0 noch nicht, dort bleibt es bei
[0.2.0](https://github.com/justStellaxo/Job-FAInder/releases/tag/v0.2.0). Die Pakete haben keine Herausgebersignatur.
Windows kann beim ersten Start warnen, macOS kann den Start wegen fehlender
Notarisierung blockieren.

## In Vorbereitung: 0.4.1

Die Downloads oben enthalten 0.4.0. Version 0.4.1 ist noch nicht öffentlich.
Sie unterscheidet im Lebenslauf besser zwischen eigenen Kenntnissen und bloßen
Erwähnungen, erkennt mehr Wünsche in Stellenanzeigen, bricht Anfragen an
OpenAI sofort ab und reagiert beim Schreiben schneller. Die
[Änderungsliste](CHANGELOG.md) nennt alle Einzelheiten.

## Neu in 0.4.0

Diese Version enthält auch alles aus dem nie veröffentlichten Entwurf 0.3.0.

- **Suche.** Sie beginnt mit Rolle und Ort. Enter oder Komma legt einzelne
  Begriffe an, das × entfernt sie. Die Zielregion gilt auch für Remote-Stellen.
  Die Websuche filtert erkannte Trefferlisten und Indeed-Links aus.
- **Profil und Lebenslauf.** Du kannst dein [eigenes Profil einfügen](docs/rust-desktop.md#eigenes-profil-einfügen).
  Der Vergleich mit der Anzeige unterscheidet genauer, was du kannst, was
  du nur erwähnst und was sich widerspricht.
- **KI auf Wunsch.** Sie hilft bei der Stellenanalyse, bei Gesprächsfragen und
  bei [Änderungen am Lebenslauf](docs/rust-desktop.md#lebenslauf-mit-ki-anpassen).
  Jede Änderung prüfst du einzeln. Du wählst zwischen OpenAI mit eigenem,
  kostenpflichtigem Schlüssel und [Glimmer auf deinem Rechner](docs/rust-desktop.md#glimmer-auf-diesem-rechner).

Glimmer braucht Linux, eine starke NVIDIA-Grafikkarte und eine
[getrennte Einrichtung](tools/glimmer/README.md). Nach 0.4.1 gibt es einen
auf einer NVIDIA L4 geprüften Weg für
[Karten mit 24 GB](tools/glimmer/README.md#den-passenden-weg-finden)
(llama.cpp mit DFlash-2 als Standard). Der vLLM-Weg für Blackwell-Karten
ist [noch nicht auf einem Gerät geprüft](docs/lokale-kipruefung.md). Alles
andere funktioniert auch ohne KI.
Die [Änderungsliste](CHANGELOG.md) nennt alle Neuerungen.

## Neu in 0.2.0

Die weiße Oberfläche ordnet die Suche, die Anzeige und die nächsten Schritte
neu. Du kannst mehrere Suchen je Profil speichern, direkt zu einem Entwurf
zurückkehren und fehlende Angaben aus dem Monatsnachweis ergänzen.
Zur Auswahl stehen [88 Arbeitgeber](docs/arbeitgeber.md),
[zehn öffentliche Stellenlisten](docs/feeds.md) und
[116 Portale für den Browser](docs/portale.md).

![Bewerbungen unter Linux mit drei fiktiven Stellen, einer offenen Aufgabe, einem Gespräch und einem ungeklärten Versand](docs/bilder/bewerbungen-0.2.0.png)

Zum Ausprobieren reicht ein Profil und **Offline-Demo starten**. Für die App
brauchst du keinen Webserver, kein Docker und keinen Zugangsschlüssel.
Für die Websuche liegt SearXNG mit eigener Python-Laufzeit im Paket.
Der Dienst startet bei Bedarf auf `127.0.0.1`. Die [Anleitung](docs/rust-desktop.md)
erklärt, welche Suchangaben an welche Dienste gehen.

Der [Ablauf vom Einstieg zum Nachweis](docs/weiterentwicklung.md) und
die [Einzelprüfung aller 172 Anforderungen](docs/abnahme-kriterien.md)
dokumentieren die Ziele und Tests.

<details>
<summary>Hinweise, falls du noch 0.1.2 verwendest</summary>

- Fülle Bewerbungsformulare von Hand aus. Die bisherige Assistenz kann
  trotz abweichendem Stellentitel Daten eintragen und beim Absenden
  offene Fragen oder Einwilligungen übersehen. Prüfe eine Versandsperre
  immer in dem Profil, in dem die Bewerbung begonnen wurde.
- Wenn ein Profil unlesbar ist, kann auch eine als erfolgreich gemeldete
  Sicherung für die App unbrauchbar sein. Lösche in diesem Fall kein Profil.
  Beende die App und bewahre den ganzen Datenordner samt Sicherungen auf.
- Starte die App nach einem Profilwechsel oder nach dem Entfernen eines
  Zugangsschlüssels neu. „Rückgängig“ kann sonst alte Eingaben wieder einfügen.
- Schalte geplante Suchen vor dem Ändern von Suchbegriffen und dem Löschen
  von Profilen aus. Wiederhole eine fehlgeschlagene Suche nur, wenn die
  damaligen Dienste deine aktuellen Suchbegriffe erhalten dürfen.
- Vergleiche Titel und Firma vor einer Bewerbung, besonders wenn mehrere
  Stellen dieselbe Internetadresse verwenden.

</details>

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
nötig, nicht zum Starten. Das Linux-Paket enthält zusätzlich fünf lesbare
Python-Dateien des optionalen [Glimmer-Dienstes](tools/glimmer/README.md).
Modell und Laufzeit gehören nicht dazu.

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
| `tools/glimmer/` | Optionaler lokaler KI-Dienst für Linux und seine Prüfungen |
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
