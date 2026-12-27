# Jobalarm-Mails im lokalen Import

Am 27.12.2026 unter Linux geprüft. Aus sechs anonymisierten Portalnachrichten
las JobFINDER **39 Stellen**. Vier deutsche HTML-Auszüge lieferten weitere
**acht Stellen**. Alle 47 Titel und zugehörigen Links stimmten mit der
jeweiligen Testdatei überein. Kein Link wurde geöffnet, keine Nachricht
verschickt und kein Profil geändert.

## Anonymisierte Originalmails

Die französischsprachigen [EML-Dateien aus applai](https://github.com/edaubert42/applai/tree/db3dc91c3d3ae8129a7da0abae424b94615300bc/tests/fixtures/alerts)
lagen bereits als Testdaten vor. Das Projekt dokumentiert die
[Anonymisierung der ersten fünf Nachrichten](https://github.com/edaubert42/applai/commit/d5a3e21ef5ea857c05dfe24cb0dad537f32e2a0e)
und die [zusätzliche Google-Mail](https://github.com/edaubert42/applai/commit/db3dc91c3d3ae8129a7da0abae424b94615300bc).
Empfänger und Firmen sind fiktiv. Fünf Dateien enthalten Text und HTML,
HelloWork nur HTML. Alle sechs verwenden Quoted-Printable und Outlook Safe Links.

| Portal | Datei | Stellen laut Mail | Import vorher | Import jetzt |
| --- | --- | ---: | ---: | ---: |
| LinkedIn | `linkedin.eml` | 6 | 22 | 6 |
| Google | `google.eml` | 4 | 8 | 4 |
| JobTeaser | `jobteaser.eml` | 10 | 14 | 10 |
| LesJeudis | `lesjeudis.eml` | 5 | 9 | 5 |
| HelloWork | `hellowork.eml` | 12 | 31 | 12 |
| Welcome to the Jungle | `wttj.eml` | 2 | 13 | 2 |

## Deutsche HTML-Auszüge

Die [anonymisierten Auszüge aus vita](https://github.com/seanmaier/vita/tree/c22e726835414ed31ac461fca6807716b4573a0e/workers/job-alerts/test/fixtures)
stammen laut [Änderungsbeschreibung](https://github.com/seanmaier/vita/commit/c22e726835414ed31ac461fca6807716b4573a0e)
aus realen Nachrichten. Für den Dateitest erhielt jeder HTML-Auszug lokal
eine neue MIME-Hülle mit fiktiven Adressen, UTF-8 und Quoted-Printable.
Die ursprünglichen Mail-Kopfzeilen und die Zustellung sind damit ungeprüft.

| Datei | Absenderdomain im Test | Stellen im Auszug | Import vorher | Import jetzt |
| --- | --- | ---: | ---: | ---: |
| `indeed.html` | `indeed.com` | 3 | 5 | 3 |
| `glassdoor.html` | `glassdoor.de` | 2 | 3 | 2 |
| `instaffo-digest.html` | `app.instaffo.com` | 2 | 10 | 2 |
| `instaffo-top-match.html` | `app.instaffo.com` | 1 | 6 | 1 |

## Vergleich und Grenzen

Vor dem [lokalen Dateitest](lokale-abnahme.md) wurde pro Stellenkarte ein
Titellink gezählt. Firmen, Orte, Schaltflächen und Mail-Einstellungen zählen
nicht dazu. Gleiche Titel mit verschiedenen Stellenlinks bleiben getrennt.
Zuvor übernahm der Import auch Nebenlinks und teilweise den gesamten Text
der Stellenkarte als Titel.

Für den zusätzlichen Vergleich wurden die Titel und Links unabhängig mit
Pythons `email` und `html.parser` ausgelesen und lokal paarweise mit der
Rust-Ausgabe verglichen. Direkte Indeed-Links werden wie bisher auf
`/viewjob` mit der Stellenkennung `jk` gekürzt. Bei Safe Links und anderen
Weiterleitungen bleibt der Link aus dem HTML erhalten. Solche Adressen
können in eigenen Nachrichten persönliche Kennungen enthalten.

Die [Regressionstests](../native/mail.rs) verwenden erfundene Beispiele.
Bei unbekannter Absenderdomain oder fehlenden passenden Titellinks greift
die allgemeine Linkerkennung. Geänderte Vorlagen können daher wieder
Nebenlinks liefern. Die Vorschau im Fenster und die Erreichbarkeit der
Stellen waren kein Teil dieses Tests.
