# Glimmers Antwortformate offline prüfen

[`check_grammar.py`](check_grammar.py) prüft, ob der Glimmer-Tokenizer
und XGrammar die erwarteten Antworten der Anwendung zulassen. Der Test
läuft lokal auf der CPU. Er startet weder ein Modell noch den Textdienst
und lädt nichts herunter. Nur die erfundenen Prüffälle verwenden.

## Voraussetzungen

- Linux mit Python 3.12. Geprüft mit aiohttp 3.14.5, jsonschema 4.26.0,
  transformers 5.27.0, tokenizers 0.23.3, xgrammar 0.2.9 und
  torch 2.14.0+cpu. Das Programm verlangt die angegebenen Versionen von
  transformers und xgrammar. vLLM und Modellgewichte sind entbehrlich.
- Ein lokaler Ordner mit `config.json`, `generation_config.json`,
  `tokenizer.json`, `tokenizer_config.json` und `chat_template.jinja` aus
  dem in [prepare.py](prepare.py) festgelegten Glimmer-Stand.
  Das Programm kopiert nur diese fünf Dateien in einen temporären
  Ordner und prüft dort ihre SHA-256-Werte vor dem Laden.
  `local_files_only=True` und `trust_remote_code=False` bleiben gesetzt.
- Eine frische [Vorlage](REVIEW.md) der Anwendung. Nur ihre Erzeugung
  benötigt Cargo und die lokal vorhandenen Rust-Abhängigkeiten.

## Ablauf

Ab dem Projektordner arbeiten. Für `target/vorlage` einen neuen Ordner
wählen. Liegt die passende Vorlage schon vor, nur den letzten Befehl
mit ihren Pfaden ausführen. `target/tokenizer` steht für den vorhandenen
Ordner mit den fünf Dateien.

```sh
mkdir -p target
python -B tools/glimmer/review.py template target/vorlage
python -B tools/glimmer/check_grammar.py --request target/vorlage/request.json --tokenizer target/tokenizer
```

Die Prüfung verwendet die Größenlimits und die Schema- und
Auftragsprüfung von [review.py](review.py) und [service.py](service.py).
Sie lässt aus der Vorlage nur die drei erwarteten geschlossenen
Antwortformate zu. Die übrigen vier Beispiele sind fest eingebaut.
Die Texte selbst gleicht erst `review.py check` mit der aktuellen
Anwendung ab.

| Format | Beispielwert oder Merkmal |
| --- | --- |
| `job_hints` ohne Lebenslauf | `company` aus vier erlaubten Kategorien, Lebenslaufzitat ist `null` |
| `job_hints` mit Lebenslauf | `match` aus sechs erlaubten Kategorien mit Lebenslaufzitat |
| `tailored_cv` | Zitate und Änderungsvorschlag |
| `probe` | `ok` ist `true` |
| `detail` | Ganzzahl und Pflichtfeld für einen Wahrheitswert oder `null` |
| `speech_revision_proposal` | `minLength`, `minItems`, Zahl zwischen 0 und 1 |
| `casting_brief` | Sieben Textmerkmale, mindestens ein Beleg und ein Wert zwischen 0 und 1 |

Für jede Anfrage erzeugt [inference.prompt](inference.py) die Eingabe
einschließlich Chatvorlage und prüft den Platz für die Antwort im
Standardkontext von 32.768 Token. Gibt die Ergebnisdatei einen kleineren
Kontext an, gilt er für die 40 JobFINDER-Aufträge und die Verbindungsprobe.
Die Prüfung vergleicht dabei die angegebenen Eingabetoken mit der Zahl aus
der tatsächlichen Chatvorlage. Die drei Partnerbeispiele sind unabhängig
davon. Für die JSON-Grammatik gilt die
Vokabulargröße aus `text_config`. Wie im JSON-Zweig des
[festgelegten vLLM-Stands](README.md) bleiben die Plätze der Spezialtoken
leer. XGrammar prüft und kompiliert jedes Schema einmal mit
`any_whitespace=True` und `separators=None` auf einem Arbeitsthread.

Jede Musterantwort muss die Schema-Prüfung des Diensts bestehen. Ein
frischer `GrammarMatcher` muss jedes Token akzeptieren, das vollständige
JSON erkennen und dann beim Stoppsignal enden. Der Test wiederholt das
für die beiden Token 200001 und 200008. Ein falscher Schlüssel muss
schon beim Einlesen scheitern.

## Optional eigene Musterantworten vergleichen

```sh
python -B tools/glimmer/check_grammar.py --request target/vorlage/request.json --tokenizer target/tokenizer --result target/antwort/result.json
```

Nur eine zugehörige `result.json` mit 40 Antworten verwenden. Nach
Prüfung der Zuordnung und des Schemas wird der unveränderte Antworttext
erneut in Token zerlegt. Bei Ablehnung zählt das Programm zusätzlich,
wie viele der Antworten nach erneuter JSON-Ausgabe mit den Feldern in
der Reihenfolge von `properties` akzeptiert werden. Dabei können sich
auch Leerzeichen und Escape-Sequenzen ändern. Werte und Listenreihenfolge
bleiben gleich. Die Diagnose ändert keine Datei. Sobald ein Original
scheitert, endet die Prüfung mit Status 1.

## Prüfbericht vom 28.12.2026

Unter Linux bestanden auf `master` alle 40 Anfragen der Rust-Vorlage
mit 566 bis 736 Eingabetoken pro Fall und insgesamt 25.772 Eingabetoken.
17 Anfragen betrafen Hinweise ohne Lebenslauf, 12 Hinweise mit
Lebenslauf und 11 Änderungspläne. Mit der Probe und den drei
Partnerbeispielen bestanden 44 positive Proben mit beiden
Stoppsignalen und 44 Gegenproben mit falschem Schlüssel. Die neun isolierten Tests und beide Ruff-Prüfungen
bestanden ebenfalls.

```sh
python -B -m unittest discover -s tools/glimmer -p test_grammar.py
ruff check tools/glimmer/check_grammar.py tools/glimmer/test_grammar.py
ruff format --check --line-length 100 tools/glimmer/check_grammar.py tools/glimmer/test_grammar.py
```

Ein separater Vergleich mit 40 vorbereiteten Antworten zeigte eine
Grenze. Alle 40 erfüllten das JSON-Schema. Die Grammatik akzeptierte
0 von 40 in der ursprünglichen Reihenfolge und 40 von 40 nach Anordnung
der Felder wie in `properties`. Bei diesem Vergleich blieben auch
Einrückung und Zeichenkodierung gleich. Für neue Musterantworten die
Felder in der Reihenfolge des übermittelten Schemas schreiben.

Das JobFINDER-Team prüft die [inhaltliche Qualität](../../docs/lokale-kipruefung.md)
und den Betrieb mit dem vorgesehenen Modell separat. Diese Prüfung
belegt weder eine tatsächliche Modellantwort noch die Einhaltung jeder
Wertgrenze durch XGrammar. Der Dienst muss jede Antwort weiter validieren.
