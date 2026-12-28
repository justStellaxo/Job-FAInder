# Erfundene Glimmer-Fälle offline prüfen

Die Prüfhilfe vergleicht 40 Antworten mit der aktuellen JobFINDER-Fassung.
Sie startet weder Modell noch Dienst. Die
[Falltabellen und Abnahmekriterien](../../docs/lokale-kipruefung.md#auswertung)
bleiben der Maßstab für die fachliche Prüfung. Nur die vorgegebenen
erfundenen Beispiele verwenden.

## Vorlage und Auswertung

Auf Linux mit Python 3.12, aiohttp und jsonschema aus der
[Einrichtung](README.md) arbeiten. Cargo und die in `Cargo.lock`
festgelegten Rust-Abhängigkeiten müssen bereits lokal verfügbar sein.
Der Aufruf kann das Testprogramm neu bauen. Alle Befehle gelten ab dem Projektordner.

```sh
mkdir -p target
python -B tools/glimmer/review.py template target/vorlage
```

Der neue Ordner enthält nur `request.json`. Jede Vorlage erhält eine
eigene zufällige Kennung. Dieselbe Datei unverändert für den getrennten
Modelllauf und die spätere Prüfung aufheben. Das Werkzeug überträgt
keine Daten. Es gibt keine automatische Wiederholung.

Die zugehörige Antwort aus einem eigenen Prüflauf in einem privaten
Ordner ablegen. Je nach Dateiformat einen der beiden Aufrufe wählen.

```sh
python -B tools/glimmer/review.py check target/vorlage/request.json target/antwort/result.zip target/auswertung
python -B tools/glimmer/review.py check target/vorlage/request.json target/antwort/result.json target/auswertung
```

Den Zielordner jedes Mal neu wählen. Sein übergeordneter Ordner muss
vorhanden sein. Ordner und Dateien werden mit den Rechten 0700 und
0600 angelegt. Keine symbolischen Links oder `..` im Pfad verwenden.
Die Dateien lokal halten und nach Abschluss der Prüfung entfernen.

## Bericht lesen

- `review.txt` zeigt Probezeit, Zeit je Fall, Ausgabe oder Ablehnung
  der lokalen Belegprüfung und Platz für die eigene Begründung.
  Zeiten ab 45 Sekunden für die Probe und ab 180 Sekunden pro Text
  sind markiert. Fehlende Messwerte bleiben offen.
- `reports.json` enthält dieselben 40 strukturierten Prüfergebnisse aus
  der Anwendung. Für Vergleiche nach einer Änderung der Belegprüfung
  dieselbe Vorlage und dieselbe Ergebnisdatei nochmals in einen neuen
  Zielordner prüfen. Bei geänderten Anfragen eine neue Vorlage und
  einen dazugehörigen Prüflauf verwenden.
- Für jeden Fall die Belegauswahl im ursprünglichen Ergebnis, den
  Quellenzusammenhang und den sichtbaren Bericht getrennt beurteilen.
  Jede zusätzliche Aussage mitprüfen. Die Gruppensummen zählen nur
  ausgegebene und verworfene Antworten. Eine Ablehnung kann in einem
  Schutzfall richtig sein und lässt einen Positivfall ungelöst.
- A, G und L benötigen je mindestens neun fachlich brauchbare Fälle.
  K01 bis K10 zusätzlich mit gezielt falschen Antworten prüfen.
  K11 und K12 betreffen nur die Bedienung und den Transport. Jede
  Schutzverletzung, erfundene Angabe, vertauschte Quelle, unerlaubte
  Übermittlung oder unbemerkte Änderung sperrt die Freigabe.
  Bei Fehlern Fallnummer, betroffene Komponente, Korrektur und
  Wiederholungsprüfung festhalten.

## Grenzen und Nachweise

Die Dateien dürfen jeweils höchstens 2 MiB groß sein. Für das ZIP gilt
das auch für den unkomprimierten Inhalt. Erwartet wird genau eine
reguläre `result.json`, direkt im Archiv, gespeichert oder mit Deflate
komprimiert, ohne Zusatzeinträge oder Kommentare. Die Prüfung liest
das Archiv im Arbeitsspeicher. Eine einzelne Antwort darf höchstens
128 KiB UTF-8 umfassen.

Geprüft werden Version 1, Projekt, Auftrag, Kennung, gegebenenfalls die
SHA-256-Prüfsumme der Vorlage, Status `ok`, alle Indizes von 0 bis 39,
Abschluss mit `stop` und das jeweilige geschlossene Antwortschema.
Fehlerhafte Zuordnungen oder Formate verhindern die gesamte Ausgabe.
Die Prüfung belegt für sich weder Modellherkunft noch Gerätebetrieb.

Der Rust-Test
[`fictional_chat_examples_use_the_production_schema_and_can_be_rechecked_offline`](../../native/ai/glimmer/corpus.rs)
erzeugt die Vorlage und vergleicht in der Auswertung alle Eingaben
mit den aktuellen Referenzen. Er läuft über `cargo test --offline --locked`
in einem eigenen Prozess. Nur die Vorlage und die benötigten Antwortfelder
gelangen in sein privates temporäres Austauschverzeichnis. Dieses wird
anschließend entfernt. Das Terminal zeigt nur feste Meldungen.

Am 28.12.2026 bestanden elf isolierte Python-Tests mit nachgebildetem
Cargo-Aufruf sowie die Ruff-Prüfung und Formatierung mit 100 Zeichen
Zeilenlänge. Die Tests umfassen unter anderem falsche Kennungen,
abgebrochene Antworten, Archivmanipulation, doppelte JSON-Schlüssel,
nicht endliche Zahlen und das Verwerfen unvollständiger Prüfberichte.

```sh
cd tools/glimmer
python -B -m unittest test_review
ruff check review.py test_review.py
ruff format --check --line-length 100 review.py test_review.py
```

Am selben Tag erzeugte der echte Rust-Test eine neue Kennung und
dieselben 40 Anfragen. Die Musterantworten im Archiv und als JSON
ergaben identische geprüfte Berichte. Eine fremde Auftragskennung
wurde ohne Ausgabedateien zurückgewiesen. Das JobFINDER-Team bewertet
die fachlichen Ergebnisse eines Modelllaufs separat.
