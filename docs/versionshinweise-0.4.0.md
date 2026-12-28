# JobFINDER 0.4.0

**Bitte zuerst sichern.** Schließe die bisherige App und kopiere den [ganzen Datenordner](https://github.com/justStellaxo/Job-FAInder/blob/v0.4.0/docs/rust-desktop.md#wechsel-auf-040). Beim Umstieg von 0.2.0 oder 0.1.x sichert die App zusätzlich selbst und ändert dann das Datenformat. Ältere Versionen öffnen diese Daten danach nicht mehr.

## Was neu ist

- **Suche:** Du startest mit Rolle und Ort. Begriffe lassen sich einzeln entfernen. Der Ort gilt auch für Remote-Stellen.
- **Profil einfügen:** Du kopierst den Text deines Profils aus LinkedIn, XING oder MyGreenhouse und prüfst ihn vor der Übernahme.
- **Lebenslauf und Belege:** Die App unterscheidet genauer zwischen Können, Lernziel und Widerspruch. Passen Arbeitgeber, Zeitraum und Rolle im Entwurf nicht mehr zusammen, fragt sie in vielen Fällen nach.
- **KI auf Wunsch:** Sie hilft bei Stellenanalyse, Gesprächsfragen und Lebenslauf. Du prüfst jede Änderung einzeln. Es wird keine Bewerbung automatisch verschickt.

## Lokale KI: für wen?

Glimmer läuft auf deinem eigenen Rechner. Das ist etwas für dich, wenn du Linux, eine NVIDIA-Grafikkarte mit mehr als 24 GB Speicher und etwas Übung im Terminal hast. Du [richtest den Dienst getrennt ein](https://github.com/justStellaxo/Job-FAInder/blob/v0.4.0/tools/glimmer/README.md) und lädst rund 19 GB für das Modell sowie mehrere GB für die Laufzeit. **Auf dem vorgesehenen Gerät ist das Modell noch nicht geprüft.** Eine andere Fassung beantwortete auf einer kleineren Karte alle 46 erfundenen Beispiele. Tempo und Qualität auf dem vorgesehenen Gerät sind offen. Alternativ nutzt du OpenAI mit eigenem, kostenpflichtigem Schlüssel. Ohne KI funktioniert alles andere wie gewohnt.

## Gut zu wissen

- Pakete gibt es für Windows x64 und Linux x86-64. Entpacke sie vollständig. Sie sind nicht signiert, deshalb kann Windows beim ersten Start warnen. Die Dateien mit der Endung `.sha256` enthalten Prüfsummen.
- Die KI kann Texte falsch verstehen. Eine abgebrochene Anfrage an OpenAI kann trotzdem Kosten verursachen.
- Die Websuche liefert nur Ausschnitte und kann passende Stellen übersehen. Eine Hörprobe mit Bildschirmlesern unter Windows steht noch aus.

[Anleitung](https://github.com/justStellaxo/Job-FAInder/blob/v0.4.0/docs/rust-desktop.md) · [Alle Änderungen](https://github.com/justStellaxo/Job-FAInder/blob/v0.4.0/CHANGELOG.md) · [Offene Prüfungen](https://github.com/justStellaxo/Job-FAInder/blob/master/docs/aufgaben.md)
