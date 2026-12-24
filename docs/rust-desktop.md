# JobFINDER Desktop · Rust-Vorabversion

## Start

Das komplette Archiv entpacken. Unter Windows `JobFINDER\jobfinder.exe`, unter
Ubuntu `JobFINDER/jobfinder`, unter macOS `JobFINDER.app` öffnen. Den Ordner
`searxng` neben dem Programm lassen. Die Pakete sind unsignierte Testversionen.
Die macOS-App ist nicht notarisiert. Eine lokale grafische Sitzung mit OpenGL
und unter Linux ein Desktop mit Dateiauswahldienst (XDG-Portal) werden benötigt.

1. Profil anlegen. Mit **Offline-Demo starten** drei fiktive Stellen laden.
   Der Demo-Modus ruft keine Dienste auf. Die Beispielstellen sind mit „Demo“
   beschriftet und haben keinen Bewerbungslink.
2. In **Suche** einen Titel und optional einen Ort eingeben. Eine öffentliche
   Feed-Quelle auswählen oder z. B. Greenhouse mit der Board-ID `contentful` hinzufügen.
   SearXNG startet nur bei Auswahl. Eine bereits laufende lokale Instanz mit
   aktiviertem JSON-Format lässt sich für die Sitzung hinterlegen.
   Der Suchauftrag geht an die gewählten Dienste, bei Websuche auch an
   Suchmaschinen. Ein Webtreffer kann eine Übersichtsseite sein.
   Ohne die beiden Pflichtfilter beeinflussen Suchwörter und Region die
   Rangfolge. **Alle Suchwörter im Titel** fordert jeden Begriff im Titel,
   **Zielregion erforderlich** mindestens eine der kommagetrennten Regionen
   im Ortsfeld. Damit werden auch Treffer ohne Ortsangabe ausgeschlossen.
3. **Live suchen**, einen Titel öffnen, mit **Merken** oder **Ignorieren** zur
   nächsten neuen Stelle wechseln. Im Wischfeld bewirkt eine Bewegung nach
   rechts „Merken“, nach links „Ignorieren“. Wischen sendet nie eine Bewerbung.
   Unter **Bewerbungen** Status, Notizen und
   Wiedervorlage pflegen. Die Wiedervorlage sortiert die Liste nach Datum.
   Es gibt keine Systembenachrichtigung. Unter **Verlauf** stehen Fehler pro
   Quelle und die Wiederholung mit dem aktuellen Profil. Alte Läufe verweisen
   auf den zuletzt bekannten Stand einer Anzeige.
4. **Lebenslauf** liest TXT, Markdown, DOCX oder PDF mit Textebene. Die App speichert
   den extrahierten Text lokal. Kenntnisse prüfen und bestätigen. In einer Stelle
   einzelne Belege oder den gesamten CV als Entwurf übernehmen. Den Text vor
   dem Export lesen und freigeben. Layout, Bilder und Formatierung des Originals
   gehen verloren. Eigene Eingaben werden nicht auf Wahrheit überprüft.
5. **Einstellungen** enthält den optionalen OpenAI-Modelltest. Schlüssel gelten
   bis zum Entfernen oder Beenden. Einzelanalysen übermitteln den Anzeigentext
   und bei separater Auswahl den CV-Text. Kosten sind möglich. Antworten werden
   weder als Fakten noch automatisch in den Entwurf übernommen.
6. Für Bewerbungen die Originalanzeige öffnen. Die optionale Browserassistenz
   ist auf passende direkte Formulare aus Arbeitgeberquellen beschränkt und
   benötigt einen unterstützten Browser. Auch „Nur ausfüllen“ kann Daten an
   den Arbeitgeber übertragen. Eine Sperre pro Ziel gilt profilübergreifend.
   Bei „Versand prüfen“ zuerst beim Anbieter nachsehen, dann den Status manuell
   setzen. Eine manuelle Bewerbung über einen externen Link wird nicht erkannt.

## Daten und Wechsel

Die App nutzt eine eigene lokale SQLite-Datei `workspace.sqlite3` unter
`%LOCALAPPDATA%\JobFAInder\JobFAInder\data` (Windows),
`~/.local/share/jobfainder` (Linux, ggf. `$XDG_DATA_HOME/jobfainder`) bzw.
`~/Library/Application Support/dev.JobFAInder.JobFAInder` (macOS).
Sie ist nicht verschlüsselt. Zum Sichern die App schließen und das gesamte
Verzeichnis kopieren. Alternativ in **Einstellungen** eine SQLite-Sicherung
erstellen. Zur Wiederherstellung bei geschlossener App nach separater Sicherung
die Datei unter dem Namen `workspace.sqlite3` in ein leeres Datenverzeichnis
legen. Nur eine Instanz kann denselben Arbeitsbereich öffnen.

Die bisherige App schließen und Datenbank sowie Originaldateien sichern.
In **Einstellungen** eine Kopie der alten SQLite-Datenbank auf Migrationsstand
0008 auswählen. Der Import liest Profile mit Titel, Region, Pflichtkenntnissen
und Firmenausschlüssen, aktiven CV-Text, Stellen, Notizen, Status und gesperrte
Formularziele. Die neuen Profilnamen enden auf „(Import)“. Namenskonflikte
brechen den gesamten Import ab. Die Quelldatei bleibt unverändert.
Board-Auswahl, weitere Profilfelder, inaktive CVs, Originaldateien, Fakten,
historische Läufe, KI-Ergebnisse, Entwürfe und PostgreSQL werden nicht importiert.
Für den Rückweg die bisherige App mit den bisherigen Daten verwenden. Es gibt
keine Synchronisierung, auch nicht für später hinzugekommene Versandsperren.

Löschen des Lebenslaufs entfernt seine Entwürfe. Löschen eines Profils entfernt
auch Treffer und Verlauf. Die formularbezogenen Versandsperren bleiben erhalten.
Notizen können persönliche Daten enthalten. Exportierte Dokumente, Sicherungen
und von Dritten empfangene Daten müssen separat behandelt werden.
