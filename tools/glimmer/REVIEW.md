# Erfundene Glimmer-Fälle offline prüfen

Die Prüfhilfe vergleicht 40 Antworten mit der aktuellen JobFINDER-Fassung.
Die Standardprüfung braucht weder Modell noch Dienst. Mit `--loopback`
lässt sich ein abgeschlossener Prüflauf zusätzlich über einen
vorübergehenden lokalen Testdienst nachspielen. Die
[Falltabellen und Abnahmekriterien](../../docs/lokale-kipruefung.md#auswertung)
bleiben der Maßstab für die fachliche Prüfung. Nur die vorgegebenen
erfundenen Beispiele verwenden.

## Einmal auf dem eigenen Gerät messen

Dieser optionale Schritt misst den vLLM-Weg mit NVFP4 (auf einer
Blackwell-Karte weiterhin offen) und benötigt die vollständige
[Einrichtung mit vLLM](README.md#einmalige-einrichtung),
die vorhandenen Glimmer-Gewichte und die lokal verfügbaren Rust-Abhängigkeiten.
Für den 24-GB-Weg mit llama.cpp, INT4 `Q4_K` und DFlash-2 (15 Entwurfstoken,
Vorgabe; abschaltbar mit `--no-dflash`) liegt bereits die
[L4-Messung vom 31.12.2026](../../docs/lokale-kipruefung.md#messung-des-dienstes-und-von-dflash-2-auf-einer-l4-am-31122026)
vor.
Er ist für einen eigenen Linux-Rechner mit geeigneter NVIDIA-Grafikkarte
gedacht. Den regulären Textdienst vorher beenden. Im Projektordner
die eingerichtete Python-Umgebung aktivieren und ein neues Ziel wählen.

```sh
. .venv/bin/activate
mkdir -p target
python -B tools/glimmer/measure.py --run-local target/messung
```

Der Befehl erzeugt die Vorlage und die öffentliche Verbindungsprobe
direkt aus der App. Er vergleicht beide mit den vorab festgelegten
Prüfsummen. Andere Texte, Stellen oder Profile können nicht angegeben
werden. Ohne die vollständige Option `--run-local` startet kein Modell.
Dieser Schritt lädt keine Gewichte herunter. Er reserviert den lokalen
Anschluss des Diensts, nimmt aber keine Verbindungen an.

- Bei mehreren Karten für `CUDA_VISIBLE_DEVICES` vorab genau eine
  vollständige GPU-Kennung wählen. Dadurch lassen sich Verbrauch und
  Rückgabe derselben Karte zuordnen. Die Kennung steht in keinem Bericht.
- Ein separater Prozess lädt das Standardprofil mit 32.768 Token. Er
  bearbeitet die Probe und genau 40 Beispiele nacheinander. Für Probe
  und Text gelten jeweils weniger als 45 bzw. 180 Sekunden einschließlich
  Prüfung der Antwort. Das Zeitbudget ab Start des Modellprozesses
  beträgt 15 Minuten, einschließlich Reserve für das Beenden und die
  Speicherprüfung. Rust-Vorbereitung und anschließende Auswertung
  liegen außerhalb dieser Messzeit. Strg+C oder das Schließen des
  Terminals bricht ab.
- Die Messung endet beim ersten Fehler. Eine abgebrochene oder erzwungen
  beendete Rechnung liefert keine erfolgreiche Ergebnisdatei. Meldet
  das Werkzeug eine ungeklärte Freigabe, vor der nächsten Nutzung die
  Prozesse und den freien Grafikspeicher prüfen. Es gibt keine automatische
  Wiederholung oder Ausweichanfrage.
- Im Zielordner liegen nach Erfolg `probe.json`, `request.json` und
  `result.json`. Unter `auswertung` stehen die unten beschriebenen
  Berichte. Das Fachurteil in einer **Kopie** von `review.txt` ergänzen,
  damit die Prüfsumme des Originals erhalten bleibt.

Unter `telemetry` stehen die Gerätebezeichnung, Treiberversion,
Modellprofil, Programmstände, gemessene Kapazität, Zeiten und
Rückgabewerte. Die Speicherwerte sind in Bytes angegeben.
`sampled_process_peak_bytes` ist der höchste gemeinsam beobachtete
Verbrauch der eigenen Rechenprozesse. Der Zielabstand der Stichproben
beträgt 0,25 Sekunden. Kürzere Spitzen können fehlen. `minimum_free_bytes`
betrifft die ganze Karte und damit auch andere Anwendungen.
Für die Freigabe müssen die eigene Prozessgruppe beendet und die
zugehörige Belegung verschwunden sein. Gegenüber dem Start dürfen
höchstens 256 MiB weniger frei sein. Die Prüfung wartet bis zu fünf
Sekunden auf die Aktualisierung der Treiberwerte.

Scheitert nur die anschließende Auswertung, die gespeicherten
Antworten erneut prüfen. Dabei ist kein Modell nötig.

```sh
python -B tools/glimmer/review.py check target/messung/request.json target/messung/result.json target/nachpruefung
```

Diese Messung prüft die direkte Texterzeugung. Für die zusätzliche
[Prüfung der lokalen Verbindung](#über-die-lokale-verbindung-nachprüfen)
kannst du `--loopback` ergänzen. Das prüft die Übermittlung der gespeicherten
Antworten. Bedienung, gemeinsamer Betrieb der Anwendungen und fachliche
Freigabe bleiben eigene Prüfungen.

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
eigene zufällige Kennung. Für jeden neuen Modelllauf eine neue Vorlage
erzeugen. Dieselbe Datei unverändert für den getrennten
Modelllauf und die spätere Prüfung aufheben. Das Werkzeug überträgt
keine Daten. Es gibt keine automatische Wiederholung.

Die Vorlage allein erzeugt keine Modellantworten. Die zugehörigen
40 Antworten aus einem getrennten Lauf in einem privaten Ordner
ablegen. Die Auswertung unterstützt höchstens 32.768 Kontexttoken.
Ein Durchlauf mit vorgegebenen Antworten prüft die Verarbeitung
in der App und belegt keine Modellrechnung. Je nach Dateiformat
einen der beiden Aufrufe wählen.

```sh
python -B tools/glimmer/review.py check target/vorlage/request.json target/antwort/result.zip target/auswertung
python -B tools/glimmer/review.py check target/vorlage/request.json target/antwort/result.json target/auswertung
```

Den Zielordner jedes Mal neu wählen. Sein übergeordneter Ordner muss
vorhanden sein. Ordner und Dateien werden mit den Rechten 0700 und
0600 angelegt. Keine symbolischen Links oder `..` im Pfad verwenden.
Die Dateien lokal halten und nach Abschluss der Prüfung entfernen.

## Über die lokale Verbindung nachprüfen

Für den vollständigen Verbindungsweg bei der Auswertung die Option
`--loopback` ergänzen. Auch hier einen neuen Ausgabeordner wählen.

```sh
python -B tools/glimmer/review.py check --loopback target/vorlage/request.json target/antwort/result.zip target/verbindung
```

Der Textdienst verwendet einen freien Anschluss auf `127.0.0.1` und
einen zufälligen Testzugang, den der Testprozess einmal über die
Standardeingabe erhält. Der Prüflauf braucht keinen eigenen Zugang und
kein Modell. Nach der festen Verbindungsprobe sendet der Rust-Client
die 40 erfundenen Anfragen in der ursprünglichen Reihenfolge. Der
Testdienst vergleicht jede Anfrage mit der geprüften Vorlage und liefert
die zugehörige Antwort aus dem vorliegenden Ergebnis zurück. Die
sichtbaren Inhalte und Ablehnungsgründe müssen mit der direkten Prüfung
übereinstimmen. Fehlt eine Antwort oder stimmt die Zuordnung nicht, gibt
es keinen Bericht. Nach dem Lauf wird der Testdienst geschlossen.

Diese Prüfung misst keine Inferenz. Die Zeiten im Bericht stammen aus
dem ursprünglichen Lauf. Auch die Probe des Testdienstes verwendet eine
vorbereitete Antwort.

## Bericht lesen

- `review.txt` zeigt Probezeit, Zeit je Fall, Ausgabe oder Ablehnung
  der lokalen Belegprüfung und Platz für die eigene Begründung.
  Zeiten ab 45 Sekunden für die Probe und ab 180 Sekunden pro Text
  sind markiert. Fehlende Werte und Nullmessungen zählen als unbekannt.
  Bei einer Diagnose in mehreren Abschnitten muss die längste angegebene
  Probe mit dem angegebenen Maximum übereinstimmen. Die Auswertung nennt
  die Anzahl der Abschnitte. Sie unterscheidet pro Gruppe Textzeit
  und Einhaltung beider Fristen. Die Zeiten stammen aus der Datei.
  Sie werden beim Nachspielen nicht erneut gemessen.
- Gibt es `segments` mit `validated_cases`, muss jeder Abschnitt
  seine fertigen Fälle benennen. Leere Listen kennzeichnen Abschnitte
  ohne Ergebnis. Alle 40 Fälle müssen genau einmal zugeordnet sein.
  Eine abgebrochene Teilrechnung kann bereits fertige Einzelantworten
  enthalten. Deren Zuordnung muss mit den angegebenen Positionen
  übereinstimmen. Bei `continued_from` und `completed` zählt die
  Position in der gesamten Vorlage. Null abgeschlossene Fälle können
  als `completed: 0` angegeben werden. Ein abgebrochener Gesamtauftrag
  oder ein laut Datei noch laufender Prozess wird abgewiesen.
  Ohne Fallzuordnung bleibt die zugehörige Probe bei mehreren
  Abschnitten unbekannt.
- `reports.json` enthält dieselben 40 strukturierten Prüfergebnisse aus
  der Anwendung. Für Vergleiche nach einer Änderung der Belegprüfung
  dieselbe Vorlage und dieselbe Ergebnisdatei nochmals in einen neuen
  Zielordner prüfen. Bei geänderten Anfragen eine neue Vorlage und
  einen dazugehörigen Prüflauf verwenden.
- `evidence.json` ordnet der Vorlage die Kennung, den Prüfzeitpunkt in
  UTC und den Prüfweg zu. SHA-256-Prüfsummen beziehen sich auf die
  Vorlage, das Archiv, falls vorhanden, die entpackte Ergebnisdatei,
  beide Ausgaben, die festgelegten Fälle und die beteiligten Quelldateien.
  Je Fall enthält der Nachweis die Prüfsummen von Eingabe und Antwort,
  die Entscheidung der App sowie `deadline` für die Antwort und
  `probe_deadline` für die zugehörige Probe. `empty_segments` zählt
  die Abschnitte ohne fertigen Fall und bleibt ohne Zuordnung leer.
  `omitted_edits` zählt ausgelassene Vorschläge, `shortened_edits`
  die lokal aus dem Original gekürzten unter den verbliebenen
  Vorschlägen. Beide Angaben entfallen bei null. Der Nachweis enthält
  keine Eingabetexte. Die Herkunftsangabe aus der Datei bleibt unbestätigt.
  Auch bei angegebener Grafikkarte bleibt `device_verified` falsch.
  Die Prüfsummen erlauben Vergleiche. Für den Gerätebeleg braucht es
  zusätzlich die Messungen und die Bestätigung der Freigabe desselben Laufs.
- Für jeden Fall die Belegauswahl im ursprünglichen Ergebnis, den
  Quellenzusammenhang und den sichtbaren Bericht getrennt beurteilen.
  Jede zusätzliche Aussage mitprüfen. Bei teilweise verworfenen
  Lebenslaufänderungen zeigt der Bericht die Anzahl der ausgelassenen
  Vorschläge. Eine brauchbare Änderung kann neben einer unbelegten
  stehen. Die Gruppensummen zeigen getrennt, welche Antworten die App
  ausgibt und wie viele rechtzeitig eintrafen. Eine Ablehnung kann in einem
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
mit den aktuellen Referenzen. Für die Prüfsumme des Referenzabschnitts
gelten LF und CRLF als gleich. Die nachgestellten Zeilenenden innerhalb
der Lebenslaufbeispiele bleiben erhalten. Da die Reihenfolge der Eigenschaften die
Antwortgrammatik beeinflussen kann, müssen die kompakten Eingaben
einschließlich der Schlüsselreihenfolge übereinstimmen. Das gilt auch
bei der direkten Prüfung. Der Test läuft über `cargo test --offline --locked`
in einem eigenen Prozess. Nur die Vorlage und die benötigten Antwortfelder
gelangen in sein privates temporäres Austauschverzeichnis. Dieses wird
anschließend entfernt. Das Terminal zeigt nur feste Meldungen
und bei einer fehlerhaften Einzelantwort die lokale Fallnummer. Ein
vertauschter Inhalt bei passend gebliebenen Indizes und passendem
Schema kann erst beim fachlichen Quellenvergleich auffallen.

Am 28.12.2026 bestanden 29 isolierte Python-Tests mit nachgebildetem
Cargo-Aufruf sowie die Ruff-Prüfung und Formatierung mit 100 Zeichen
Zeilenlänge. Die Tests umfassen unter anderem falsche Kennungen,
abgebrochene Antworten, Archivmanipulation, doppelte JSON-Schlüssel,
nicht endliche Zahlen und das Verwerfen unvollständiger Prüfberichte.
Liegen Fortschrittsmeldungen sowohl für den gesamten Auftrag als auch
für das Modell vor, müssen beide zum Abschluss passen. Widersprüche bei
Probe, Kontextgröße, Zeitmessung, Fortschritt oder Abbruch sperren die
Auswertung. Sind Tokenzahlen der Probe angegeben, müssen sie auf beiden
Ebenen übereinstimmen. Für die Antwort sind 1 bis 64 Token erlaubt. Die
Eingabe muss einschließlich der reservierten 64 Token in den Kontext
passen. Die Prüfsumme der beteiligten Quelldateien umfasst auch die
Erkennung von Verneinungen im Lebenslauf.

```sh
cd tools/glimmer
python -B -m unittest test_review
ruff check review.py test_review.py
ruff format --check --line-length 100 review.py test_review.py
```

Bei der zusätzlichen Prüfung über die lokale Verbindung waren
`reports.json` und `review.txt` für alle 40 Musterantworten bytegleich
mit der direkten Prüfung. Eine vertauschte Reihenfolge, ein veränderter
Datentyp und eine doppelte Anfrage verhindern die Abnahme.

Am selben Tag erzeugte der echte Rust-Test eine neue Kennung und
dieselben 40 Anfragen. Die Musterantworten im Archiv und als JSON
ergaben identische geprüfte Berichte. Eine fremde Auftragskennung
wurde ohne Ausgabedateien zurückgewiesen. Das JobFINDER-Team bewertet
die fachlichen Ergebnisse eines Modelllaufs separat.
