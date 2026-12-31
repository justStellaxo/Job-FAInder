# Glimmer auf dem eigenen Rechner

Dieser optionale Textdienst gehört zu [JobFINDER ab Version 0.4.0](../../docs/rust-desktop.md#glimmer-auf-diesem-rechner).
Er ist für einen vertrauenswürdigen Linux-Rechner mit geeigneter
NVIDIA-Grafikkarte vorgesehen. Die Modellgewichte sind separat erhältlich.
[Prüfstand und offene Gerätenachweise](../../docs/lokale-kipruefung.md)
vor der Verwendung beachten. Zuerst mit erfundenen Daten arbeiten.
Modell und vorgeschlagene Änderungen können fehlerhaft sein.
Die Programmdateien stehen unter derselben Lizenz wie JobFINDER. Modell und
Laufzeit haben eigene Lizenzen.

**Vor dem Herunterladen prüfen:**

- Es gibt zwei Wege, Glimmer zu betreiben. Welcher passt, hängt von der
  Karte ab. Die [Vorprüfung](#den-passenden-weg-finden) sagt es dir vor
  dem großen Download. Der Dienst wechselt nie von selbst.

  | | llama.cpp (`--engine llama`) | vLLM (`--engine vllm`, Vorgabe) |
  | --- | --- | --- |
  | Karte | NVIDIA ab Compute Capability 7.5, zum Beispiel L4 | NVIDIA Blackwell (10.x, 12.0 oder 12.1) |
  | Freier Grafikspeicher | rund 19,8 GiB mit DFlash-2 (Vorgabe), rund 17,2 GiB mit `--no-dflash` (bei einer Karte mit 24 GB) | mindestens rund 25 GiB |
  | Download | 18,4 GB samt Laufzeit und DFlash-2 (16,5 GB mit `--no-dflash`) | 19,3 GB, dazu mehrere GB für die Laufzeit |
  | Modell | Muse Glimmer 1.5 INT4 (`Q4_K`) | Muse Glimmer 1.5 NVFP4 |
  | Langer Kontext | nein | auf Wunsch |

- Den Weg mit llama.cpp gibt es erst nach Version 0.4.1. Auf einer
  NVIDIA L4 (Treiber 580.82.07) hat der Dienst am 31.12.2026 alle 40
  festen Testanfragen mit DFlash-2 (15 Entwurfstoken), Antwort- und
  Prefill-Abbruch sowie das saubere Beenden bestanden. Eine Antwort dauerte
  im Median 1,75 Sekunden. In einem getrennten Vergleich mit je 60 Fällen
  sank der Median mit DFlash-2 von 3,98 auf 1,64 Sekunden, die Spitze im
  Grafikspeicher stieg von 15.126 auf 17.396 MiB
  ([Messbericht](../../docs/lokale-kipruefung.md#messung-des-dienstes-und-von-dflash-2-auf-einer-l4-am-31122026)).
  Offen bleiben der vLLM-Weg auf einer Blackwell-Karte und der gemeinsame
  Mehrprojektbetrieb.
- Der Dienst läuft nur unter Linux. Das Linux-Paket ab 0.4.0 enthält
  seine Programmdateien im Ordner `tools/glimmer`. Die Laufzeit und das
  Modell sind nicht dabei. Beides lädst du erst mit den Befehlen unter
  [Einrichten mit llama.cpp](#einrichten-mit-llamacpp) oder
  [Einmalige Einrichtung](#einmalige-einrichtung) (vLLM).

## Den passenden Weg finden

Beide Wege brauchen Linux x86-64, Python 3.12, `uv` und den
NVIDIA-Treiber. Öffne ein Terminal im entpackten Ordner `JobFINDER` oder
im Projektordner. Die ersten Befehle laden nur zwei kleine Pakete.

```sh
uv venv --seed --python 3.12 .venv
. .venv/bin/activate
uv pip install aiohttp==3.14.5 jsonschema==4.26.0
python tools/glimmer/serve.py --engine llama --check-device
```

Besteht deine Karte, geht es unter
[Einrichten mit llama.cpp](#einrichten-mit-llamacpp) weiter. Die Prüfung
rechnet standardmäßig mit DFlash-2; reicht der freie Speicher nur ohne
DFlash-2 (zum Beispiel auf einer 20-GB-Karte), nennt die Meldung
`--no-dflash`. Hast du eine
Blackwell-Karte mit mehr als 24 GB, nennt die Meldung bei einer Ablehnung
auch den Weg mit vLLM. Er steht unter
[Voraussetzungen für vLLM](#voraussetzungen-für-vllm). Umgekehrt nennt die
Vorprüfung von vLLM bei einer Ablehnung (ohne `--long-context`) den Weg mit
llama.cpp, sobald System, Karte, Treiber und Speicher dafür passen – etwa
auch auf einer großen Blackwell-Karte, solange Torch und vLLM dort noch
nicht eingerichtet sind. Bei mehreren Karten wählst du eine mit
`CUDA_VISIBLE_DEVICES` und ihrer Nummer aus `nvidia-smi`.

## Einrichten mit llama.cpp

Dieser Weg braucht weder Torch noch vLLM. Nötig sind ein aktuelles Linux
x86-64 mit mindestens glibc 2.38 und `GLIBCXX_3.4.32` (zum Beispiel ab
Ubuntu 24.04 oder Debian 13), der NVIDIA-Treiber 570 oder neuer sowie die
Systembibliotheken OpenSSL 3, zlib, zstd und libgomp. Die Vorprüfung
(`--check-device`) prüft System, Karte, Treiber und freien Speicher vor dem
Download. Der folgende Befehl lädt einmalig 18,4 GB (mit `--no-dflash`
16,5 GB ohne die Entwurfsdatei) und prüft alles.

```sh
python tools/glimmer/prepare.py --engine llama --download
python tools/glimmer/serve.py --engine llama --project jobfainder --minutes 15
```

- Geladen werden `Muse-Glimmer-1.5-30B-INT4-Q4_K.gguf` und die zugehörige
  DFlash-2-Datei aus
  [Metas festgelegtem Stand](https://huggingface.co/meta-models/Muse-Glimmer-1.5-30B-GGUF/tree/916bf4e6737f6e99751310a7d4c569f21da516aa)
  sowie das fertige Programm
  [llama.cpp b13743](https://github.com/ggml-org/llama.cpp/releases/tag/b13743)
  mit den Bibliotheken von CUDA 12.8. Meta hat diese 4-Bit-Fassung vom
  vollen Modell aus trainiert und
  [empfiehlt sie für Karten vor Blackwell](https://huggingface.co/meta-models/Muse-Glimmer-1.5-30B/blob/main/GETTING_STARTED.md).
  [Lizenz](https://huggingface.co/meta-models/Muse-Glimmer-1.5-30B-GGUF/blob/916bf4e6737f6e99751310a7d4c569f21da516aa/LICENSE)
  und [Nutzungshinweise](https://huggingface.co/meta-models/Muse-Glimmer-1.5-30B-GGUF/blob/916bf4e6737f6e99751310a7d4c569f21da516aa/USAGE_POLICY.md)
  beachten. Glimmer ist für Erwachsene vorgesehen. Für die
  CUDA-Bibliotheken gelten die Bedingungen von NVIDIA.
- Die Dateien liegen in `~/.cache/jobfinder-glimmer`, mit gesetztem
  `XDG_CACHE_HOME` dort im Ordner `jobfinder-glimmer`. Zum Entfernen den
  Ordner löschen. Ein unterbrochener Download geht beim nächsten Aufruf
  weiter. Ohne `--download` prüft `prepare.py --engine llama` nur die
  vorhandenen Dateien.
- Auch bei jedem Start prüft der Dienst Modell und Programm ohne Internet
  anhand der festen Prüfsummen. Danach müssen alle Schichten auf der Karte
  liegen und mindestens 10 Prozent des Grafikspeichers, wenigstens 2 GiB,
  frei bleiben. Sonst startet er nicht.
- DFlash-2 (15 Entwurfstoken) ist auf dem llama.cpp-Weg standardmäßig an
  (`--dflash` bleibt kompatibel, `--no-dflash` schaltet es ab). Es schlägt
  mehrere Token auf einmal vor, das Modell prüft jedes davon. Auf einer
  NVIDIA L4 verkürzte es die Antworten im Median von 3,98 auf 1,64 Sekunden
  (73,3 statt 15,7 Token/s) bei 2.270 MiB zusätzlichem Grafikspeicher
  (17.396 statt 15.126 MiB Spitze). Reicht der freie Speicher nur ohne
  DFlash-2 (rund 17,2 GiB statt 19,8 GiB), `--no-dflash` beim Prüfen,
  Laden und Starten angeben.
- llama.cpp ist nur über eine Datei in einem privaten Ordner erreichbar,
  nicht über das Netz. Seine Meldungen werden nicht gespeichert. Wird der
  Dienst beendet oder abgebrochen, endet auch llama.cpp.
- Der Kontext umfasst immer 32.768 Token. `--long-context` gibt es hier
  nicht.

Die Bedienung ist auf beiden Wegen gleich, siehe
[Für eine Sitzung starten](#für-eine-sitzung-starten). Nach einem Wechsel
des Wegs verlangt die App eine neue Verbindungsprobe.

## Voraussetzungen für vLLM

- Linux x86-64, Python 3.12 und `uv`. Der ausgewählte vLLM-Build verwendet
  Torch 2.14.0 mit CUDA 13.2. Die [NVIDIA-Versionshinweise](https://docs.nvidia.com/cuda/archive/13.2.0/cuda-toolkit-release-notes/)
  nennen die passenden Treiber. Der Dienst prüft die CUDA-Fähigkeit und den
  freien Speicher beim Start. Für dieses Profil kommen Grafikkarten
  mit Compute Capability 10.x, 12.0 oder 12.1 infrage. Die
  [NVFP4-Unterstützung dieses vLLM-Stands](https://github.com/vllm-project/vllm/blob/96f243f7f58e699c4436ebfd12fb717364585951/vllm/v1/attention/backends/flashinfer.py#L831-L887)
  hängt von der Kartenfamilie ab. Selbst eine vollständig freie Karte mit
  24 GiB verfehlt das Mindestbudget. Für das Standardprofil liegt die
  rechnerische Untergrenze inklusive Reserve bei rund 24,58 GiB, für
  den langen Kontext bei 26,48 GiB. Dabei ist der gesamte Speicher
  als frei angenommen. Der tatsächliche Bedarf kann höher liegen.
  Auf einem Rechner ohne passende GPU bleibt JobFINDER ohne KI nutzbar.
- [Muse Glimmer 1.5 NVFP4](https://huggingface.co/meta-models/Muse-Glimmer-1.5-30B-NVFP4/tree/10be8b0abc62ea899ac715f7d9ad29517b203604)
  und [DFlash-2-Assistent](https://huggingface.co/meta-models/Muse-Glimmer-1.5-30B-NVFP4-assistant/tree/29586efd3008f8df8f0c6fd573ec283e3cd85e43)
  belegen zusammen rund 19,3 GB auf dem Datenträger. Die Laufzeit, ihr
  Zwischenspeicher und Arbeitsdateien benötigen weiteren Platz.
  [Lizenz](https://huggingface.co/meta-models/Muse-Glimmer-1.5-30B-NVFP4/blob/10be8b0abc62ea899ac715f7d9ad29517b203604/LICENSE)
  und [Nutzungshinweise](https://huggingface.co/meta-models/Muse-Glimmer-1.5-30B-NVFP4/blob/10be8b0abc62ea899ac715f7d9ad29517b203604/USAGE_POLICY.md)
  sowie die [Lizenz](https://huggingface.co/meta-models/Muse-Glimmer-1.5-30B-NVFP4-assistant/blob/29586efd3008f8df8f0c6fd573ec283e3cd85e43/LICENSE)
  und [Hinweise zum Assistenten](https://huggingface.co/meta-models/Muse-Glimmer-1.5-30B-NVFP4-assistant/blob/29586efd3008f8df8f0c6fd573ec283e3cd85e43/USAGE_POLICY.md)
  beachten. Glimmer ist für Erwachsene vorgesehen. Nur eigene oder zur
  Verarbeitung freigegebene Texte eingeben. Die Funktion dient der
  eigenen Bewerbung. Sie trifft keine Personalentscheidungen.

## Einmalige Einrichtung

Dieser Abschnitt richtet den Weg mit vLLM ein. Für llama.cpp genügt
[Einrichten mit llama.cpp](#einrichten-mit-llamacpp). App und Dienst müssen auf beiden Wegen aus demselben Stand kommen. Beim Entpacken und
beim Start der App wird der Dienst weder eingerichtet noch gestartet.

**Mit dem Linux-Paket ab 0.4.0.** App und Dienst passen bereits zusammen.
Öffne ein Terminal im entpackten Ordner `JobFINDER`. Dort liegt auch
der Ordner `tools`. Alle Befehle unten gelten für diesen Ordner. Nach einem
Wechsel auf ein neueres Paket richtest du die Laufzeit im neuen Ordner
noch einmal ein.

**Mit dem Quelltext.** Lade ihn herunter und starte daraus die App. Dafür
brauchst du Rust und Cargo, wie unter [Entwickeln](../../README.md#entwickeln)
beschrieben. Öffne das Terminal danach immer in diesem Projektordner.

```sh
git clone https://github.com/justStellaxo/Job-FAInder.git
cd Job-FAInder
cargo run --locked --bin jobfinder
```

Prüfe in beiden Fällen, ob du in der App unter **Einstellungen** die Auswahl
**Glimmer auf diesem Rechner** siehst. In 0.2.0 und älteren Downloads fehlt sie.

Nutze für die Einrichtung ein zweites Terminal im selben Ordner.
Die folgenden Befehle laden Pakete und Modellgewichte.
Der [ausgewählte vLLM-Stand](https://github.com/vllm-project/vllm/pull/75696)
enthält Anpassungen für Glimmer 1.5. Die Installation verwendet das
[offizielle Paket](https://wheels.vllm.ai/96f243f7f58e699c4436ebfd12fb717364585951/vllm/)
mit fester Prüfsumme. Die Einmalinstallation benötigt Internetzugriff.

```sh
uv venv --seed --python 3.12 --allow-existing .venv
. .venv/bin/activate
wheel='https://wheels.vllm.ai/96f243f7f58e699c4436ebfd12fb717364585951/vllm-0.36.0rc1.dev912%2Bg96f243f7f-cp311-abi3-manylinux_2_28_x86_64.whl#sha256=60df92aad21edb530d2a1a37ac36c61cd11e88e0fdf34c526659fcdb7c874dd0'
uv pip install --torch-backend=cu132 "$wheel" transformers==5.27.0 aiohttp==3.14.5 jsonschema==4.26.0
uv pip check
python tools/glimmer/serve.py --check-device
```

Die Vorprüfung braucht weder Modell noch Zugang. Sie prüft die lokale
Torch-Version, CUDA, die Kartenfähigkeit und das Speicherbudget, bindet
keinen Anschluss und beendet sich sofort wieder. Für die optionale
Langkontextprüfung `--long-context` ergänzen. Strg+C beendet die
Vorprüfung mit Status 130. Die Verfügbarkeit der Rechenkerne und die
übrigen Paketstände sind damit noch offen. Erst der Dienststart prüft
unter anderem die genauen Versionen von vLLM, Transformers und XGrammar
sowie `flashinfer-python`, `flashinfer-cubin` und `flashinfer-jit-cache`
in Version 0.7.7. Nach bestandener Vorprüfung die Rechenkerne und die
beiden Modellstände laden.

```sh
vllm download-kernels
python tools/glimmer/prepare.py --download
```

`prepare.py` ruft genau die festgelegten öffentlichen Stände ohne
Anmeldung ab. Ohne `--download` prüft es nur vorhandene Dateien.
Auch bei jedem Start prüft der Dienst die sechs Gewichtsdateien,
den Tokenizer, die Chatvorlage, die Modellkonfigurationen und die
Lizenz- und Nutzungstexte beider Stände. Bei fehlenden Dateien,
abweichenden Prüfsummen oder fehlenden vorinstallierten Rechenkernen
bricht der Start ab. Für strukturierte Antworten verlangt der Dienst
XGrammar 0.2.9 und prüft nach dem Laden die dafür gewählte Einstellung
sowie den für die Modellinstanz gewählten Speicheranteil.

Für eine optionale [Messung mit 40 erfundenen Beispielen](REVIEW.md#einmal-auf-dem-eigenen-gerät-messen)
den Dienst ausgeschaltet lassen. Der Messbefehl prüft die festgelegten
Texte in einem eigenen, zeitlich begrenzten Prozess. Er benötigt den
Quelltext und ist nicht im Linux-Paket enthalten.

## Für eine Sitzung starten

```sh
. .venv/bin/activate
python tools/glimmer/serve.py --project jobfainder --minutes 15
```

Für den Weg mit llama.cpp `--engine llama` ergänzen. Der Dienst nennt den
aktiven Weg beim Start und in jeder Antwort.

Das zweite Terminal für die Dauer der Sitzung offen lassen.
Einen zufälligen lokalen Zugang mit 24 bis 512 druckbaren ASCII-Zeichen
ohne Leerzeichen aus dem Passwortmanager verwenden. Er darf nicht mit
`sk-` beginnen. Das Terminal fragt
verdeckt danach. In JobFINDER unter **Einstellungen** → **Glimmer auf
diesem Rechner** denselben Zugang eingeben. Über **Glimmer testen**
erst die Verbindung prüfen. Weder der lokale Dienst noch die App
speichern das Zugangswort in einer Datei. Keinen OpenAI-Schlüssel
verwenden. Bei jedem neuen Start erneut eingeben.

- Der Dienst hört ausschließlich an `127.0.0.1:8000`. Nach 15 Minuten
  Bereitschaft oder mit Strg+C endet er. Der einstellbare Zeitraum
  beträgt für alle Projekte 4 bis 60 Minuten. Die gemeinsame Probe erfordert noch
  228 Sekunden für den Verbindungstest, eine Auswertung und das
  Beenden. Für weitere Texte müssen noch 183 Sekunden bleiben.
  Andernfalls meldet der Dienst `session_ending` mit HTTP 429. Die App
  verlangt nach dem nächsten Start wieder eine Verbindungsprobe.
  Für die manuelle Einrichtung sind 15 Minuten sinnvoll. Bei vier
  Minuten bleiben zu Beginn nur zwölf Sekunden zum Start der Probe.
- Weitere erlaubte Projekte lassen sich durch wiederholtes `--project`
  ergänzen. Jedes Projekt braucht einen eigenen Zugang. Es läuft immer
  höchstens eine Anfrage. Pro Projekt darf eine weitere auf ihren Platz
  warten. Die Wartezeit zählt zur Frist von 45 Sekunden für die Probe
  und 180 Sekunden für eine Auswertung. Eine erfolgreiche Probe
  reserviert keinen Platz für den nächsten Auftrag.
- Der Dienst unterstützt Text über `POST /v1/chat/completions`, die
  Modellkennung `glimmer-local`, ein geschlossenes JSON-Schema und jeweils
  eine vollständige Antwort. `GET /v1/models` und `GET /v1/capabilities`
  melden die tatsächlichen Textfunktionen. Jede Anfrage benötigt
  `Authorization: Bearer` mit dem Projektzugang, `X-Project` und eine frische
  UUID der Version 4 in `X-Request-ID`. Bilder, Werkzeuge, Streaming und
  gespeicherte Dialoge sind in dieser Ausführung deaktiviert.
- Die erfolgreiche Antwort enthält `X-Glimmer-Profile` mit Modellstand,
  Laufzeit, Cache und Textformat. Es gibt genau zwei feste Profile, eines
  je Weg. Die App nimmt keine anderen an. `X-Glimmer-Context`
  nennt die Gesamtzahl der Token. `X-Glimmer-Session` enthält eine
  zufällige UUID je Projekt und Dienststart. JobFINDER holt sie mit
  der Probe und sendet sie bei jedem weiteren Textauftrag mit.
  `X-Glimmer-Remaining` gibt die vollen Sekunden bis zum Sitzungsende
  beim Eingang des Auftrags an. Der Client zählt ab dem Beginn der
  Übermittlung der Probe. Er hält die letzten 183 Sekunden für die
  Auswertung und das Beenden frei. Vorher beauftragte Texte und eine
  bereits offene Vorschau behalten ihre Zuordnung. Nachfolgende
  Antworten können dieses Zeitfenster nur verkürzen. Bei vorzeitigem
  Ende während einer Auswertung meldet der Dienst an der letzten
  Antwort zusätzlich `X-Glimmer-Closing: 1`. Dieses Signal sperrt neue
  Anfragen sofort, auch wenn der restliche Empfang anschließend
  abgebrochen wird oder der Text zu groß ist. Eine vollständig geprüfte
  Antwort lässt sich noch verwenden. Vor einem weiteren Versand muss
  die Verbindung erneut geprüft werden. Dasselbe gilt, wenn die
  Verbindung während der Übertragung abreißt.
  Die Angaben zu Profil, Sitzung und Zeit sind für JobFINDER erforderlich.
  Deshalb App und Dienst aus demselben Stand verwenden.
  Ohne Sitzung akzeptiert der Dienst von JobFINDER zur Texterzeugung
  nur die festgelegte [Probe](service.py) mit genau zwei öffentlichen
  Nachrichten, dem Antwortfeld `ok` und einer Grenze von 64 Token.
  Eine veraltete Sitzung liefert HTTP 409 und erfordert eine neue Probe.
  Der Client prüft die Auftragskennung auch bei Fehlern. Diese Angaben
  helfen, einen Dienstwechsel zu erkennen. Verwende den Dienst nur auf
  einem vertrauenswürdigen Rechner.
- Bei mehreren Projekten den Dienst einmal mit getrennten Zugängen
  starten. Jedes Projekt kann dieselbe öffentliche Probe senden, die
  Kennung der eigenen Sitzung übernehmen und mit seinen Anfragen
  zurücksenden. Ein veralteter oder einem anderen Projekt zugeordneter
  Wert wird zurückgewiesen. Nur für JobFINDER ist diese Kennung
  verpflichtend. Eine abweichende kurze Diagnose anderer Projekte
  mit `probe` und 64 Token prüft nur die Erreichbarkeit.
- `GET /v1/capabilities` gibt unter anderem die restlichen vollen
  Sekunden (`remaining_seconds`), die erforderliche Restzeit
  (`minimum_remaining_seconds`), die Pflicht zur Sitzungskennung
  (`session_required`), die Zahl der von DFlash-2 vorgeschlagenen Token
  (`speculative_tokens`, 0 bei abgeschaltetem DFlash-2) und die verfügbaren Einstellungen (`sampling`)
  zurück. `temperature` darf nur 0 sein, `top_p` nur 1. Beide können
  entfallen. `seed` und andere Werte lehnt die Schnittstelle mit HTTP
  422 ab. Der Betreiber sollte die unterstützten Funktionen vor dem
  ersten Text prüfen.
- Im Schema müssen alle Objektfelder benannt und erforderlich sein,
  zusätzliche Felder sind ausgeschlossen. Unterstützt sind Listen,
  Zeichenketten, ganze Zahlen, Wahrheitswerte und explizites `null`.
  Zeichenketten dürfen eine feste Auswahl erlauben. Für `minLength`
  und `minItems` ist 0 oder 1 möglich. Dezimalzahlen brauchen eine
  Unter- und Obergrenze im Bereich 0 bis 1. Der Dienst prüft die
  Antwort erneut am übermittelten Schema.
- Das Standardprofil umfasst 32.768 Token einschließlich Vorlage und
  Antwort. Die App reserviert 4.096 für Text und 64 für die Probe.
  Für einen gesonderten Versuch auf geeigneter Hardware steht die
  Startoption `--long-context` (nur mit vLLM) mit 524.288 Token für ein einzelnes Projekt
  bereit. Der Start prüft die freie Kapazität für Gewichte, Assistent und
  Cache. Als freie Reserve sind mindestens 10 Prozent des Grafikspeichers
  und mindestens 2 GiB vorgesehen. Nach dem Laden prüft der Dienst die von
  vLLM gemessene Kapazität
  und den verbleibenden Speicher. Der Speicherbedarf kann während der
  Verarbeitung weiter steigen. Die lange Variante ist experimentell.
  Die Grenze von 60.000 Zeichen pro Eingabetext in JobFINDER bleibt bestehen.
- Bei Überlast, Speicherfehler, fehlendem Schema oder Abbruch wird keine
  Ersatzanfrage versendet. Nach Abbruch wird die laufende Erzeugung
  beendet. vLLM leert dann den Cache, bei llama.cpp muss der einzige Platz
  nachweislich frei sein. Fehlt die Bestätigung, sperrt sich der
  Dienst für weitere Anfragen. Beim Beenden wartet er bis zu eine
  Sekunde auf die letzte Antwort. Anschließend fordert er den Abbruch
  an und wartet begrenzte Zeit auf die Bereinigung, bevor er die
  Modellinstanz beendet. Wenn der Modellprozess nicht regulär endet,
  meldet der Dienst die fehlende Bestätigung. Vor einem neuen Start
  Prozesse und Grafikspeicher prüfen. Im Zweifel die bisherigen Unterlagen in der App
  von Hand bearbeiten. Erst nach Ende aller Aufträge einen anderen Dienst
  auf derselben GPU starten.

## Ohne Grafikkarte prüfen

Diese Prüfungen gehören zum Quelltext und fehlen im Linux-Paket.
Mit Python 3.12, aiohttp 3.14.5 und jsonschema 4.26.0 genügen für die
folgenden Prüfungen erfundene Texte. Der zweite Befehl benötigt dazu
die lokal verfügbaren Rust-Abhängigkeiten von JobFINDER.

```sh
python -B -m unittest discover -s tools/glimmer
python -B tools/glimmer/check_client.py
```

Der zweite Lauf verbindet den Rust-Client mit dem echten Dienst auf einem
freien lokalen Anschluss. Ein Testprogramm beantwortet die Modellaufrufe.
Die [Offline-Prüfung der 40 erfundenen Modellfälle](REVIEW.md)
erzeugt die Anfragen und wertet die separat erhaltenen Antworten aus.
Mit `check --loopback` lässt sie sich zusätzlich über den Textdienst
und den Rust-Client ausführen. Dabei werden nur die bereits vorliegenden
Antworten der Testfälle wiedergegeben.
Die [Prüfung der Antwortformate](GRAMMAR.md) untersucht zusätzlich
die Chatvorlage, die Tokenzahl und die JSON-Grammatik.
