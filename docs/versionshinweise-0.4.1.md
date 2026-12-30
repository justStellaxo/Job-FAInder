# JobFINDER 0.4.1

**Bitte zuerst sichern.** Schließe die bisherige App und kopiere den [ganzen Datenordner](https://github.com/justStellaxo/Job-FAInder/blob/v0.4.1/docs/rust-desktop.md#wechsel-auf-041). Von 0.4.0 bleibt das Datenformat gleich, deshalb sichert die App nicht von selbst. Beim Umstieg von 0.2.0 oder 0.1.x legt sie zusätzlich eine Sicherung an und ändert dann das Datenformat. Diese älteren Versionen öffnen die Daten danach nicht mehr.

## Was besser geworden ist

- **Eigene Kenntnisse:** „Statt SAP habe ich Excel genutzt“ oder „Zusammenarbeit mit Vertrieb und Controlling“ zählt nicht mehr als deine eigene Erfahrung mit SAP, Vertrieb oder Controlling. Die App führt das als erwähnt auf und fragt im Anschreiben nach.
- **Stellenanzeigen:** Die lokale Auswertung erkennt mehr Wendungen wie „von Vorteil“, „vorteilhaft“ oder „gern gesehen“ als Wunsch, auch unter „Voraussetzungen:“.
- **Schreiben:** Neben sehr langen Lebensläufen reagieren Entwurf und Anschreiben deutlich schneller. Die App speichert kurz nach der letzten Taste statt nach jeder. Nach einem Absturz können deshalb bis zu zwei Sekunden Text fehlen.
- **Bildschirmleser unter Linux:** Andere Programme auf dem Rechner können die Verbindung zum Bildschirmleser nicht mehr mit den bekannten fehlerhaften Nachrichten beenden.
- **OpenAI:** Brichst du eine Anfrage ab, trennt die App die Verbindung sofort. Eine schon gesendete Anfrage kann trotzdem Kosten verursachen.
- **Lokale KI:** Glimmer schlägt für gewöhnliche Stichpunkte etwas häufiger eine brauchbare Änderung vor, im Vergleich mit erfundenen Beispielen in 8 statt 6 von 11 Fällen.

## Gut zu wissen

- Pakete gibt es für Windows x64, Linux x86-64 und macOS mit Apple Silicon. Entpacke sie vollständig. Sie sind nicht signiert. Windows kann beim ersten Start warnen, macOS kann den Start blockieren. Die Dateien mit der Endung `.sha256` enthalten Prüfsummen.
- Die App entscheidet bei Kenntnissen im Zweifel vorsichtig. Fehlt etwas, das du kannst, bestätige es im Profil oder formuliere es im Lebenslauf als eigene Tätigkeit.
- Glimmer braucht Linux, eine NVIDIA-Grafikkarte mit mehr als 24 GB Speicher und eine [getrennte Einrichtung](https://github.com/justStellaxo/Job-FAInder/blob/v0.4.1/tools/glimmer/README.md). Auf dem vorgesehenen Gerät ist das Modell noch nicht geprüft.

[Anleitung](https://github.com/justStellaxo/Job-FAInder/blob/v0.4.1/docs/rust-desktop.md) · [Alle Änderungen](https://github.com/justStellaxo/Job-FAInder/blob/v0.4.1/CHANGELOG.md) · [Offene Prüfungen](https://github.com/justStellaxo/Job-FAInder/blob/master/docs/aufgaben.md)
