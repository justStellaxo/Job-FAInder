# JobFINDER Desktop · Rust-Vorabversion

## Start

Das komplette Archiv entpacken. Unter Windows `JobFINDER\jobfinder.exe`, unter
Ubuntu `JobFINDER/jobfinder`, unter macOS `JobFINDER.app` öffnen. Unter Windows
und Ubuntu den Ordner `searxng` neben dem Programm lassen. Die Pakete sind
Testversionen ohne Herausgebersignatur. Die macOS-App ist nicht notarisiert,
der erste Start wird dort voraussichtlich blockiert. Lizenztexte liegen im
Ordner `licenses`. Eine lokale grafische Sitzung mit OpenGL
und unter Linux ein Desktop mit Dateiauswahldienst (XDG-Portal) werden benötigt.

1. Profil anlegen. Mit **Offline-Demo starten** drei fiktive Stellen laden.
   Der Demo-Modus ruft keine Dienste auf. Die Beispielstellen sind mit „Demo“
   beschriftet und haben keinen Bewerbungslink.
2. In **Suche** einen Titel und optional einen Ort eingeben. Eine öffentliche
   Feed-Quelle auswählen oder z. B. Greenhouse mit der Board-ID `contentful` hinzufügen.
   SearXNG startet nur bei Auswahl. Eine bereits laufende lokale Instanz mit
   aktiviertem JSON-Format lässt sich für die Sitzung hinterlegen.
   Suchbegriffe und Ort verlassen den Rechner bei der Websuche (über SearXNG an
   Suchmaschinen) und beim Öffnen eines Portal-Links im Browser. Die
   Firmenrecherche sendet den Firmennamen an Suchmaschinen. Andere Quellen
   liefern ihre Stellen ungefiltert, bewertet wird lokal. Mehrere Rollen mit Komma trennen, die am
   besten passende zählt. Ein Webtreffer kann eine Übersichtsseite sein.
   Ohne die beiden Pflichtfilter beeinflussen Suchwörter und Region die
   Rangfolge. **Alle Suchwörter im Titel** fordert jeden Begriff im Titel,
   **Zielregion erforderlich** mindestens eine der kommagetrennten Regionen
   im Ortsfeld. Damit werden auch Treffer ohne Ortsangabe ausgeschlossen.
3. **Live suchen**, einen Titel öffnen, mit **Merken** oder **Ignorieren** zur
   nächsten neuen Stelle wechseln, per Wischfeld oder mit `Alt+M` und `Alt+I`.
   `Strg+Z` nimmt die letzte Entscheidung zurück. Ignorierte Stellen lassen sich
   über den Statusfilter finden und wiederherstellen. Wischen sendet nie eine
   Bewerbung. Unter **Regeln und Obergrenzen der Quellen** steht, wie weit jede
   Quelle abgerufen wird und welche Regeln gelten.
   In **Treffer** nach Alter, Arbeitszeit, Vertrag, Sprache, Quelle und
   Mindestgehalt filtern. Stellen ohne Angabe bleiben sichtbar, bis man sie
   ausblendet. Diese Filter bleiben je Profil gespeichert. Unter **Bewerbungen**
   Status, Datum, Weg, Notizen und Wiedervorlage pflegen. Fällige Wiedervorlagen
   des Profils stehen beim Start oben auf der Suchseite und lassen sich als
   ICS-Datei exportieren. Es gibt keine Systembenachrichtigung. Unter
   **Verlauf** stehen Anzahl, Dauer, Kürzungen und Fehler je Quelle. Alte Läufe
   verweisen auf den zuletzt bekannten Stand einer Anzeige.
4. **Lebenslauf** liest TXT, Markdown, DOCX oder PDF mit Textebene. Die App speichert
   den extrahierten Text lokal. Kenntnisse prüfen und bestätigen. In einer Stelle
   einzelne Belege oder den gesamten CV als Entwurf übernehmen. Den Text vor
   dem Export lesen und freigeben. Layout, Bilder und Formatierung des Originals
   gehen verloren. Grenzen: Datei 20 MB, ausgelesener Text 2 MB. Eigene Eingaben werden nicht auf Wahrheit überprüft.
5. **Einstellungen** enthält den optionalen OpenAI-Modelltest. Schlüssel gelten
   bis zum Entfernen oder Beenden. Einzelanalysen übermitteln den Anzeigentext
   und bei separater Auswahl den CV-Text. Kosten sind möglich. Antworten werden
   weder als Fakten noch automatisch in den Entwurf übernommen.
6. Für Bewerbungen die Originalanzeige öffnen. Die optionale Browserassistenz
   ist auf passende direkte Formulare aus Arbeitgeberquellen beschränkt und
   benötigt einen unterstützten Browser. Auch „Nur ausfüllen“ kann Daten an
   den Arbeitgeber übertragen. Eine Sperre pro Ziel gilt profilübergreifend.
   Bei „Versand prüfen“ zuerst beim Anbieter nachsehen, dann den Status manuell
   setzen. Der Wechsel zurück auf einen Status vor dem Versand braucht eine
   zusätzliche Bestätigung. Eine manuelle Bewerbung über einen externen Link wird nicht erkannt.

## Daten und Wechsel

Die App nutzt eine eigene lokale SQLite-Datei `workspace.sqlite3` unter
`%LOCALAPPDATA%\JobFAInder\JobFAInder\data` (Windows),
`~/.local/share/jobfainder` (Linux, ggf. `$XDG_DATA_HOME/jobfainder`) bzw.
`~/Library/Application Support/dev.JobFAInder.JobFAInder` (macOS).
Sie ist nicht verschlüsselt. Nur eine Instanz kann denselben Arbeitsbereich
öffnen. Im Ordner `feeds` liegen zwischengespeicherte öffentliche Antworten der
Stellenfeeds, damit Abruflimits auch nach einem Neustart gelten.

**Sichern und wiederherstellen:** In **Einstellungen** eine Sicherung erstellen
oder einspielen. Vor dem Einspielen prüft die App die Datei, zeigt den Inhalt
und sichert den aktuellen Stand. Versandsperren werden dabei nur ergänzt, nie
entfernt. Die Datei nicht von Hand als `workspace.sqlite3` austauschen, sonst
können neuere Sperren verloren gehen. Vor Änderungen am Datenbankformat
entsteht automatisch eine Sicherung.

**Automatische Sicherungen** liegen im Ordner `backups` und werden nicht
aufgeräumt. Sie enthalten auch Daten, die später in der App gelöscht wurden.
Wer Daten vollständig entfernen will, muss diese Dateien ebenfalls löschen.

**CSV:** Stellen oder nur Bewerbungen lassen sich für Excel exportieren. Die
Datei enthält Notizen und Bewerbungsstatus.

**Daten der früheren Python-Version:** Programm beenden, die Datenbank
(Migrationsstand 0008) kopieren und die Kopie in **Einstellungen** auswählen.
Übernommen werden Profile, aktiver CV-Text, Stellen, Status, Notizen,
Versandsperren und gemerkte Firmen-Boards. Ein Bericht nennt, was ausgelassen
wurde, etwa inaktive CVs, Fakten, Entwürfe und alte Läufe. PostgreSQL und
Originaldateien werden nicht übernommen. Ein Fehler bricht den ganzen Import
ab. Die Quelldatei bleibt unverändert.

Löschen des Lebenslaufs entfernt auch Entwürfe und gespeicherte Fassungen
exportierter oder übergebener Lebensläufe. Löschen eines Profils entfernt
auch Treffer und Verlauf. Die formularbezogenen Versandsperren bleiben
erhalten. Exportierte Dokumente und von Dritten empfangene Daten müssen
separat behandelt werden.

## Lizenz und Quellcode

Copyright (C) 2026 justStellaxo. Freie Software unter der GNU AGPL, Version 3
oder später, ohne Gewährleistung. Der Text liegt als `LICENSE` bei, der Quellcode
unter <https://github.com/justStellaxo/Job-FAInder>. Der Quellcode des
mitgelieferten SearXNG-Dienstes liegt im Ordner `searxng/sources`.
