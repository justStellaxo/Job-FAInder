# JobFINDER Desktop · Rust-Vorabversion

## Start

Das komplette Archiv entpacken. Unter Windows `JobFINDER\jobfinder.exe`, unter
Ubuntu `JobFINDER/jobfinder`, unter macOS `JobFINDER.app` öffnen. Unter Windows
und Ubuntu den Ordner `searxng` neben dem Programm lassen. Die Pakete sind
Testversionen ohne Herausgebersignatur. Die macOS-App ist nicht notarisiert,
der erste Start wird dort voraussichtlich blockiert. Lizenztexte liegen im
Ordner `licenses`. Eine lokale grafische Sitzung mit OpenGL
und unter Linux ein Desktop mit Dateiauswahldienst (XDG-Portal) werden benötigt.

1. **Profil anlegen.** Mit **Offline-Demo starten** drei fiktive Stellen laden. Der Demo-Modus ruft
   keine Dienste auf. Die Beispielstellen sind mit „Demo“ beschriftet und haben keinen Bewerbungslink.
2. **Suche:** Titel und Ort eingeben, mehrere mit Komma trennen. Die am besten passende Rolle zählt.
   **Startquellen übernehmen** wählt die Websuche und zehn öffentliche Feeds.
   Bestehende Profile behalten ihre Auswahl. [Karriere.NRW](feeds.md) lässt sich
   dort einzeln aktivieren und liefert die erste Seite ohne Suchbegriffe.
   - In **Gespeicherte Suchen** einen Namen eingeben und die Suche speichern.
     Jedes Profil hat seine eigene Liste. **Suche laden** setzt Suchfelder,
     Quellen und Trefferfilter, ohne einen Abruf zu starten. Kontakt,
     Lebenslauf, Schlüssel und Bewerbungen bleiben unverändert. Bei einem
     aktiven Zeitplan bestätigst du, ob er diese Suche übernehmen soll.
     Zum Ändern **Aktualisieren** wählen und die bisherige Suche ersetzen.
     **Löschen** entfernt nur den gespeicherten Suchauftrag.
   - Die **Websuche mit SearXNG** ergänzt Titel und Ort um „Stellenangebote“.
     Sie lässt Wikipedia, Wiktionary, BERUFENET und einige an der Überschrift
     erkennbare Berufsratgeber aus. Im Suchverlauf steht die Anzahl der
     ausgelassenen Infoseiten. Die übrigen Webtreffer sind Suchhinweise.
     Prüfe auf der Zielseite, ob es eine konkrete Ausschreibung gibt.
     Bereits gespeicherte Hinweise bleiben erhalten.
   - **Umkreis:** Luftlinie zwischen Ortsmittelpunkten in DE, AT, CH und LI, berechnet ohne Netzabfrage.
     Stellen ohne erkennbaren Ort bleiben sichtbar und sind gekennzeichnet.
   - Unter **Arbeitgeber auswählen** die [50 Vorschläge](arbeitgeber.md) nach Name
     oder Branche filtern. Firmen einzeln aktivieren oder eine
     Karriere- oder Stellenadresse einfügen. Die App prüft das Board mit einem Abruf.
     Bei großen Firmen kann die Liste gekürzt sein. Fehlt bei einem späteren Abruf
     der Stellentext, kennzeichnet die App einen übernommenen früheren Text.
   - **Weitere Portale im Browser öffnen** bietet 116 Links in sieben Gruppen.
     Nach Name oder Gruppe filtern und bei mehreren Zieltiteln oder Orten
     eine Auswahl treffen. Die App liest diese Portale nicht ein.
   - **Eigene Stelle erfassen:** von Hand, auch ohne Link und als Initiativbewerbung. **Stelle aus dem
     Link lesen** ruft `robots.txt` und die Seite einmal ab, gesperrte Portale und private Adressen nie.
   - **Jobalarm-Mails** liest Titel, Link, Absender-Domain und Datum aus `.eml`-Dateien.
     **Vollständige Adresse anzeigen** blendet den Link zur Prüfung ein. Der Import öffnet
     keinen Link. Erst nach Auswahl und Bestätigung landen die Hinweise im Profil.
     Weiterleitungslinks können persönliche Kennungen enthalten, auch in Exporten und
     Sicherungen. Vor der Weitergabe prüfen. [Geprüfte Vorlagen](jobalarmpruefung.md).
   - [Adzuna](adzuna.md) braucht einen eigenen Schlüssel. Windows speichert ihn in der
     Anmeldeinformationsverwaltung, auf anderen Systemen gilt er für die laufende Sitzung.
     Adzuna erhält Titel, Ort und Zugangsdaten.
   - **Alle Suchwörter im Titel** und **Zielregion erforderlich** schließen Stellen aus, sonst
     beeinflussen Titel und Ort nur die Reihenfolge.
3. **Live suchen:** Die App bleibt währenddessen bedienbar, Treffer werden nach jeder Quelle gespeichert.
   Mit **Merken** und **Ignorieren** zur nächsten neuen Stelle wechseln, per Wischfeld oder mit `Alt+M`
   und `Alt+I`. `Strg+Z` nimmt die letzte Entscheidung zurück, `Strg+1` bis `Strg+7` öffnen die Seiten.
   Wischen sendet nie eine Bewerbung.
4. **Treffer:** nach Status, Passung, Umkreis, Alter, Arbeitszeit, Vertrag, Sprache, Stufe, Quelle und
   Gehalt filtern. Dieselbe Stelle aus mehreren Quellen erscheint einmal, **Gehört nicht zusammen** trennt
   sie. **Aktualisiert laut Quelle** nennt das vom Anbieter gemeldete Datum. **Textänderung erkannt am**
   zeigt, wann JobFINDER einen geänderten Titel oder Anzeigentext bemerkt hat. Beide Angaben stehen
   auch im CSV-Export. Für den Altersfilter zählt das Veröffentlichungsdatum.
   Mehrere Fundorte derselben Stelle teilen sich Status, Notiz, Aufgabe und
   Wiedervorlage. In der Liste steht die Arbeitgeberanzeige zuerst. Bei einer
   falschen Zuordnung trennt **Gehört nicht zusammen** die Einträge. Gesendete
   Bewerbungen und Dokumente bleiben beim tatsächlichen Fundort.
   **Suchhinweis** heißt: Der Text ist nur ein Ausschnitt, die Anzeige also auf der Zielseite lesen.
   „Nicht mehr gefunden“ gilt nur nach vollständigem Abruf eines Arbeitgeberboards. Ohne Angabe der Quelle
   liest die App Stufe, Arbeitszeit, Vertrag, Sprache und Gehalt aus dem Text. Das kann falsch sein.
5. **Lebenslauf:** TXT, Markdown, DOCX oder PDF mit Textebene importieren. PDF und DOCX bis 10 MB bleiben
   unverändert gespeichert. Kenntnisse mit Fundstelle prüfen und bestätigen. Die Passung berücksichtigt auch die im Suchprofil gewünschten Kenntnisse.
   Kontaktdaten und Anlagen (PDF) ebenfalls hier eintragen. Grenzen: Datei 20 MB, Text 2 MB.
6. **Stelle öffnen und Unterlagen vorbereiten:** Entwurf aus belegten Passagen, Gerüst für das Anschreiben,
   Checkliste und Gesprächsfragen. Nach der Bestätigung als PDF, Word oder Text ausgeben, einzeln oder als
   **Bewerbungsmappe**. Verschlüsselte PDFs werden abgelehnt, digitale Signaturen gelten in der Mappe
   nicht mehr. Die PDF-Dateien enthalten die benötigten Zeichen der Schrift Carlito, darunter
   erweiterte lateinische und kyrillische Buchstaben. Fehlende Zeichen nennt die App vor dem Export.
   Der eigene Lebenslauf gilt für die Unterlagen als bestätigt. Neue persönliche
   Angaben ohne Beleg im Lebenslauf einzeln prüfen. Danach die fertigen Unterlagen
   für diese Stelle freigeben. Eine Anforderung der Firma belegt keine eigene Erfahrung.
   Der **E-Mail-Entwurf** bleibt bei dieser Stelle gespeichert. Änderst du
   Betreff oder Nachricht, prüfe die zusätzlichen Angaben vor dem Speichern
   als `.eml`-Datei. Solange Angaben offen sind, kannst du sie auch direkt im
   Entwurf korrigieren. Bei mehreren Kontakten schlägt die App nur eine
   eindeutig zugeordnete Anrede vor. Stimmen gespeicherte Anrede und Empfänger
   nach einem Wechsel nicht mehr überein, bleibt der Text zur Korrektur stehen.
   Beim Öffnen über die App muss der gespeicherte Entwurf mit der freigegebenen
   Archivkopie übereinstimmen. Die App verschickt nichts.
7. **Bewerben:** über die Originalanzeige oder mit der [Browserassistenz](rust-browser.md). Auch „Nur
   ausfüllen“ kann Daten an den Arbeitgeber übertragen. Die App warnt, wenn es für die Stelle schon eine
   Bewerbung gibt, auch in anderen Profilen. Bei „Versand prüfen“ zuerst beim Anbieter nachsehen. Eine zu
   Unrecht aufgehobene Sperre kann zu einer doppelten Bewerbung führen. Hinweise auf auffällige
   Textstellen sind kein Urteil, und ohne Hinweis ist eine Anzeige nicht geprüft.
8. **Bewerbungen:** Status, Datum, Weg, Kontakte, Termine und Wiedervorlage pflegen. Fällige
   Wiedervorlagen und Termine der nächsten 7 Tage stehen beim Start mit Profilnamen auf der Suchseite.
   Die App öffnet das zuletzt verwendete Profil. Ein Klick auf eine Aufgabe führt direkt zur richtigen
   Stelle, auch in einem anderen Profil. Wiedervorlagen und Termine lassen sich als
   Kalenderdatei speichern. Die Kennung einer Wiedervorlage wird beim ersten
   Export im Profil gespeichert. Hast du dieselbe Wiedervorlage schon aus
   einer älteren Version in deinen Kalender übernommen, prüfe beim ersten
   erneuten Import auf einen doppelten Eintrag. Bestehende Gesprächstermine
   behalten ihre Kennungen. Es gibt keine Systembenachrichtigung.
9. **Nachweis:** Bewerbungen je Monat als CSV, PDF oder Word. Fehlende Angaben sind aufgelistet. Ob eine
   Behörde die Übersicht anerkennt, bitte dort erfragen.
10. **Einstellungen:**
    - **Geplante Suche:** standardmäßig aus, alle 6, 12 oder 24 Stunden, nur bei geöffneter App. Eine
      verpasste Suche wird einmal nachgeholt. Beworben wird nie automatisch.
    - **OpenAI (optional):** Einzelanalysen senden die Anzeige und nur bei gesetztem Haken den Lebenslauf.
      Kosten sind möglich. Antworten bleiben bei der Stelle gespeichert, der Schlüssel gilt nur bis zum
      Beenden.
    - **Nach neuer Version suchen** fragt nur auf Klick bei GitHub nach und lädt nichts herunter.

**Was den Rechner verlässt:** Suchbegriffe und Ort bei der Websuche (über SearXNG an Suchmaschinen), bei
Adzuna und beim Öffnen eines Portal-Links, der Firmenname bei der Firmenrecherche. Feeds und
Arbeitgeberboards werden ohne Suchbegriffe geladen, bewertet wird lokal. Eine bereits laufende lokale
SearXNG-Instanz mit JSON-Format lässt sich in den Einstellungen für die Sitzung hinterlegen.

## Gehaltsorientierung in Deutschland

Eine Stelle öffnen und **Gehaltsorientierung in Deutschland** aufklappen. Für
einen erkannten Arbeitsort wie Köln ist Nordrhein-Westfalen vorausgewählt.
Bei mehreren erkannten Bundesländern oder einem unbekannten Ort die Region
selbst wählen. Auch ein bundesweiter Vergleich ist möglich.

Der Median teilt die Beschäftigten in zwei gleich große Hälften. Die Spanne
zwischen dem 25. und 75. Perzentil zeigt, was die mittleren 50 Prozent
verdienten. Die Angaben beziehen sich auf das monatliche Bruttoentgelt
der sozialversicherungspflichtig Vollzeitbeschäftigten der Kerngruppe
über alle Berufe hinweg. Auszubildende gehören nicht zu dieser Gruppe.
Die Werte bleiben von der Vergütung der Stelle,
dem Gehaltsfilter, der Bewertung und dem CSV-Export getrennt.

Quelle ist die [Statistik der Bundesagentur für Arbeit, Analyse zur Entgeltstatistik 2025, Abbildung 12](https://statistik.arbeitsagentur.de/DE/Statischer-Content/Statistiken/Fachstatistiken/Beschaeftigung/Generische-Publikationen/Blickpunkt-Arbeitsmarkt-Analyse-zur-Entgeltstatistik.pdf#page=18).
Die Zahlen nach Arbeitsort zum 31.12.2025 sind lokal hinterlegt.
Es gelten die [Nutzungshinweise der Statistik der BA](https://statistik.arbeitsagentur.de/DE/Home/Service/Impressum/impressum_node.html).
Für einzelne Berufe gibt es einen separaten Link zum Entgeltatlas.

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

**Wenn ein Profil nicht lesbar ist.** Beim Start kannst du ein anderes
Profil öffnen oder eine Sicherung prüfen. Das Öffnen eines anderen Profils
ändert den defekten Eintrag nicht. Eine bestätigte Wiederherstellung
ersetzt alle Profile und legt den bisherigen Stand im Unterordner
`backups` ab. Auch nach einem Neustart warten geplante Suchen auf deine
Profilwahl. Sobald du ein Profil öffnest, können fällige Suchen starten.

**Wenn die Datenbank nicht lesbar ist.** Schließe JobFINDER, kopiere den
gesamten oben genannten Datenordner samt Unterordnern an einen sicheren,
privaten Ort und hole fachkundige Hilfe zur Wiederherstellung. Lass die
Originaldateien unverändert. Auch eine beschädigte Datenbank kann noch
Einträge und Versandsperren enthalten, die in älteren Sicherungen fehlen.

**Wechsel von 0.1.x auf den aktuellen Entwicklungsstand.** Beim ersten Start
sichert die App den alten Arbeitsbereich, bevor sie das Datenformat auf Stand 3
anhebt. Ist die Sicherung nicht möglich, bleibt der alte Stand erhalten.
Versionen bis einschließlich 0.1.2 öffnen den aktualisierten Arbeitsbereich
danach nicht mehr. So können sie beim Speichern keine neuen Felder verlieren.
Eine Rückkehr zum alten Programm erfordert eine getrennte Kopie der vorherigen
Sicherung und enthält keine späteren Änderungen.

Unter Linux und macOS legt die App neue Datenordner, Sicherungen, temporäre
Browserprofile und ausgegebene Unterlagen nur für das eigene Benutzerkonto an.
Vorhandene Ordner und Quelldateien behalten ihre Rechte. Bei einem geteilten
Rechner die Zugriffsrechte älterer Bestände separat prüfen. Datenbank,
Sperrdatei und Datenbankjournale lassen sich im Arbeitsbereich nicht als
Ziel einer Ausgabe wählen.

**Automatische Sicherungen** liegen im Ordner `backups` und werden nicht
aufgeräumt. Sie enthalten auch Daten, die später in der App gelöscht wurden.
Wer Daten vollständig entfernen will, muss diese Dateien ebenfalls löschen.

**CSV:** Stellen oder nur Bewerbungen lassen sich für Excel exportieren. Die
Datei enthält auch Notizen, Bewerbungsstatus und nächste Aufgabe. Der
Bewerbungsexport bündelt mehrere Fundorte derselben Stelle und verwendet für
eine Bewerbung die damalige Anzeige. Zwei getrennte Bewerbungen bleiben zwei
Zeilen. Der vollständige Stellenexport enthält weiterhin alle Fundorte.
Eigene Tabellen lassen sich mit Spaltenzuordnung und Vorschau importieren.
Zeilen mit mehr Werten als Spalten werden mit ihrer Zeilennummer angezeigt
und ausgelassen. Vorhandene Stellen ändert der Import nicht.

**Daten der früheren Python-Version:** Programm beenden, die Datenbank
(Migrationsstand 0008) kopieren und die Kopie in **Einstellungen** auswählen.
Übernommen werden Profile, aktiver CV-Text, Stellen, Status, Notizen,
Versandsperren und gemerkte Firmen-Boards. Ein Bericht nennt, was ausgelassen
wurde, etwa inaktive CVs, Fakten, Entwürfe und alte Läufe. PostgreSQL und
Originaldateien werden nicht übernommen. Ein Fehler bricht den ganzen Import
ab. Die Quelldatei bleibt unverändert.

Löschen des Lebenslaufs entfernt auch Originaldatei, Entwürfe, Anschreiben und
KI-Antworten. Ob exportierte Fassungen und Anlagen ebenfalls verschwinden, fragt
die App. Löschen eines Profils entfernt auch Treffer und Verlauf. Davor entsteht
eine Sicherung, die das Profil noch enthält. Die formularbezogenen Versandsperren bleiben
erhalten. Exportierte Dokumente und von Dritten empfangene Daten müssen
separat behandelt werden.

## Lizenz und Quellcode

Copyright (C) 2026 justStellaxo. Freie Software unter der GNU AGPL, Version 3
oder später, ohne Gewährleistung. Der Text liegt als `LICENSE` bei, der Quellcode
unter <https://github.com/justStellaxo/Job-FAInder>. Der Quellcode des
mitgelieferten SearXNG-Dienstes liegt im Ordner `searxng/sources`.

## Aufbewahrte Bewerbungen

Unter **Exportierte und übergebene Fassungen** lässt sich bei der jeweiligen
Stelle die fertige Datei erneut speichern. Dazu gehört auch der vollständige
Mailentwurf mit seiner Anlage. Änderungen am Lebenslauf und das Löschen
eines Zeugnisses ändern frühere Fassungen nicht. Bei älteren Einträgen ist
unter Umständen nur der Text vorhanden.

Die Browserassistenz hält ihre bereitgestellte Datei fest und nennt die
von ihr ausgefüllten Kontaktdaten. Antworten, die du selbst im Browser
eingibst, sieht die App nicht. Bei unklarem Versand bitte im Browser und
im Postfach nachsehen. Keine neue Bewerbung starten, solange das offen ist.

Eine Fassung kann persönliche Daten enthalten und vergrößert auch eine
Sicherung. Unter **Lebenslauf** kannst du beim Löschen entscheiden, ob
die Fassungen mit entfernt werden. Frühere Sicherungen und separat
gespeicherte Ausgaben bleiben auf dem Datenträger.
