# Abnahme des Rust-Umbaus

Stand: 24.12.2026. Vergleich mit `0267f08`. Die alte UI und das bisherige
Paket werden in den Prüfberichten zu [UI](audit-ui.md) und
[Standalone](audit-standalone.md) behandelt. Die neuen Abnahmekriterien
stehen im [Anforderungsabgleich](anforderungsabgleich.md).

## Entscheidung für die Einführung

Die native Version ist eine **Vorabversion für einen Einzelplatz**. Die
Anwendung einschließlich UI, lokalem Speicher, Suche, Bewertung, CV-Verarbeitung,
KI-Client und Browsersteuerung wird mit Cargo gebaut. Für die Websuche enthält
das Paket einen getrennten SearXNG-Prozess. Für die optionale Formularassistenz
wird ein installierter Chrome oder Chromium benötigt. SQLite, Grafiktreiber,
Browser und SearXNG sind eigenständige Komponenten. Die Rust-App startet weder
FastAPI noch Qt. Die bestehende Installation bis zur vollständigen Datenprüfung
behalten. Eine Umstellung aller Nutzer ist aktuell nicht freigegeben.

## Funktionsvergleich

| Bisheriger Ablauf | Rust-Stand | Grenze / Abnahme |
| --- | --- | --- |
| Start, leere Datenbank | Native Oberfläche, lokale SQLite-Datenbank, Instanzsperre | Eigener Datenpfad und eigenes Schema; keine stillen Änderungen am Altbestand. |
| Profile | Profil anlegen, auswählen und löschen; Suchbegriffe, Region, Fähigkeiten, Ausschluss, Remote/Hybrid und Quellen bearbeiten | Keine komplette Übernahme der erweiterten Profilpräferenzen. |
| Suche | 8 Arbeitgeberquellen, 6 Feeds, 28 externe Portale, SearXNG und getrennte Demo | Adaptertests decken gespeicherte Beispiele ab. Keine Garantie für Live-Erreichbarkeit, Vollständigkeit oder unveränderte Anbieterformate. Es wird die erste Antwortseite verarbeitet. |
| Quellenwahl und Verlauf | Auswahl pro Profil, Abruf im Hintergrund, Teilresultate, Abbruch zwischen Quellen, Wiederholung fehlgeschlagener Quellen | Kein separater Board-Vorschautest und keine historischen Vollkopien. Wiederholung verwendet die aktuellen Kriterien. |
| Bewertung | Nachvollziehbare Worttreffer, Region, bestätigte und manuelle Kenntnisse, Gewichtung nach verfügbaren Kriterien | Die Punktzahl ist keine Erfolgswahrscheinlichkeit. Teilwörter, Negationen und Synonyme können das Ergebnis verzerren. |
| Dubletten | URL ohne übliche Trackingparameter sowie Quelle und externe ID; Status, Notiz und Entwurf bleiben erhalten | Unterschiedliche URLs und IDs können dieselbe Vakanz mehrfach darstellen. |
| Firmen und Belege | SearXNG-Recherche pro Stelle mit Links und Auszügen, getrennt von der Modellantwort | Keine verifizierte Firmendatenbank, keine automatische Beziehungs- oder Standortanalyse. |
| CV-Import | TXT, Markdown, DOCX, Text-PDF, lokaler Kompetenzvergleich und Bestätigung | Ein aktiver Text je Profil, keine OCR, kein Originalarchiv und keine Versionsverwaltung für Fakten. |
| Anpassung und Export | Auswahl von Originalpassagen, eigener Entwurf je Stelle, Freigabe und DOCX/MD/TXT | Kein Nachbau des Originaldesigns. Die bisherige mehrstufige KI-Vorschlagsprüfung und die separaten Planungsnotizen entfallen. |
| KI | Test und Einzelanalyse über Responses API mit geprüftem Zitat, CV nur nach eigener Auswahl | Fester Anbieter, keine automatische Serienanalyse oder Modell-Evaluation. Schlüssel und Antworten nur in der Sitzung. |
| Durchsicht und Bewerbungen | Merken/Ignorieren mit Weiterschalten, manuelle Erfassung, Status, Notizen und Wiedervorlage | Schaltflächen übernehmen die Entscheidung; keine Wischgeste für Versand. Kein Kalender oder Benachrichtigungsdienst. |
| Browserübergabe | Formularprüfung, einzelne Freigabe, dauerhafte Sperre vor Öffnen, sichtbarer Browser | [Grenzen](rust-browser.md). Auch nach einer positiven Rückmeldung den Status selbst bestätigen. Keine automatischen Wiederholungen. |
| Sicherung und Übernahme | SQLite-Sicherung, transaktionaler Teilimport einer lokalen Kopie ab Schema 0008 | [Feldumfang und Rückweg](rust-desktop.md). Keine Übernahme sämtlicher Historien, Originaldateien oder PostgreSQL-Daten. |
| Web-API, Compose, Hintergrundworker | Weiter in der bisherigen Version verfügbar | Kein Bestandteil des nativen Installationspakets. |

## Sollstand nach dem Umbau

### Konsequenzen aus der Prüfung des Altstands

Die [UI-Prüfung](audit-ui.md) dokumentiert 30 Befunde, davon acht mit hoher
Priorität. Die [Standalone-Prüfung](audit-standalone.md) zeigt vier P1-Risiken.
Die Berichte überschneiden sich. Die alte Version bleibt auf ihrem Prüfstand;
die folgenden Änderungen betreffen die native Version.

- **U-01 und U-08:** Ein fehlender Browser wird vor der Reservierung erkannt.
  Ein späterer Start- oder Übertragungsfehler bleibt vorsichtshalber gesperrt.
  Ein ausgefülltes Formular ist kein bestätigter Versand.
- **U-02 und U-03:** Pflichtfilter für Titel und Region sind zuschaltbar,
  Fähigkeiten können frei für die Suche eingegeben werden. Die automatische
  Erkennung im Lebenslauf hat weiterhin einen begrenzten Wortschatz.
- **U-04 und U-05:** Der Word-Export arbeitet mit einem einzigen, direkt
  gespeicherten Entwurf. Extrahierte Seitenköpfe und Fußzeilen müssen vor
  Freigabe geprüft werden.
- **U-06 und U-07:** Der lokale Suchlauf verwendet einen Rückkanal vom
  Hintergrundthread. Die UI speichert einzelne Entscheidungen separat.
  Es gibt keine HTTP-Statusabfrage und keinen zweiten Datenbankschreiber.
  Ein Lastvergleich bei 1.500 Treffern steht aus.
- **P1 Löschung:** Die native App hält einen eigenen CV-Text je Profil,
  löscht keine hochgeladene Quelldatei und entfernt beim Löschen auch Entwürfe,
  Bestätigungen und darauf beruhende Bewertungen. Der SQLite-Test liest den
  Zustand anschließend neu ein.
- **P1 Export und Recherche:** Modellantworten bleiben außerhalb des Entwurfs.
  Nur explizit ausgewählte Originalpassagen und eigene Eingaben werden exportiert.
  Für Firmenrecherche ist ein eigener Klick nötig.

### Abgleich mit den Marktanforderungen

| ID | Stand | Noch zu prüfen oder umzusetzen |
| --- | --- | --- |
| A-01 | Teilweise | Deutsche und englische Testfälle sowie Vorrang strukturierter Angaben. Unklare Angaben im aktiven Remote-Filter gesondert anbieten. |
| A-02/03 | Teilweise | Datum, Frist, Vertrag, Sprache und manche Gehaltsangaben werden bei Verfügbarkeit übernommen. Quellenabdeckung, normalisierte Gehaltsintervalle, Mindestgehalt und persistente Ergebnisfilter fehlen. |
| A-04 | Teilweise | Lokales JSON, Fehlerfälle und Instanztest vorhanden. Webhinweise noch stärker von verifizierten Stellen trennen; ausgefallene Suchmaschinen auch im regulären Lauf ausweisen. |
| A-05 | Teilweise | Portale öffnen extern. Der Feed-Cache gilt nur im Prozess. Nutzungsbedingungen und Abruflimits je Anbieter vor einer breiten Verteilung erneut prüfen. |
| A-06/07 | Teilweise | Bestätigungen, Belege, getrennte CV-Freigabe, eigene Begriffe und deutsche UI. Semantische Richtigkeit und alle Berufsfelder sind nicht abgedeckt. |
| A-08 | Teilweise | Sperre und isolierte Browserfälle testen; keine echte Bewerbung zur Abnahme verwenden. Plattformänderungen erfordern erneute Tests mit synthetischen Formularen. |
| A-09 | Teilweise | Vor Ablösung vollständigen Migrations- und Rücksicherungstest mit repräsentativer, anonymisierter Datenkopie durchführen. |
| B-01–04 | Teilweise | Dubletten und einzelne Ablaufdaten berücksichtigt. Umkreis, Zeitplanung, Änderungsmeldungen und systematische Ablaufkontrolle offen. |
| B-05–08 | Teilweise | Manuelle Stellen, Wiedervorlage und Sicherung vorhanden. Ereignisprotokoll, Termine und Behördennachweis offen. |
| B-09–12 | Teilweise | Status ist änderbar; erweiterte Kriterien, Pagination, Undo und Hinweise auf riskante Anzeigen offen. |
| C-01–06 | Offen | Anschreiben, PDF-Ausgabe, Firmenbeobachtung, Statistiken, Gehaltsvergleich und Gesprächsvorbereitung bleiben im Soll. |

## Reproduzierbare Prüfungen

```sh
cargo fmt --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked
cargo test --locked browser::tests::offline_chrome -- --ignored
cargo test --locked sources::tests::live_greenhouse_board -- --ignored --nocapture
cargo run --locked -- --smoke-test
```

Der Browser-Test nutzt lokale Formulare mit gesperrter Übermittlung. Der
Greenhouse-Test führt einen öffentlichen Lesezugriff ohne Bewerberdaten aus.
Der Fenstertest verwendet eine temporäre Datenbank und beendet sich nach drei
Frames. Der UI-Test `click_through_offline_workflow` simuliert Klicks in egui
und öffnet den Arbeitsbereich nach dem Speichern erneut. Das Paket prüft über
`--check-searxng` den lokalen Dienst und das JSON-Format. Die CI-Matrix
definiert Builds für Windows, Ubuntu und macOS. Erst das jeweilige erfolgreiche
Build- und Testergebnis belegt die Plattformunterstützung. Signatur,
Notarisierung, Bildschirmleser, Skalierung und Last mit großen Arbeitsbereichen
brauchen eine eigene Freigabe.
