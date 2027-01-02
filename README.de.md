<p align="center">
  <img src="packaging/windows/jobfinder.png" width="72" height="72" alt="">
</p>
<h1 align="center">JobFINDER</h1>
<p align="center"><a href="README.md">English</a> &nbsp; · &nbsp; <strong>Deutsch</strong></p>
<p align="center">
  Finde passende Stellen und behalte jede Bewerbung bis zum Gespräch im Blick.<br>
  Windows · Linux · macOS
</p>
<p align="center">
  <a href="#download"><strong>Download 0.5.0</strong></a> &nbsp; · &nbsp;
  <a href="#einblicke">Automatik entdecken</a> &nbsp; · &nbsp;
  <a href="docs/automatik-rundgang.md">Rundgang</a> &nbsp; · &nbsp;
  <a href="docs/rust-desktop.md">Handbuch</a>
</p>

[![Fünf Bewerbungen im Profil Design Hamburg. Neben jedem Status stehen der nächste Termin oder die nächste Aufgabe.](docs/bilder/automatik/bewerbungen.png)](docs/bilder/automatik/bewerbungen.png)

<p align="center">
  <sub>Vorschau der neuen Oberfläche mit Beispieldaten · <a href="docs/rundgang.md">So sieht Version 0.5.0 aus</a></sub>
</p>

## Sprache

Im Entwicklungsstand startet JobFINDER auf Deutsch, wenn dein System Deutsch als
bevorzugte Sprache meldet. Sonst startet es auf Englisch. Wähle auf der Startseite
oder unter **Einstellungen → Sprache** zwischen **System**, **English** und **Deutsch**.
Die Auswahl gilt sofort für alle Profile auf diesem Gerät und bleibt nach dem
Neustart erhalten. Bestehende Texte und Stellenanzeigen bleiben im Original.

## Download

Die **Vorabversion 0.5.0** kannst du ohne Konto nutzen. Die Sprachauswahl, die neue Oberfläche und die
[Automatik](#einblicke) gibt es bisher [im Quellcode](#entwickeln).

| System | Paket 0.5.0 | Start nach dem vollständigen Entpacken |
| --- | --- | --- |
| Windows x64 | [ZIP](https://github.com/justStellaxo/Job-FAInder/releases/download/v0.5.0/JobFINDER-0.5.0-Windows-AMD64.zip) | `JobFINDER\jobfinder.exe` |
| Linux x86_64 | [TAR.GZ](https://github.com/justStellaxo/Job-FAInder/releases/download/v0.5.0/JobFINDER-0.5.0-Linux-x86_64.tar.gz) | `./JobFINDER/jobfinder` |
| macOS mit Apple Silicon | [TAR.GZ](https://github.com/justStellaxo/Job-FAInder/releases/download/v0.5.0/JobFINDER-0.5.0-Darwin-arm64.tar.gz) | `JobFINDER.app` |

Zum Ausprobieren lege ein Profil an und wähle **Offline-Demo starten**.
Die drei Beispielstellen kannst du ohne Internet testen.

**Vor dem Update** schließe die App und [sichere den gesamten Datenordner](docs/rust-desktop.md#wechsel-auf-050).

<details>
<summary>Versionswechsel, Prüfsummen und Startwarnungen</summary>

Beim Wechsel von 0.4.0 oder 0.4.1 entsteht keine automatische Sicherung.
Von 0.2.0 oder 0.1.x aus wird die Datenbank beim ersten Start umgestellt.
Danach können diese älteren Versionen den Arbeitsbereich nicht mehr öffnen.

Die Pakete sind unsigniert. Windows kann beim ersten Start warnen, macOS kann
den Start blockieren. Auf der [Downloadseite mit Prüfsummen](https://github.com/justStellaxo/Job-FAInder/releases/tag/v0.5.0)
findest du zu jedem Archiv die passende SHA-256-Datei.

</details>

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

## Einblicke

**46 Anzeigen geprüft. Drei neu. Zwei passen zu Lea.**

Lea sucht eine Stelle im Produktdesign rund um Hamburg. JobFINDER prüft ihre
gespeicherten Suchen im Hintergrund. Unter **Heute** sieht sie, welche Stellen
zu ihr passen und welche ihrer Kenntnisse in der Anzeige gefragt sind.

[![Die Tagesansicht zeigt zwei passende Stellen, die Gründe für die Auswahl und die Aktionen Ignorieren, Merken und Bewerbung vorbereiten.](docs/bilder/automatik/heute.png)](docs/bilder/automatik/heute.png)

Unter **Einstellungen → Automatik**
kannst du einzelne Suchen freigeben, auch für mehrere Profile. Auf Wunsch läuft
die Suche bei geschlossenem Fenster weiter. Unter Windows kann sie schon bei
der Anmeldung starten.

- **Treffer auswählen.** Mit *Merken* und *Ignorieren* kannst du künftige Empfehlungen im jeweiligen Profil beeinflussen.
- **Unterlagen vorbereiten.** Ein Klick erstellt Entwürfe für Anschreiben und Lebenslauf. Du prüfst die Texte und entscheidest über den Versand.
- **Antworten zuordnen.** JobFINDER erkennt Jobalarme, Einladungen und Absagen in einem freigegebenen lokalen Ordner mit EML-Dateien. Dein Mailpasswort bleibt bei dir.

<p align="center">
  <a href="docs/bilder/automatik/treffer.png"><img width="49%" src="docs/bilder/automatik/treffer.png" alt="Treffer nach Rolle und Umkreis filtern und die Passung vergleichen"></a>
  <a href="docs/bilder/automatik/termine.png"><img width="49%" src="docs/bilder/automatik/termine.png" alt="Das nächste Gespräch und drei Aufgaben in zeitlicher Reihenfolge"></a>
</p>
<p align="center">
  <a href="docs/automatik-rundgang.md"><strong>Leas Stellensuche in sechs Bildern</strong></a> &nbsp; · &nbsp;
  <a href="docs/rust-desktop.md#automatik-im-entwicklungsstand-nach-050">Automatik einrichten</a> &nbsp; · &nbsp;
  <a href="CHANGELOG.md">Alle Änderungen</a>
</p>

## Daten und Dienste

- **Lokal arbeiten.** Stellen, Notizen und Unterlagen liegen in deinem Profil.
  Sichere den Datenordner und bewahre Exporte und Sicherungen geschützt auf.
  Für die Stellensuche brauchst du kein JobFINDER-Konto.
- **Online suchen.** Wähle [öffentliche Stellenlisten](docs/feeds.md),
  [Arbeitgeber](docs/arbeitgeber.md) oder [Portale im Browser](docs/portale.md).
  Für die Websuche ist SearXNG im Paket enthalten. Der lokale Dienst auf
  `127.0.0.1` gibt Suchbegriffe an Suchmaschinen weiter. Die
  [Anleitung zur Suche](docs/rust-desktop.md#stellen-finden) beschreibt den Datenfluss.
- **KI ist optional.** Für Stellenanalyse, Gesprächsfragen und
  [Änderungsvorschläge am Lebenslauf](docs/rust-desktop.md#lebenslauf-mit-ki-anpassen)
  kannst du [Glimmer auf deinem Rechner](tools/glimmer/README.md) oder
  OpenAI mit eigenem, kostenpflichtigem API-Schlüssel nutzen. Bei einer
  Anfrage an OpenAI erhält der Dienst die Stellenanzeige und nur mit deiner
  Zustimmung auch den vollständigen Lebenslauftext samt darin enthaltenen
  Kontaktdaten. Vorschläge für den Lebenslauf prüfst du einzeln.

<details>
<summary>Glimmer unter Linux einrichten</summary>

Glimmer benötigt eine NVIDIA-Grafikkarte, eine separate Laufzeit und
Modellgewichte. Ab 0.5.0 ist der [Weg für Karten mit 24 GB](tools/glimmer/README.md#den-passenden-weg-finden)
enthalten. Er wurde auf einer NVIDIA L4 geprüft und verwendet llama.cpp
mit DFlash-2 als Standard. Der Weg über vLLM für Blackwell-Karten
[wartet noch auf den Gerätetest](docs/lokale-kipruefung.md).

</details>

## Entwickeln

JobFINDER ist eine Desktop-App in Rust mit egui und SQLite. Für die neue
Oberfläche und die Automatik starte den Entwicklungsstand mit einer aktuellen
stabilen Rust-Version im Projektordner.

```sh
cargo run --locked
```

[Automatik und Abnahmetests](docs/automatik.md) · [Projektstand](docs/aufgaben.md) · [Lizenz](#lizenz)

<details>
<summary>Entwicklungsumgebung, Tests und Paketbau</summary>

```sh
cargo fmt --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked
```

Öffne in RustRover das Projektverzeichnis und wähle **JobFINDER (Debug)**.
Die geteilte [Run-Konfiguration](.run/JobFINDER.run.xml) startet
`cargo run --locked --bin jobfinder`.

Der Cargo-Build allein enthält die App. Für die Websuche in der Entwicklung
[SearXNG bauen](packaging/searxng/README.md), dann findet die Debug-Version es
unter `dist/searxng/`. Alternativ in den Einstellungen eine eigene lokale
SearXNG-Adresse mit JSON-Unterstützung eintragen.

### Paket bauen

Die folgenden Schritte laufen auf dem jeweiligen Zielsystem mit CPython 3.12.
Unter Windows kannst du `python` durch `py -3.12` ersetzen.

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

</details>

<details>
<summary>Projektstruktur, Prüfberichte und frühere Versionen</summary>

| Ordner | Inhalt |
| --- | --- |
| `native/` | Oberfläche, Suche, Bewertung, Speicher, Lebenslauf, KI und Browser |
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
- [Ablauf vom Einstieg zum Nachweis](docs/weiterentwicklung.md) und [Prüfung der 172 Kriterien](docs/abnahme-kriterien.md)

### Frühere Python-Version

Die früheren Web- und Qt-Anwendungen wurden entfernt. Ihr letzter Stand ist Commit `0267f08`.
Ihre Unterlagen liegen unter [`docs/archiv/`](docs/archiv/), die Prüfberichte zu
[UI](docs/audit-ui.md) und [Standalone](docs/audit-standalone.md) beschreiben
ebenfalls diesen alten Stand. Eine alte Datenbank lässt sich in den
Einstellungen teilweise importieren.

</details>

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
