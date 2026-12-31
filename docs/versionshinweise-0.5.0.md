# JobFINDER 0.5.0

**Bitte zuerst sichern.** Schließe die bisherige App und kopiere den [ganzen Datenordner](https://github.com/justStellaxo/Job-FAInder/blob/v0.5.0/docs/rust-desktop.md#wechsel-auf-050). Von 0.4.0 oder 0.4.1 bleibt das Datenformat gleich, deshalb sichert die App nicht von selbst. Beim Umstieg von 0.2.0 oder 0.1.x legt sie zusätzlich eine Sicherung an und ändert dann das Datenformat. Diese älteren Versionen öffnen die Daten danach nicht mehr.

## Was neu ist

- **Überarbeitete Oberfläche und neues Symbol:** Alle sieben Seiten teilen sich eine gemeinsame, ruhigere Navigation, die in schmalen Fenstern in ein kompaktes Menü wechselt. Der Einstieg führt direkt zum Anlegen, Einfügen oder Wiederherstellen eines Profils. Der [Rundgang mit 13 Bildern](https://github.com/justStellaxo/Job-FAInder/blob/v0.5.0/docs/rundgang.md) zeigt alle Ansichten.
- **Übersichtlichere Suche, Listen und Unterlagen:** Rollen und Umkreis stehen direkt bei ihren Eingabefeldern. Treffer und Bewerbungen zeigen Status und Arbeitgeber zusammen; auf breiten Fenstern stehen Termine und nächste Schritte daneben. In der Stellenansicht kommt die Beschreibung vor den eigenen Notizen, die Passungserklärung lässt sich aufklappen, und Lebenslauf, Entwurf, Ausgabe sowie Formularhilfe sind klar getrennt. In den Einstellungen steht die Sicherung oben, das Löschen eines Profils getrennt am Ende.
- **Bildschirmleser unter Linux:** Orca liest nach der Rückkehr zur Suche die Felder für Rolle und Ort sowie die Schaltfläche für die Offline-Demo wieder vor.
- **Lokale KI (Glimmer) jetzt auch für 24-GB-Karten unter Linux:** Neben dem Weg für neuere Blackwell-Karten (> 24 GB) gibt es jetzt einen [eigenen Weg für NVIDIA-Karten mit 24 GB](https://github.com/justStellaxo/Job-FAInder/blob/v0.5.0/tools/glimmer/README.md#einrichten-mit-llamacpp) (z. B. NVIDIA L4) mit llama.cpp und DFlash-2 als Standard (abschaltbar mit `--no-dflash`). Eine Vorprüfung zeigt vor dem Download, welcher Weg passt. Auf einer NVIDIA L4 bestand der Dienst alle 40 festen Testanfragen samt Abbruch und sauberem Beenden (Median 1,75 s je Antwort). Nach einem Wechsel des Wegs verlangt die App eine neue Verbindungsprobe; gespeicherte Auswertungen bleiben erhalten.

## Gut zu wissen

- Pakete gibt es für Windows x64, Linux x86-64 und macOS mit Apple Silicon. Entpacke sie vollständig. Sie sind nicht signiert. Windows kann beim ersten Start warnen, macOS kann den Start blockieren. Die Dateien mit der Endung `.sha256` enthalten Prüfsummen.
- Das Linux-Paket enthält die fünf Programmdateien des optionalen Glimmer-Dienstes im Ordner `tools/glimmer`. Laufzeit und Modellgewichte gehören nicht zum Download und werden getrennt eingerichtet. Der vLLM-Weg für Blackwell-Karten wartet weiterhin auf den Gerätetest.

[Rundgang](https://github.com/justStellaxo/Job-FAInder/blob/v0.5.0/docs/rundgang.md) · [Anleitung](https://github.com/justStellaxo/Job-FAInder/blob/v0.5.0/docs/rust-desktop.md) · [Alle Änderungen](https://github.com/justStellaxo/Job-FAInder/blob/v0.5.0/CHANGELOG.md) · [Offene Prüfungen](https://github.com/justStellaxo/Job-FAInder/blob/master/docs/aufgaben.md)
