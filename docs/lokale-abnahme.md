# Lokale Abnahme von Adzuna und Jobalarm

Beide Tests sind im normalen Testlauf deaktiviert. Die Befehle im
Projektverzeichnis ausführen. Die Rust-Abhängigkeiten müssen bereits lokal
vorliegen. Mit `--exact` läuft jeweils nur der genannte Test. Ein erfolgreicher
Lauf meldet einen bestandenen Test. Bei null ausgeführten Tests den Namen prüfen.

## Adzuna mit eigenem Zugang

JobFINDER schließen. Der Test sendet mit den eingegebenen Zugangsdaten **eine
echte Anfrage an Adzuna** für „Software“ in Deutschland ohne Ortsfilter.
`--offline` betrifft hier nur Cargo. Die App und der Test teilen sich den
lokalen Abrufzähler mit 25 Anfragen pro Minute und 250 pro Tag. Den eigenen
Tarif und die [API-Bedingungen](https://developer.adzuna.com/docs/terms_of_service)
vorab prüfen. Anfragen aus anderen Programmen kennt der lokale Zähler nicht.

In einem interaktiven Terminal `python` starten und die folgenden Zeilen
einzeln eingeben. Unter Windows funktioniert auch `py -3.12`, unter Linux
`python3`. Erst bei den verdeckten Eingabeaufforderungen die tatsächlichen
Werte eingeben. Falls das Terminal keine verdeckte Eingabe unterstützt,
bricht das Beispiel ab.

```python
import getpass, os, subprocess, warnings
warnings.simplefilter("error", getpass.GetPassWarning)
cmd = ["cargo", "test", "--offline", "--locked", "sources::tests::local_adzuna_acceptance", "--", "--ignored", "--exact"]
subprocess.run(cmd, check=True, env=dict(os.environ, JOBFINDER_TEST_ADZUNA="1"), input=getpass.getpass("App-ID > ") + "\n" + getpass.getpass("App-Schlüssel > "), text=True)
exit()
```

Der Schalter gilt nur für den gestarteten Prozess und seine Kinder. Die
Zugangsdaten gelangen über eine Pipe zum Test. Der Test verwendet weder den
Windows-Anmeldespeicher noch die Profildatenbank. Im lokalen Arbeitsbereich
verwendet er die Sperrdatei und aktualisiert die Zeitstempel im Anfragezähler.
Er erwartet eine Seite mit mindestens einem Treffer, prüft Titel,
Firmenfeld, HTTPS-Link und Kennzeichnung als Suchhinweis. Die Antwort
und die Zugangsdaten werden weder gespeichert noch protokolliert.

## Eine anonymisierte Jobalarm-Mail

Für jedes Portal eine eigene, lokal gespeicherte Kopie einer HTML-Mail im
Format `.eml` verwenden. Die Kopie außerhalb des Projekts ablegen. Vorher
Empfänger, Namen, persönliche Suchkriterien, Kennungen, Tracking- und
Anmeldedaten einschließlich der URL-Parameter entfernen oder durch
Testwerte ersetzen. Auch kodierte MIME-Teile prüfen. Die MIME-Struktur,
Zeichensätze und die unterschiedlichen Stellenkennungen erhalten.
Der Test selbst anonymisiert die Datei nicht.

Vorab die **erwartete Anzahl verschiedener Stellenlinks** zählen. Verweise
auf Abmeldung, Einstellungen und ähnliche Funktionen auslassen. Für jede
Datei den absoluten lokalen Pfad und die erwartete positive Zahl angeben.
Der Test folgt keinen Links und übernimmt keine Daten ins Profil.

In PowerShell die Beispielwerte ersetzen.

```powershell
$env:JOBFINDER_TEST_EML = 'C:\Testdaten\portal.eml'
$env:JOBFINDER_TEST_EML_COUNT = '3'
cargo test --offline --locked mail::tests::local_alert_acceptance -- --ignored --exact
Remove-Item Env:JOBFINDER_TEST_EML, Env:JOBFINDER_TEST_EML_COUNT
```

Unter Linux und macOS gilt derselbe Testname.

```sh
JOBFINDER_TEST_EML='/absoluter/pfad/portal.eml' JOBFINDER_TEST_EML_COUNT=3 \
  cargo test --offline --locked mail::tests::local_alert_acceptance -- --ignored --exact
```

Der Test prüft Anzahl, eindeutige Webadressen, nicht leere Titel und die
Übernahme als Suchhinweise im Arbeitsspeicher. Zur Sichtprüfung Titel und
Zieladressen in der Importvorschau der App mit der anonymisierten Kopie
vergleichen. Dafür genügt die Vorschau. Die Links geschlossen lassen und
keine Mail, Zugangsdaten oder Inhalte von Anzeigen ins Prüfprotokoll kopieren.
