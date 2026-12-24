# SearXNG als lokaler JobFINDER-Prozess

## Build und CI

Im Repository-Stamm mit **CPython 3.12** (inkl. `venv` und `ensurepip`, z. B.
`actions/setup-python` mit `python-version: '3.12'`) ausführen. Jeder Runner
baut für sein eigenes Betriebssystem und seine eigene Architektur. Der Build
braucht HTTPS-Zugriff auf `codeload.github.com` und PyPI. Alle Python-Pakete
werden in `build/searxng/venv` installiert. Beim Nutzer sind weder Python noch
Docker, Git oder ein Redis-/Valkey-Dienst erforderlich.

```sh
python packaging/searxng/build.py
python packaging/searxng/smoke.py
```

| Ziel | Beispiel-Runner | Lokaler Python-Aufruf | Programm unter `dist/searxng/` |
| --- | --- | --- | --- |
| Windows x64 | `windows-latest` | `py -3.12` | `jobfinder-searxng.exe` |
| Ubuntu x64 | `ubuntu-24.04` | `python3.12` | `jobfinder-searxng` |
| macOS arm64 | `macos-latest` | `python3.12` | `jobfinder-searxng` |

Die Tests starten die gepackte Datei mit leerem Suchpfad und anderem
Arbeitsverzeichnis. Sie prüfen CLI-Fehler, `/healthz`, die JSON-Antwort des
eingebauten SearXNG-Statistikmoduls (`sum 17 25`), den Host-Header und EOF
bei offener HTTP-Verbindung. Optional prüft
`python packaging/searxng/smoke.py --online` zusätzlich eine echte Websuche.
Diese kann an Netzfiltern, Zeitlimits oder CAPTCHAs scheitern.

**Immer `dist/searxng/` vollständig mitliefern**, inklusive `_internal/`,
Quellen und Lizenz. Der Build ersetzt diesen Unterordner. Unter Unix
Ausführungsrechte, Symlinks und versteckte Dateien bewahren, z. B. vor
`upload-artifact` mit `tar -cf searxng.tar dist/searxng` packen. In der
macOS-App liegt der Ordner unter `Contents/Resources`, `Contents/MacOS/searxng`
verweist darauf. `Contents/MacOS` darf für die Signatur nur Programme enthalten.
Linux: auf der ältesten unterstützten glibc-Version bauen. macOS: für jede
Architektur nativ bauen und beim Signieren/Notarisieren der App die nativen
Bibliotheken und das Programm einbeziehen.

## Vertrag für den Rust-Prozess

- `jobfinder-searxng[.exe] <port>` (eine Dezimalzahl 1–65535). Unter Windows
  bei Bedarf mit `CREATE_NO_WINDOW` starten. `stdin(Stdio::piped())` verwenden,
  den Schreibgriff behalten und **keine** Kopien an weitere Prozesse vererben.
  Bei EOF (auch nach Absturz des Elternprozesses) beendet sich der Dienst.
  Zum Stoppen `drop(child.stdin.take())`, danach auf den Exit warten.
  `stdin` auf `null` führt sofort zu EOF. `stderr` erben, verwerfen oder
  laufend auslesen, damit eine volle Pipe den Dienst nicht blockiert.
- Ausschließlich `127.0.0.1`. Auf `GET http://127.0.0.1:<port>/healthz`
  (HTTP 200, `OK`) warten und parallel auf vorzeitigen Prozess-Exit prüfen.
  Nur der Rust-Client ruft den Dienst direkt auf, ohne Proxy, ohne
  `Origin`-Header und mit regulärem `Host: 127.0.0.1:<port>`. Fremde Hosts
  und Cross-Site-Anfragen werden abgewiesen. Lokale Prozesse können zugreifen.
- `GET /search?q=rust%20jobs&format=json` mit URL-kodierten Parametern.
  Die native SearXNG-Antwort enthält u. a. `results`, `answers` und
  `unresponsive_engines`. Für Websuchen werden Anfragen an DuckDuckGo, Bing
  und Brave gesendet. Die Ergebnisse können leer sein. Keine automatischen
  Weiterleitungen verfolgen (SearXNG unterstützt externe Bangs).
- Alle SearXNG-Plugins sind abgeschaltet. Der Filter für Tracking-Parameter
  würde sonst bei jedem Start eine Regelliste von einem CDN laden. Ohne Suche
  baut der Dienst keine Verbindung ins Internet auf.
- Die Konfiguration ist gebündelt. Geerbte `SEARXNG_*`-Variablen werden
  verworfen, der Server-Schlüssel wird beim Start zufällig erzeugt. SQLite-
  Caches liegen in einem privaten temporären Verzeichnis pro Prozess.

## Eingaben, Updates und Lizenz

`build.py` prüft das Archiv von [SearXNG](https://github.com/searxng/searxng/commit/83df62b08fba75f8bc54de31e44a105291cbd125)
anhand von SHA-256. Es erzeugt `version_frozen.py` und entfernt unter Windows
den POSIX-spezifischen `pwd`-Aufruf in der Valkey-Fehlerprotokollierung.
`requirements.lock` fixiert auch transitive Abhängigkeiten und Wheel-Hashes.
Diese Eingaben ermöglichen wiederholbare Builds; Binärdateien können je nach
Runner, Python-Patchversion und Signatur abweichen.

Für ein Update `COMMIT`, `SHA256` und `VERSION` prüfen und anpassen. Das
geprüfte Archiv mit `prepare_source()` aus `build.py` entpacken. Mit `uv`
(hier 0.10.9, nur für Lock-Updates) und dem neuen Commit im Pfad:

```sh
uv pip compile build/searxng/searxng-<COMMIT>/requirements.txt packaging/searxng/requirements.in --python-version 3.12 --universal --generate-hashes --no-annotate --no-header --upgrade --output-file packaging/searxng/requirements.lock
```

Danach Build und Tests auf allen Zielsystemen ausführen. SearXNG steht unter
AGPL-3.0-or-later. `LICENSE-SearXNG` und `sources/` mit Originalarchiv,
Buildskript, Änderungen und Konfiguration im Paket belassen. Beim Vertrieb
Nutzern den Zugang zum zugehörigen Quellcode und den Lizenzhinweisen ermöglichen.
