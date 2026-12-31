<p align="center">
  <img src="packaging/windows/jobfinder.png" width="64" height="64" alt="">
</p>
<h1 align="center">JobFINDER</h1>
<p align="center">
  Finde passende Stellen, bereite Bewerbungen vor und behalte deine Termine im Blick.<br>
  Für Windows, Linux und macOS. JobFINDER speichert deine Profile lokal.
</p>
<p align="center">
  <a href="#download"><strong>Download 0.4.1</strong></a> ·
  <a href="#einblicke">Bilder</a> ·
  <a href="docs/rundgang.md">Rundgang</a> ·
  <a href="docs/rust-desktop.md">Anleitung</a> ·
  <a href="CHANGELOG.md">Änderungen</a>
</p>

[![Bewerbungen in JobFINDER mit Bearbeitungsstand, Wiedervorlagen und dem nächsten Gespräch](docs/bilder/bewerbungen.png)](docs/bilder/bewerbungen.png)

Die Bilder zeigen die **neue Oberfläche** auf `master` mit erfundenen Daten.
Du kannst sie [aus dem Quellcode starten](#entwickeln). Die Downloads der
Vorabversion 0.4.1 enthalten noch die bisherige Oberfläche.

## Download

**Vor dem Update** die App schließen und den [gesamten Datenordner sichern](docs/rust-desktop.md#wechsel-auf-041).
Beim Wechsel von 0.4.0 entsteht keine automatische Sicherung.
Von 0.2.0 oder 0.1.x aus wird die Datenbank beim ersten Start umgestellt.
Danach können diese älteren Versionen den Arbeitsbereich nicht mehr öffnen.

| System | Paket 0.4.1 | Start nach dem vollständigen Entpacken |
| --- | --- | --- |
| Windows x64 | [ZIP](https://github.com/justStellaxo/Job-FAInder/releases/download/v0.4.1/JobFINDER-0.4.1-Windows-AMD64.zip) | `JobFINDER\jobfinder.exe` |
| Linux x86_64 | [TAR.GZ](https://github.com/justStellaxo/Job-FAInder/releases/download/v0.4.1/JobFINDER-0.4.1-Linux-x86_64.tar.gz) | `./JobFINDER/jobfinder` |
| macOS mit Apple Silicon | [TAR.GZ](https://github.com/justStellaxo/Job-FAInder/releases/download/v0.4.1/JobFINDER-0.4.1-Darwin-arm64.tar.gz) | `JobFINDER.app` |

Die [Vorabversion 0.4.1](https://github.com/justStellaxo/Job-FAInder/releases/tag/v0.4.1)
enthält zu jedem Archiv eine SHA-256-Prüfsumme. Die Pakete haben keine
Herausgebersignatur. Windows kann beim ersten Start warnen, macOS kann
den Start wegen fehlender Notarisierung blockieren.

**Offline ausprobieren** · Lege nach dem Start ein Suchprofil an und wähle
**Offline-Demo starten**. An drei Beispielstellen kannst du die App ohne
Konto und ohne Internet testen.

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

Öffne ein Bild in voller Größe oder begleite Lea bei ihrer
[Stellensuche in Hamburg](docs/rundgang.md).

<table>
  <tr>
    <td width="50%" valign="top">
      <strong>Rollen und Umkreis festlegen</strong><br>
      <a href="docs/bilder/suche.png"><img src="docs/bilder/suche.png" alt="Zwei Rollen und ein Umkreis von 25 km um Hamburg"></a>
    </td>
    <td width="50%" valign="top">
      <strong>Treffer vergleichen</strong><br>
      <a href="docs/bilder/treffer.png"><img src="docs/bilder/treffer.png" alt="Treffer mit Filtern, Arbeitsmodell und Passung zum Profil"></a>
    </td>
  </tr>
  <tr>
    <td width="50%" valign="top">
      <strong>Eine Stelle prüfen</strong><br>
      <a href="docs/bilder/stelle.png"><img src="docs/bilder/stelle.png" alt="Stellenbeschreibung mit Status, Passung und Notizen"></a>
    </td>
    <td width="50%" valign="top">
      <strong>Kenntnisse auswählen</strong><br>
      <a href="docs/bilder/lebenslauf.png"><img src="docs/bilder/lebenslauf.png" alt="Kenntnisse aus dem Lebenslauf mit ihren Textstellen"></a>
    </td>
  </tr>
  <tr>
    <td width="50%" valign="top">
      <strong>Aufgaben und Termine planen</strong><br>
      <a href="docs/bilder/termine.png"><img src="docs/bilder/termine.png" alt="Ein Gespräch und drei Aufgaben nach Datum sortiert"></a>
    </td>
    <td width="50%" valign="top">
      <strong>Monatsnachweis erstellen</strong><br>
      <a href="docs/bilder/nachweis.png"><img src="docs/bilder/nachweis.png" alt="Bestätigte Bewerbungen mit ihren Ergebnissen und Export als CSV, PDF oder Word"></a>
    </td>
  </tr>
</table>

## Daten und Dienste

- **Lokal arbeiten.** Stellen, Notizen und Unterlagen liegen in deinem Profil.
  Sichere den Datenordner und bewahre Exporte und Sicherungen geschützt auf.
  Du entscheidest, wann du eine Bewerbung abschickst.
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
Modellgewichte. Nach 0.4.1 ist der [Weg für Karten mit 24 GB](tools/glimmer/README.md#den-passenden-weg-finden)
hinzugekommen. Er wurde auf einer NVIDIA L4 geprüft und verwendet llama.cpp
mit DFlash-2 als Standard. Der Weg über vLLM für Blackwell-Karten
[wartet noch auf den Gerätetest](docs/lokale-kipruefung.md).

</details>

## Entwickeln

JobFINDER ist eine Desktop-App in Rust mit egui und SQLite. Mit
`cargo run --locked` startest du den abgebildeten Stand aus dem Quellcode.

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
