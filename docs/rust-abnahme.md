# Funktionsstand und Abnahme der Rust-App

Stand 31.12.2026. Die Rust-App ersetzt die frühere Python-Version.
Ihr letzter Stand ist in Commit `0267f08` zu finden. Die Kriterien stehen
im [Anforderungsabgleich](anforderungsabgleich.md). Die Prüfberichte zu
[UI](audit-ui.md) und [Standalone](audit-standalone.md) betreffen den alten Stand.

JobFINDER ist eine Vorabversion für einen Einzelplatz. Der mitgelieferte
SearXNG-Dienst läuft getrennt von der App. Er und die optionalen
[Hilfsprogramme für Glimmer unter Linux](../tools/glimmer/README.md)
verwenden Python. Die Formularassistenz benötigt Chrome oder Chromium.

## Funktionen und Grenzen

Was umgesetzt, aber noch nicht unter echten Bedingungen geprüft ist, steht in der
[Aufgabenliste](aufgaben.md).

| Bereich | Stand | Grenze |
| --- | --- | --- |
| Suche | 10 Arbeitgeberplattformen mit 11 Zugängen, [88 Arbeitgeber](arbeitgeber.md) zur Auswahl, 10 Feeds, SearXNG, [Adzuna](adzunapruefung.md) mit eigenem Schlüssel, 116 externe Portale | [Karriere.NRW](feeds.md) liefert die erste Seite, andere Quellen mehrere Seiten bis zur sichtbaren Obergrenze. Portale werden nur im Browser geöffnet. Recruitee verlangt laut Anbieter ab 10.02.2027 einen Token des Arbeitgebers. |
| Eigene Stellen | Von Hand, aus einem Link, aus Jobalarm-Mails, aus CSV-Tabellen | Gelesen werden nur Seiten mit `JobPosting`-Daten oder erkennbarem Board. |
| Regeln je Quelle | Tabelle mit Zugriffsart, Obergrenze, Abrufabstand, Regel-Link und Prüfdatum; Abrufabstände gelten auch nach Neustart | Bei fehlender Freigabe gilt die [dokumentierte eigene Regel](zugriffsregeln.md) für reine Browserlinks. |
| Protokoll | Je Quelle geladen, übernommen, gefiltert mit Grund, verworfen, Dauer, Kürzung, ausgefallene Suchmaschinen | Ein Abbruch kann bis zu 20 Sekunden dauern, wenn ein Server nicht antwortet. |
| Regelbetrieb | Geplante Suche, neue, geänderte und nicht mehr gefundene Stellen | Nur bei geöffneter App. „Nicht mehr gefunden“ nur nach vollständigem Abruf eines Arbeitgeberboards. |
| Bewertung | „Passung zum Profil“ mit Punkten je Bereich, Berufe in Deutsch und Englisch, Umkreis, verneinte Kenntnisse zählen nicht, Neubewertung nach Profiländerung | Feste Regeln und Wortlisten, nicht jeder Beruf ist enthalten. Keine Erfolgswahrscheinlichkeit. |
| Arbeitsmodell | Deutsch und Englisch, auch Absagen, Tage und Prozentangaben; unklare Stellen bleiben sichtbar | Einfache Regeln, Irrtum möglich. |
| Filter | Status, Passung, Umkreis, Alter, Arbeitszeit, Arbeitsmodell, aktive Angebote, Vertrag, Sprache, Stufe, Quelle und Gehalt je Profil | Angaben „aus Text erkannt“ können falsch sein. |
| Dubletten | Gruppen über Quellen hinweg mit gemeinsamem Status, dauerhaft trennbar | Bei sehr kurzen Texten reichen übereinstimmende Angaben zu Titel, Firma und Ort. |
| Bewerbungen | 11 Status, Datum, Weg, Fundort, Kontakte, Termine, Verlauf, festgehaltene Anzeige und Fassungen, Warnung vor Doppelbewerbung, Kalenderdatei, Rückgängig | Keine Systembenachrichtigung. |
| Nachweis | Übersicht je Monat als CSV, PDF oder Word, Zahlen je Monat und Fundort | Kein amtliches Formular. |
| Unterlagen | Original als PDF oder DOCX, Entwurf je Stelle, Anschreiben, Anlagen, Mappe als eine PDF, E-Mail-Entwurf, Checkliste | Keine OCR, ein aktiver Lebenslauf je Profil. [Erweiterte lateinische und kyrillische Buchstaben](dokumentenpruefung.md#mehrsprachige-namen--27122026) sind geprüft. Bei fehlenden Zeichen nennt der Export die betroffenen Zeichen. |
| KI | Optionale Einzelanalyse, Gesprächsvorbereitung und [Lebenslaufvorschläge](rust-desktop.md#lebenslauf-mit-ki-anpassen) mit geprüften Zitaten | Kostenpflichtig mit eigenem Sitzungsschlüssel. Die Tests verwenden lokale Beispielantworten. Eine zutreffende Bedeutung muss der Nutzer prüfen. |
| Browserassistenz | Ausfüllen oder ein einzelner freigegebener Versand | [Grenzen](rust-browser.md). Die Feldstruktur eines öffentlichen Formulars wurde geprüft. Ausfüllen ausschließlich in lokalen Tests. |
| Sicherung | Sichern, geprüftes Wiederherstellen, automatische Sicherung vor Formatänderungen und vor dem Löschen eines Profils, CSV-Export und -Import | Automatische Sicherungen werden nicht aufgeräumt. |
| Alte Datenbank | Import von Profilen, aktivem CV-Text, Stellen, Status, Notizen, Sperren und Boards | [Umfang](rust-desktop.md). Keine Fakten, Entwürfe, inaktiven CVs oder PostgreSQL-Daten. |
| Bedienbarkeit | Namen und Rollen für Bildschirmleser, Tastaturbedienung, Kontrast, Layout bei 200 % | [Windows UI Automation und Orca unter Linux](screenreaderpruefung.md) mit aufgezeichneten Werten. Hör- und Braille-Tests bleiben offen. |

**Mit der Python-Version entfallen:** Web-API und Dashboard, Docker,
PostgreSQL, Hintergrunddienst, gemeinsame KI-Planung für mehrere Stellen,
OCR, mehrere Lebenslaufversionen und Modell-Evaluation.

## Abgleich mit den Anforderungen

Die [172 einzeln geprüften Kriterien](abnahme-kriterien.md) nennen jeweils
den Test oder das datierte Prüfprotokoll. Die [Aufgabenliste](aufgaben.md)
erklärt, welche Prüfmittel fehlen. Bei der Übernahme älterer Daten gelten
die [vereinbarten Grenzen des Altimports](funktionsvergleich.md#wechsel-mit-einer-alten-datenbank).

Für das Bewerben gilt die [Entscheidung zum Lebenslauf](anforderungsabgleich.md#a-06-lebenslauffakten-wirklich-bestätigen-lassen).
Der eigene Text gilt als bestätigt. Neue persönliche Aussagen brauchen vor
der allgemeinen Freigabe eine Einzelbestätigung. Das gilt auch für geänderte
E-Mail-Entwürfe.

## Prüfungen

### Oberfläche nach 0.4.1 am 31.12.2026

Der [Rundgang](rundgang.md) zeigt den Einstieg, alle sieben Seiten,
die Stellenansicht, die Berechnung der Passung, eine Bewerbungsmappe und
die Terminliste. Die 13 Aufnahmen stammen aus echten Fenstern der Linux-App
mit erfundenen Daten. Es gab dabei keine externen Suchanfragen und keinen
Versand. Die veröffentlichten Pakete 0.4.1 bleiben unverändert.

Für die Gegenprobe wurde die Programmdatei aus dem Linux-Testpaket
`0f0f9df` entpackt. Mit demselben Beispielprofil und denselben
Fenstergrößen entstanden 13 neue PNG-Dateien. Alle stimmten Byte für Byte
mit den Bildern im Rundgang überein.

Im [schmalen Fenster](bilder/schmal.png) mit 650 × 1.080 Bildpunkten
ersetzt ein Menü die Seitenleiste. Die nächsten Schritte stehen dann unter
der jeweiligen Stelle. Die Aufnahmen aus der [Windows-Paketprüfung](https://github.com/justStellaxo/Job-FAInder/actions/runs/52882198292/job/163713402956)
zeigen den Einstieg, eine geplante Suche und die erweiterten Filter
bei 1.024 × 697 Bildpunkten. Die Prüfung unter Linux umfasste auch
1.180 × 800 und 850 × 590 Bildpunkte sowie die Bedienung bei doppelter
Textgröße. Bei einer Breite von 425 Punkten rücken die Hinweise zur
Quelle der Ortsdaten und zum Profil in eine eigene Zeile. Kontrollkästchen
haben gerade Seiten, Optionsfelder sind rund.

- Beim Verkleinern der [Quellenliste](../native/ui/tests/shell/keyboard/polish.rs)
  behält die gewählte Quelle den Tastaturfokus. Die Leertaste ändert nur diese
  Auswahl. In den Suchfeldern bleiben die Eingaben erhalten und lassen
  sich auch nach dem Verkleinern mit Strg+Z zurücknehmen.
- Die [Erklärung zur Passung](../native/ui/tests/shell/keyboard/posting.rs)
  bleibt in schmalen Fenstern lesbar und meldet, ob sie geöffnet ist.
- Bei [mehrzeiligen Links im Nachweis](../native/ui/tests/shell/keyboard/proof.rs)
  genügt ein Tabstopp. Der Hinweis zu ungeklärtem Versand geht den Exporten voraus.
- Die [Kontrastprüfung](../native/ui/design/tests.rs) umfasst die Statusfarben,
  die Beschriftung und die Umrandung der Eingabefelder. Der [Statusbereich](../native/ui/tests/shell.rs)
  behält beim Schließen eines Fehlers seine Kennung.

Auf Linux bestanden mit `0f0f9df` alle 1.294 regulären Rust-Tests, die
Formatprüfung und Clippy. 19 gesonderte Tests waren in diesem lokalen
Lauf ausgenommen. Die Paketprüfungen für [Windows und Linux](https://github.com/justStellaxo/Job-FAInder/actions/runs/52882198292)
sowie [macOS](https://github.com/justStellaxo/Job-FAInder/actions/runs/52882221448)
bestanden ebenfalls. Dazu gehörten je vier Tests mit lokalen
Bewerbungsformularen. Die Linux-Prüfung umfasste außerdem die Filter für
5.000 gespeicherte Stellen und den Fensterstart unter X11 und Wayland.
Beim Test des entpackten Programms blieben alle drei Stellen aus der
geplanten Demo nach dem Neustart erhalten. Lebenslauf, Rolle, Ort und
Kontakt ließen sich aus der Zwischenablage übernehmen und speichern.

Auch die [Prüfung der Abhängigkeiten](https://github.com/justStellaxo/Job-FAInder/actions/runs/52882198356)
einschließlich der vier angepassten Linux-Bibliotheken bestand. Im
regulären Prüflauf blieben fünf Hinweise auf nicht mehr gepflegte Pakete.
Der [Bericht zum Bildschirmleser](screenreaderpruefung.md) beschreibt die
getrennte Prüfung mit Orca.

### Unabhängige Stichprobe am 28.12.2026

Ein zweiter Prüfer hat mehr als 50 der 172 Kriterien mit dem Quelltext
verglichen. Bei 27 Gegenproben wurde das geprüfte Verhalten absichtlich
gestört. In 20 Fällen scheiterte wie erwartet der genannte Test. Zwei weitere
bemerkten nur andere Tests, deren Namen jetzt in der Liste stehen.

| Befund | Ergebnis |
| --- | --- |
| Vertauschte Zeiträume und Rollen galten als wörtliche Übernahme (A-06.3). | Korrigiert, mit Einzelbestätigung |
| „Grundkenntnisse in Rust“ konnte zu „Ich nutze Rust“ werden (A-06.3). | Korrigiert, mit Einzelbestätigung |
| „Remote: 100 %“ blieb unbekannt, das Einrichten von Homeoffice-Arbeitsplätzen galt als Remote (A-01.2). | Korrigiert |
| Kein Test bemerkte, wenn „Nur ausfüllen“ gesendet oder die Datei nicht archiviert hätte (U-08, B-05.2). | Verhalten war richtig, Test ergänzt |
| Der Test zum Wischen prüfte nur eine Richtung (A-08.3, N-4). | Verhalten war richtig, Test ergänzt |

Bei zwei weiteren Störungen scheiterte der genannte Test nicht. Sie betreffen die erneute Kontrolle einer
geänderten Anzeige (B-04.4) und die letzte Feldprüfung vor dem Klick
(A-08.4). Beide sind vermutlich doppelt abgesichert. Nachgewiesen
ist das nicht.

Grenzen der neuen Regeln: Ist ein Lebenslauf ohne erkennbare Absätze
gegliedert, fragt die App bei vertauschten Stationen nicht nach. Auch ein
einzelner Aufgabenpunkt, der zu einer anderen Station verschoben wird,
bleibt ohne Rückfrage. Einschränkungen erkennt sie an einer festen Wortliste.
Sternbewertungen gehören nicht dazu.

### Bedienung und Pakete von 0.3.0 am 27.12.2026

Der [geprüfte Quellstand `1f89100`](https://github.com/justStellaxo/Job-FAInder/tree/1f891004a1d99ec426fa881226c708b06b8b6606)
enthält die [Änderungen an Suche, Profil und Lebenslauf](bedienpruefung.md).
Vor dem Push bestanden Formatprüfung, Clippy mit Warnungen als Fehler
und alle 942 regulären Tests unter Linux. Auch im optimierten Build liefen
diese 942 Tests erfolgreich. Die getrennten Prüfungen haben eigene
Voraussetzungen, etwa einen Browser, ein Testfenster oder erzeugte Dateien.

Der [Durchlauf für Windows und Linux](https://github.com/justStellaxo/Job-FAInder/actions/runs/52174632261)
bestand alle zehn Aufträge. Auf beiden Systemen liefen auch die vier
Browserprüfungen mit lokalen Seiten.

| Prüfung | Ergebnis |
| --- | --- |
| [Linux, Ubuntu 24.04](https://github.com/justStellaxo/Job-FAInder/actions/runs/52174632261/job/161337586533) | 942 reguläre Tests bestanden |
| [Linux, optimierte App](https://github.com/justStellaxo/Job-FAInder/actions/runs/52174632261/job/161337586525) | X11, Wayland ohne X11, alle 54 Schritte bei 5.000 Stellen und der Abgleich der 172 Kriterien |
| [Linux, entpacktes Archiv](https://github.com/justStellaxo/Job-FAInder/actions/runs/52174632261/job/161338671918) | Profil, geplante Suche, Neustart, Zwischenablage, Tastatur und gesperrte Aktionen |
| [Windows](https://github.com/justStellaxo/Job-FAInder/actions/runs/52174632261/job/161337586426) | 933 reguläre Tests bestanden |
| [Windows, entpacktes ZIP](https://github.com/justStellaxo/Job-FAInder/actions/runs/52174632261/job/161340035270) | Suche im minimierten Fenster, Öffnen der Suchoptionen und weiteren Filter, Namen, Rollen und Zustände der Bedienelemente |

Die [Prüfung der Unterlagen](dokumentenpruefung.md) umfasst die
PDF-Mappe, Thunderbird unter beiden Systemen und den Monatsnachweis.
Der [Bildschirmlesertest](screenreaderpruefung.md) beschreibt den Ablauf
unter Linux und grenzt ihn von der noch offenen Windows-Hörprobe ab.

**Erneute Prüfung mit dem entpackten Linux-Paket unter Ubuntu 26.04.1**

- [Wechsel von 0.1.2 und 0.2.0](../packaging/linux/upgrade.py) mit je einem
  Testbestand. Profil, Stellen, Notizen, Entwürfe und Anlagen blieben
  erhalten, bei 0.2.0 auch die benannte Suche. Die Sicherung enthielt den
  alten Stand. Beim Versuch, die aktualisierte
  Datenbank mit der vorherigen App zu öffnen, verweigerte diese den Zugriff.
  Die Datenbank blieb dabei bytegleich.
- Sieben Bildschirmseiten, Suche mit zwei Textfeldern, einzelne Rollen
  entfernen, Ort eingeben, nur den passenden Treffer öffnen. Der
  [Bedienversuch](bedienpruefung.md#gegenprobe-im-linux-paket) enthält auch
  den Abbruch ohne KI-Schlüssel und den Tabellenimport. Bei der
  [Websuche mit lokaler Gegenstelle](quellenpruefung.md#linux-paket-030)
  blieben von zwölf Hinweisen die beiden erwarteten Einzelanzeigen.
- Unter X11 waren Abbruch, Öffnen und dreimaliges Speichern im GTK-Dialog
  möglich. Unter Wayland mit Sway öffnete die App ohne X11 eine selbst
  angelegte Sicherung zur Vorschau. Original und Kopie bestanden die
  Datenbankprüfung und enthielten je ein Profil ohne Versandversuch.
- Die vier lokalen Browserprüfungen und der Test mit Thunderbird verwendeten
  eine vom Netz getrennte Umgebung. Die Prüfungen der Bewerbungsformulare
  arbeiteten mit erfundenen Daten. Es gab weder einen Versand noch eine
  kostenpflichtige KI-Anfrage.

**Bibliotheken unter Linux**

Der [erste Prüflauf](https://github.com/justStellaxo/Job-FAInder/actions/runs/52169058837)
meldete [RUSTSEC-2026-0724](https://rustsec.org/advisories/RUSTSEC-2026-0724)
in zwei Fassungen der D-Bus-Bibliothek `zbus`. Bei der Dateiauswahl
entfiel die betroffene Abhängigkeit mit dem Wechsel zu `rfd` 0.18.
Für die Anbindung von Bildschirmlesern war noch `zbus` 4 erforderlich.
JobFINDER übernimmt dafür die [Korrektur des Projekts](https://github.com/z-galaxy/zbus/pull/2251).
Die [Tests des Nachrichtendecoders](../native/linux_accessibility.rs)
prüfen unbekannte Erweiterungen und weiterhin unzulässige Eingaben.

Der [erneute Prüflauf](https://github.com/justStellaxo/Job-FAInder/actions/runs/52174632230/job/161337585726)
bestand. Eine [zusätzliche Prüfung](../packaging/audit_backport.py)
vergleicht die lokalen Bibliotheken mit festgehaltenen Prüfsummen
und kontrolliert die ursprünglichen Pakete getrennt auf neue Meldungen.
Die [Herkunft von zbus](../vendor/zbus/NOTICE) und die
[Änderung für AccessKit](../vendor/accesskit_atspi_common/NOTICE) sind
mit Lizenztexten im Linux-Paket enthalten. Für die neu gemeldete
Schwachstelle gibt es keine Ausnahme in der Audit-Konfiguration.

Sieben Hinweise auf nicht mehr gepflegte Bibliotheken bleiben bestehen
(`chrono`, `fxhash`, `paste`, `ttf-parser`, `zbus_names`, `zvariant` und
`zvariant_derive`). Die [beiden bestehenden Ausnahmen](../.cargo/audit.toml)
betreffen `quick-xml` beim Übersetzen der Bildschirmleseranbindung.
Die oben beschriebenen Korrekturen gehören zum Stand 0.3.0. Das bereits
veröffentlichte Linux-Paket 0.2.0 ist unverändert.

Am 29.12.2026 kamen zwei Meldungen dazu:
[RUSTSEC-2026-0740](https://rustsec.org/advisories/RUSTSEC-2026-0740) für
`zbus` und [RUSTSEC-2026-0741](https://rustsec.org/advisories/RUSTSEC-2026-0741)
für `zvariant`. Ein anderes Programm auf demselben Rechner konnte damit die
Verbindung zum Bildschirmleser beenden oder viel Speicher belegen. Für die
Fassungen 4.x gibt es keine Korrektur des Projekts. JobFINDER überträgt sie
deshalb aus der [Änderung für 5.x](https://github.com/z-galaxy/zbus/pull/2273),
soweit die Fehler in 4.x vorkommen und die App sie erreichen kann. Zu jedem
der 34 Teile steht die Entscheidung in der [Herkunft von zbus](../vendor/zbus/NOTICE).
Die Änderungen an [zvariant](../vendor/zvariant/NOTICE) und
[zvariant_derive](../vendor/zvariant_derive/NOTICE) sind dort beschrieben.
Auch hier gibt es keine Ausnahme in der Audit-Konfiguration.

Die [Tests](../native/linux_accessibility.rs) brauchen weder einen Bus noch
ein Netz. Jede übernommene Korrektur wurde zur Gegenprobe einzeln
zurückgenommen, dann schlug jeweils ein Test fehl.

Dazu kam am 30.12.2026 ein Versuch von Hand mit einem kleinen Programm am
echten `dbus-daemon`. Eine einzige Nachricht mit einem unbekannten Merker
beendete die Verbindung der bisherigen Fassung. Die neue antwortete weiter.

Eine unabhängige Prüfung verglich beide Fassungen mit rund 30.000 erzeugten
gültigen Nachrichten. Die neue las sie gleich, bis auf eine Regel für
Empfänger, die jetzt der D-Bus-Spezifikation folgt. Das
fertige Linux-Paket bestand den [Test mit dem Bildschirmleser Orca](screenreaderpruefung.md#paketprüfung-041-am-30122026).

Zwei Grenzen bleiben. Verschachtelte Werte belegen beim Lesen weiterhin ein
Vielfaches ihrer Größe, in den Messungen bis etwa zum 700-fachen statt vorher
zum 2.320-fachen. Und das Lesen dauert: 128 KiB mit sehr tief verschachtelten
Werten brauchten vorher wie nachher gut zwei Sekunden. Ein Programm auf
demselben Rechner kann die App mit solchen Nachrichten also weiterhin
bremsen. Die Korrektur gehört zum Stand 0.4.1.

### Speicherbedarf der Plattformprüfung

Am 27.12.2026 wurden die [bisherige Prüfung](https://github.com/justStellaxo/Job-FAInder/actions/runs/52174632261)
und der [erste Lauf mit einem Rechner je Plattform](https://github.com/justStellaxo/Job-FAInder/actions/runs/52178050120)
verglichen. Der Quellcode von App und Paketbau blieb gleich. Beide
Durchläufe bestanden unter Windows und Linux einschließlich der Tests
mit den entpackten Archiven. Der neue Lauf bestätigte die 942 regulären
Tests unter [Linux](https://github.com/justStellaxo/Job-FAInder/actions/runs/52178050120/job/161348685069)
und die 933 unter [Windows](https://github.com/justStellaxo/Job-FAInder/actions/runs/52178050120/job/161348685406).
Auf beiden Systemen kamen jeweils vier Browserprüfungen und 14 Prüfungen
zum Paketbau ohne echte Signaturschlüssel hinzu.

| Messwert bei GitHub | Vorher | Nachher |
| --- | ---: | ---: |
| Ausgeführte Aufträge | 10 | 2 |
| Gespeicherte Testdateien | 7 | 3 |
| Größe der Testdateien in Byte | 309.977.415 | 155.840.955 |
| Aufbewahrung der automatisch gebauten Pakete | 90 Tage | 1 Tag |
| Größe × Zeit bis zum Ablauf in GiB-Stunden | 313,96 | 3,48 |
| Summe der Laufzeiten aller Aufträge | 20 min 57 s | 26 min 23 s |
| Vom ersten Start bis zum letzten Ende | 8 min 23 s | 14 min 31 s |

Die [Plattformprüfung](../.github/workflows/desktop-platform.yml) verwendet
die gebaute App und den lokalen Suchdienst direkt auf demselben Rechner.
Dadurch entfielen vier Zwischenarchive mit zusammen 155.300.416 Byte.
Die beiden fertigen Pakete und die Windows-Bilder bleiben bei manuellen
Prüfungen sieben Tage gespeichert. Dateien in Entwürfen und freigegebenen
Versionen bleiben davon unberührt.

Für den Vergleich zählen die von GitHub gemeldeten Größen der hochgeladenen
Dateien ohne Protokolle oder Zwischenspeicher. Die Testdateien belegen
zusammen 49,7 % weniger Platz. Multipliziert man für jede Datei die Größe
mit der Zeit vom Hochladen bis zum vorgesehenen Ablauf und addiert die
Werte, ergibt sich eine Verringerung um 98,9 %.

Die Laufzeiten beruhen auf Beginn und Ende der einzelnen Aufträge.
Die neue Prüfung dauerte beim ersten Mal länger. Auf beiden Systemen
mussten die Rust-Bibliotheken neu gebaut werden. Beim vorherigen Lauf
waren sie für den Bau der App bereits vorhanden.
Aus diesen beiden Läufen lässt sich keine Geldersparnis ableiten.

### Durchsicht des Quellcodes und der Bedienwege

Für 0.2.0 wurden zusammenhängende Abläufe getrennt untersucht. Vorrang
hatten der Schutz gespeicherter Daten, die richtige Zuordnung von Aussagen
und das Verhindern ungewollter Übergaben. Die [Ergebnisse nach Dringlichkeit](weiterentwicklung.md#ergebnisse-nach-dringlichkeit)
ordnen den Änderungen die passenden Prüffälle zu.

| Bereich | Geprüfte Übergänge | Einzelheiten |
| --- | --- | --- |
| Quellen und Suchlauf | Ausgewählte Dienste, übermittelte Begriffe, Abrufgrenzen, Abbruch, Wiederholung und Zeitplan | [Zugriffsregeln](zugriffsregeln.md) und [Stichproben](quellenpruefung.md) |
| Stellen und Vergleich | Beruf, Ort, Verneinung, Filter, mehrere Fundorte, geänderte Anzeigen und frühere Bewerbungen | [Berufsbezeichnungen](berufspruefung.md) und [Trefferliste](lastpruefung.md) |
| Schreiben und Übergeben | Belege aus dem Lebenslauf, Entwurf, Empfänger, Dateiauswahl, Format und Übergabe an Browser oder Mailprogramm | [Formulare](formularpruefung.md) und [Unterlagen](dokumentenpruefung.md) |
| Daten und Wiederherstellung | Profilwechsel, Rückgängig, Zuordnung beim Import, Versandsperren, Sicherung vor Änderungen und erneutes Öffnen | [Versionswechsel](#versionswechsel-unter-linux) und [Lasttests](#lastmessungen) |
| Sieben Programmseiten | Einstieg, Tastatur, Vergrößerung, Wechsel zwischen Liste und Anzeige, Kontrolle der Angaben und Monatsnachweis | [Ablauf](weiterentwicklung.md#weg-durch-die-app) und [Bildschirmleser](screenreaderpruefung.md) |

Drei getrennte Gegenprüfungen am Stand `136d945` betrafen die Freigabe
nach schnellen Klicks oder einer Textänderung, das Versanddatum bei einem
direkten Statuswechsel und die Blätterrichtung in den Listen. Die
zugehörigen Tests liefen mit den regulären Prüfungen. Die Durchsicht
ersetzt keinen Bedienversuch mit unabhängigen Testpersonen.

Beim anschließenden Test des Tabellenimports am Stand `e341e73`
fehlte nach der Übernahme die sichtbare Markierung für die Tastatur.
Die [Korrektur](https://github.com/justStellaxo/Job-FAInder/commit/2beacd9)
ergänzt neun Prüfungen für Dateiwechsel, Vorschau, Abbruch, Übernahme
und Fehler. Die Gegenprobe am entpackten Programm steht unten.

### Paket und verwendete Funktionen am 27.12.2026

**0.2.0 mit [Quellstand `2beacd9`](https://github.com/justStellaxo/Job-FAInder/tree/2beacd99b7fdd2f141c6ae82dee47d4a149c0e2f)**

Der [Plattformlauf für Linux und Windows](https://github.com/justStellaxo/Job-FAInder/actions/runs/52110326737)
bestand alle zehn Aufträge. Unter [Linux](https://github.com/justStellaxo/Job-FAInder/actions/runs/52110326737/job/161131593857)
bestanden 831, unter [Windows](https://github.com/justStellaxo/Job-FAInder/actions/runs/52110326737/job/161131593735)
824 reguläre Tests. Zusätzlich bestanden auf beiden Systemen jeweils vier
Browserprüfungen. Unter Linux startete die [optimierte App](https://github.com/justStellaxo/Job-FAInder/actions/runs/52110326737/job/161131593983)
mit X11 sowie mit Wayland ohne X11. Der lokale Suchdienst bestand die
Prüfung mit einer Testseite. Die [Windows-Prüfung der Bedienelemente und
der Durchgang mit Orca](screenreaderpruefung.md) verwendeten die entpackten
Programme. Ebenfalls bestanden die [Dokumentenprüfung und beide Offline-Mailtests](dokumentenpruefung.md).

Auf dem [Mac mit Apple Silicon](https://github.com/justStellaxo/Job-FAInder/actions/runs/52110356904/job/161131695755)
bestanden 831 reguläre Tests und vier Browserprüfungen. Nach dem Entpacken
bestanden die Prüfung der lokalen Signatur mit `codesign --verify --strict`,
die Abfrage des lokalen Suchdienstes und der Fensterstart. Die Signatur
ist nicht auf einen Herausgeber ausgestellt. Eine Sichtprüfung am Mac und
die Notarisierung stehen aus.

Auf dem Referenzrechner bestanden sowohl die Entwicklungsfassung als auch
die optimierte Fassung alle 831 regulären Tests. Format und Clippy sowie
die zwölf Prüfungen der Paketwerkzeuge bestanden ebenfalls.
Die Kontrolle der [Einzelbelege](abnahme-kriterien.md) fand alle 172
Kennungen und 642 verschiedene Testnamen in der optimierten Fassung.
Auch alle 93 Verweise im [Arbeitsplan](weiterentwicklung.md) ließen sich
konkreten Tests zuordnen.
Die zusätzlichen Prüfungen stehen in den jeweiligen Protokollen.

Auch alle 266 Namen der Rust-Tests aus [dem Ausgangsstand `d475f72`](https://github.com/justStellaxo/Job-FAInder/tree/d475f722a3d74800d4d91db473e191931eb73ce0)
waren in der optimierten Linux-Fassung weiterhin vorhanden. Keiner der
damals regulären Tests fiel aus dem Standardlauf heraus. Von 585
hinzugekommenen Tests laufen 583 regulär. Die beiden gesonderten Prüfungen
für [Stellentitel im Browser](formularpruefung.md) und die
[Liste mit 5.000 Stellen](lastpruefung.md) liefen mit den dafür benötigten
Programmen und Einstellungen.

**Sichtprüfung am entpackten Linux-Paket 0.2.0** unter Ubuntu 26.04.1
mit X11, ohne externen Netzwerkzugriff. Alle Daten waren erfunden.

- Die sieben Bereiche ließen sich mit `Strg+1` bis `Strg+7` bei 1.180 × 800,
  1.024 × 697 und 850 × 590 Bildpunkten öffnen. Bei 850 × 590 und 200 %
  blieben Menü und Profilwahl erreichbar. Der Wechsel auf eine Spalte
  erhielt die Schreibposition. `Strg+Z` entfernte jeweils den letzten
  Buchstaben aus „RustX“ und „BerlinY“. Die gespeicherten Suchen ließen
  sich im vergrößerten Fenster per Tastatur aufklappen.
- **A-06.2 bis A-06.4** Im Anschreiben erkannte die App „Ich arbeite mit
  Rust und SQL.“ als wörtlichen Satz aus dem Lebenslauf. Für die Passung
  war nur Rust ausgewählt. Die allgemeine Freigabe war verfügbar. Nach
  Ergänzung von „Ich habe 5 Jahre Erfahrung und einen Master.“ verlangte
  sie eine gesonderte Prüfung von Zahl, Abschluss und Erfahrungsangabe.
  Nach den ersten beiden Bestätigungen war jeweils eine weniger offen.
  Nach der dritten Bestätigung führte die Tabulatortaste zur noch leeren
  Gesamtbestätigung.
- **E-Mail per Tastatur** Bei einem Entwurf mit dem Satz aus dem Lebenslauf
  führten Tabulator und Eingabetaste von der Gesamtbestätigung über
  „E-Mail vorbereiten“ ins Empfängerfeld. Die anschließende Eingabe landete
  dort und war nach dem Schließen gespeichert. Das Anschreiben und der
  Status blieben unverändert. Die Versandprüfung ergab keinen Versuch.
- **Bewerbungen und Nachweis** Die Bewerbung als Rust Developer in Berlin
  blieb bei der Aufgabe und im Monatsnachweis erhalten. Nach Änderung
  der Anzeige zeigte die Detailansicht die damalige Bewerbung über der
  neuen Anzeige als Senior Rust Developer in Dresden. Der Hinweis auf den
  fehlenden Fundort im Nachweis öffnete direkt das passende Eingabefeld.
  Die Demo war in einem separaten Profil vom Nachweis ausgeschlossen.
- **Blättern und Bearbeiten** Bei 45 fehlenden Fundorten behielten die
  Tasten für die vorherige und die nächste Seite ihre Richtung. Nach
  dem Rückweg zur ersten Seite landete „Betriebsmesse“ ausschließlich
  bei der ersten Bewerbung. Alle 45 Datumsangaben blieben erhalten.
- **Tabellenimport** Der GTK-Dialog öffnete die Testtabelle mit 25
  Datenzeilen. Die Vorschau meldete 24 Wiederholungen. Beim Blättern
  löste eine weitere Eingabetaste am Ende keinen Import aus. Erst die
  eigene Bestätigung übernahm eine Stelle. Anschließend stand der
  Tastaturfokus auf „Tabelle (CSV) importieren“. Die [Speicherdialoge im
  Monatsnachweis](dokumentenpruefung.md#monatliche-übersicht-aus-dem-linux-paket)
  wurden ebenfalls mit dem entpackten Programm geprüft.
- **Sicherung und Altimport** Im Fenster mit 850 × 590 Bildpunkten
  führte die Tastatur nach dem Speichern zur Schaltfläche für die
  Sicherung, nach dem Öffnen zum Vergleich der Profile. Die Leertaste
  an dieser Stelle ließ die Bestätigung leer. Nach dem Abbruch war
  „Sicherung wiederherstellen“ markiert. Das lokale Profil blieb erhalten.
  Der nächste Dateidialog öffnete die Beispieldatenbank der alten Version.
  Zwei Profile kamen hinzu. Die Eingabetaste am Importbericht startete
  keinen weiteren Import. Die alte Datenbank und die Sicherungsdatei
  blieben bytegenau erhalten.
- **Abbruch und Dateikonflikt beim Sichern** Für den Versuch enthielt
  das zweite von zwei Profilen 40.000 erfundene Anzeigen. Zuerst wurde
  nur der GTK-Speicherdialog geschlossen. Im zweiten Versuch wurde
  während der laufenden Sicherung die Esc-Taste gedrückt. In beiden
  Fällen blieb der Zielordner leer. Im dritten Versuch legte das
  Prüfprogramm eine Datei unter dem gewählten Namen an, während
  JobFINDER die Kopie erstellte. Die App meldete den Fehler und bat um
  einen anderen Namen oder Ordner. Die fremde Datei blieb unverändert.
  Nach jedem Schritt war „Sicherung aller Profile erstellen“ markiert.
  Mit der Eingabetaste und einem neuen Namen gelang die Sicherung.
  Die Kopie war 186.142.720 Byte groß. In der Kopie und im Original
  bestanden die SQLite-Prüfung und der Vergleich aller 40.000 Einträge.
  Beide Profilnamen blieben erhalten. Es gab keinen Versandversuch.
- **N-6** 5.000 gespeicherte Stellen ergaben 250 Seiten. Der Textfilter
  „Pflegefachkraft Hamburg“ lieferte 250 Treffer auf 13 Seiten. Nach dem
  Neustart waren Eingabe, Trefferzahl und erste Titel gleich. Nach dem
  Leeren waren wieder alle 5.000 Stellen sichtbar. Der Vergleich mit der
  Datenbank bestätigte beide Anzahlen und den gespeicherten Filter.
  Die [Zeitmessung](lastpruefung.md) lief getrennt davon.

**Früherer Paketstand 0.1.2**

Für [0.1.2](#012-als-entwurf) bestanden am 27.12.2026 alle zehn Prüfaufträge
für Windows und Linux sowie die gesonderte Prüfung für macOS. Aus den
entpackten Archiven wurden Fenster und die lokale Suche gestartet.
Die [Windows-Prüfung](screenreaderpruefung.md#windows-ui-automation-am-27122026)
und die [Übernahme älterer Arbeitsbereiche](#versionswechsel-unter-linux)
wurden mit den Paketen des Entwurfs wiederholt.

**Sichtprüfung am Linux-Paket 0.1.2** auf Ubuntu 26.04.1 unter X11 ohne
Netzwerkzugriff. Alle Daten waren erfunden. Die Fensterbilder stammen aus
getrennten Durchläufen außerhalb der Zeitmessung.

- **A-06.2 bis A-06.4** Im eigenen Lebenslauf und im Anschreiben stand
  „Ich arbeite mit Rust und SQL.“ Für die Passung zum Profil war allein
  Rust ausgewählt. Die App zeigte den Satz als wörtlichen Beleg. Die
  allgemeine Freigabe war direkt wählbar. Bei der Ergänzung „Ich habe
  5 Jahre Erfahrung und einen Master.“ verlangte das Fenster erst
  Einzelbestätigungen. Die Anzeige mit diesen Anforderungen war in beiden
  Durchläufen gleich.
- **N-6 und gespeicherter Filter** Die App zeigte alle 5.000 Teststellen
  auf 250 Seiten. Nach Eingabe von „Entwicklungsteam Koeln“ blieben
  250 Treffer auf 13 Seiten. Nach Beenden und erneutem Öffnen waren
  Eingabe, Anzahl und erste Treffer gleich. Die Datenbank enthielt
  weiterhin alle 5.000 Einträge und bestand die Integritätsprüfung.

Im [Plattformlauf zu `12ad15e`](https://github.com/justStellaxo/Job-FAInder/actions/runs/52059626229)
bestanden alle zehn Prüfaufträge auf Windows und Linux. Das [Linux-Programm](https://github.com/justStellaxo/Job-FAInder/actions/runs/52059626229/job/160969476629)
öffnete ein Fenster unter X11 und unter Wayland ohne X11. Das [entpackte Linux-Archiv](https://github.com/justStellaxo/Job-FAInder/actions/runs/52059626229/job/160970068569)
bestand Profilanlage und Neustart. Das [entpackte Windows-ZIP](screenreaderpruefung.md#windows-ui-automation-am-27122026)
bestand die geplante Suche im minimierten Fenster und die Prüfung von Namen, Rollen und Auswahlzuständen.
Die lokalen Suchdienste beider Pakete wurden mit einer Testseite geprüft.

Zum früheren Befund U-30 wurden die im [alten Bericht](audit-ui.md#niedrig)
genannten Dateien und Namen im aktiven Programm und in den Paketdateien gesucht.
Die Python-Entwurfsgalerie, `ApiClient`, `desktop_mode` und die ungenutzten
Wunschlisten sind entfernt. Der frühere [Plan](archiv/use-case-execution-plan.md)
liegt im Archiv. Die neuen Firmeneinträge und eigenen Kenntnisse haben eine
geprüfte Wirkung auf Suche und Bewertung. Im Rust-Quelltext fand sich keine
Ausnahme für unbenutzten Code. Clippy mit `--all-targets -- -D warnings`
bestand unter [Linux](https://github.com/justStellaxo/Job-FAInder/actions/runs/52059626229/job/160969476841)
und [Windows](https://github.com/justStellaxo/Job-FAInder/actions/runs/52059626229/job/160969476962).

### Frühere Prüfungen

**Linux, 27.12.2026, Version 0.1.1**. Unter Ubuntu 26.04 bestanden die
248 regulären Tests im Debug- und Release-Build, die Formatprüfung und Clippy.
Die zusätzlichen Prüfungen decken die
[originalen Jobalarme](jobalarmpruefung.md), [Karriere.NRW](feeds.md), die
[Bewerbungsformulare](formularpruefung.md) und die Bedienung mit
[Orca](screenreaderpruefung.md) ab. Die Live- und Lasttests laufen gezielt
getrennt von den regulären Tests.

Im [Plattformlauf zu `4dafe85`](https://github.com/justStellaxo/Job-FAInder/actions/runs/52042807614)
bestanden unter Ubuntu 24.04 alle 248 regulären Tests und unter Windows
alle 247. Der zusätzliche Unix-Test hält einen Dateideskriptor beim
Schließen des Arbeitsbereichs offen. Pro System liefen drei weitere
Chrome-Tests und zehn Pakettests. Die Prüfsummen beider Archive stimmten
auch nach dem Download überein. Das entpackte Windows-ZIP zeigte nach einer
geplanten Suche bei minimiertem Fenster die drei Demo-Treffer. Unter Ubuntu
26.04 wurden das entpackte Linux-Archiv, SearXNG, die Profilanlage, die
geplante Suche mit Neustart, drei Fensterbreiten unter X11, der native
Wayland-Start und die Ausgabe über Orca geprüft.

Unter X11 wurde die Anzeigeskalierung der App über
`WINIT_X11_SCALE_FACTOR` auf 150 und 200 Prozent gesetzt. Statt 1.180 × 800
Pixeln hatte das Startfenster 1.770 × 1.200 und 2.360 × 1.600 Pixel.
Bei beiden Skalierungen konnte der Test mit Maus und Tastatur ein Profil
anlegen. Nach der geplanten Offline-Demo waren beim Neustart alle drei
Treffer und genau ein Lauf vorhanden. Das Datenverzeichnis enthielt
Leerzeichen und Umlaute.

Im X11-Fenster übernahm eine geplante Suche alle zehn Einträge der
zwischengespeicherten öffentlichen Antwort von Karriere.NRW. Sie blieben nach
dem Neustart erhalten. Der Suchverlauf zeigte die Kürzung auf zehn von 1.368
Stellen und die Abrufzeit. Bei einer Dortmunder Ausbildungsstelle waren die
Frist, die Quellenangabe, der Hinweis auf den fehlenden Volltext und die
regionale Gehaltsorientierung mit dem Hinweis auf den Ausschluss von
Auszubildenden sichtbar. Auch der native Wayland-Start ohne X11 gelang.

### Abbruch und Wiederholung einer Suche

Das entpackte Linux-Paket aus `4dafe85` lief unter X11 ohne Internetzugang.
Die geplante Suche im Testprofil durchlief zuerst die Offline-Demo. Ein
lokaler Testserver hielt danach die Antwort für SearXNG zurück. Zu diesem
Zeitpunkt enthielt die Datenbank bereits drei Stellen und noch keinen
abgeschlossenen Suchlauf. Ein zweiter Start mit demselben Datenordner
scheiterte wie vorgesehen mit „Arbeitsbereich bereits geöffnet“.

- Beim ersten Schließversuch lief die Suche nach „Geöffnet lassen“ weiter.
  Beim zweiten beendete „Beenden und schließen“ die App. Nach dem Neustart
  standen die drei Stellen und genau ein abgebrochener Lauf im Profil.
  Der Verlauf führte die Demo als erfolgreich und SearXNG als offen.
- „Fehlende Quellen mit aktuellem Profil wiederholen“ fragte nur SearXNG
  ab. Der Testserver lieferte einen fiktiven Suchhinweis und eine leere
  Folgeseite. Nach einem weiteren Neustart waren vier Einträge und zwei
  Läufe vorhanden.
- In einem separaten Profil beendete der Test den Prozess während der
  ausstehenden Antwort mit `SIGTERM`. Die drei bereits gespeicherten
  Stellen blieben erhalten. Der unterbrochene Lauf hatte in diesem Fall
  keinen Verlaufseintrag.

In beiden Fällen gab es beim Neustart keine erneute automatische Abfrage.
Die SQLite-Integritätsprüfung ergab jeweils `ok`.

### Dateidialoge unter Linux

Unter Ubuntu 26.04 liefen das XDG-Desktop-Portal 1.21.1 und das GTK-Backend
1.15.3 in einer eigenen Sitzung ohne Netzwerk. Zunächst meldete GTK beim
Speichern und Öffnen eine fehlende Zuordnung zum Programmfenster. Seit der
Korrektur stimmte unter X11 die von GTK gesetzte Fensterkennung
`WM_TRANSIENT_FOR` beim Sichern, beim CSV-Export und beim Öffnen jeweils
mit der Kennung des JobFINDER-Fensters überein.

Der Test legte ein Profil mit drei Demo-Stellen an, prüfte die exportierte
SQLite-Datei und verglich die drei Titel in der CSV-Datei. Danach änderte
er den Suchbegriff von „Rust“ auf „python“. Die Vorschau der Sicherung
zeigte ein Profil, drei Stellen und einen Suchlauf. Nach Bestätigung der
Wiederherstellung und einem Neustart stand im Profil wieder „Rust“. Die
automatisch angelegte Rücksicherung enthielt die neuere Angabe „python“.

Mit dem entpackten Linux-Paket gelang auch unter **Wayland** das Anlegen
eines Profils, das Speichern über den GTK-Dialog und das erneute Öffnen
in der Sicherungsvorschau. Die Integritätsprüfung von SQLite lieferte für
Arbeitsbereich und Sicherung jeweils `ok`. Beide enthielten genau das
angelegte Testprofil. Die App und der GTK-Dialog liefen ohne X11.

- Sway stellte auf einem virtuellen Bildschirm `zxdg_exporter_v2` bereit.
  GTK meldete bei beiden Dialogen keine fehlende Fensterzuordnung.
- Beim getesteten Weston fehlte der Export der Fensterkennung über
  `xdg-foreign`. GTK meldete eine fehlende Zuordnung zum Hauptfenster.
  Speichern, Öffnen und Vorschau funktionierten auch dort.

### Versionswechsel unter Linux

Der [Upgrade-Test](../packaging/linux/upgrade.py) erstellt in einem temporären
Arbeitsbereich mit dem entpackten Programm 0.1.0 ein Profil und startet die
geplante Offline-Demo. Bei geschlossener App ergänzt das Skript Testdaten,
darunter eine fiktive Dateianlage. Es öffnet die Bewerbungen mit der alten,
dann zweimal mit der neuen Version. Bei beiden Starts von 0.1.1 muss die App
die Bewertung neu berechnen und speichern. Die Prüfung vergleicht alle übrigen
Profildaten, die drei Stellen mit Status, Notizen und Entwürfen, die bei der
Bewerbung gespeicherte Anzeige, die Anlage einschließlich Inhalt, die
Versandsperre und den einmaligen Suchlauf. Zusätzlich prüft sie die Integrität
der SQLite-Datenbank. Unter Ubuntu 26.04 bestanden drei aufeinanderfolgende
Durchläufe mit jeweils frischem Testprofil. Der Test bestand anschließend
auch mit dem auf Ubuntu 24.04 gebauten [Linux-Archiv aus GitHub Actions](https://github.com/justStellaxo/Job-FAInder/actions/runs/52042807614).

Am 27.12.2026 bestand derselbe Test mit dem entpackten Programm
[0.1.2 für Linux](#012-als-entwurf) unter Ubuntu 26.04.1. Ein frischer
Arbeitsbereich kam aus 0.1.0, ein zweiter aus 0.1.1. Bei beiden Wechseln
bestanden der Vergleich nach dem ersten Start und der Vergleich nach dem
Neustart. Die Versandsperre blieb wirksam. Die Testumgebung hatte keinen
Netzwerkzugriff.

Der aktuelle Test für 0.2.0 prüft zusätzlich die vorherige Sicherung und
den Schutz vor einem erneuten Schreiben durch die ältere Version. Der
Linux-Entwicklungsstand und anschließend das [entpackte Linux-Paket aus `2beacd9`](https://github.com/justStellaxo/Job-FAInder/actions/runs/52110326737/job/161132550470)
bestanden am 27.12.2026 alle drei Wechsel von 0.1.0, 0.1.1 und 0.1.2. Zum Wiederholen mit Xvfb und `python3-xlib` je einen alten
und den neuen Programmordner angeben. Die Pakete vorher in die genannten
Ordner entpacken und danach wieder löschen. Die Testdaten liegen getrennt vom
eigenen Profil.

```sh
xvfb-run -a /usr/bin/python3 packaging/linux/upgrade.py \
  dist/JobFINDER/jobfinder dist/v0.2.0/JobFINDER/jobfinder
xvfb-run -a /usr/bin/python3 packaging/linux/upgrade.py \
  dist/v0.1.1/JobFINDER/jobfinder dist/v0.2.0/JobFINDER/jobfinder
xvfb-run -a /usr/bin/python3 packaging/linux/upgrade.py \
  dist/v0.1.2/JobFINDER/jobfinder dist/v0.2.0/JobFINDER/jobfinder
```

Am 28.12.2026 bestand der Test mit einem lokal gebauten Paket 0.4.0 für
den Wechsel von 0.1.2, 0.2.0 und vom Entwurf 0.3.0. 0.2.0 verwendet den
Datenbankstand 3, dafür `--previous-schema 3` ergänzen. Der Entwurf 0.3.0
hat bereits denselben Stand 4 wie 0.4.0. Mit `--previous-schema 4` prüft
der Test, dass die Daten erhalten bleiben und keine Sicherung entsteht.

### Weitere Prüfungen

Die Datei mit der Arbeitsbereichssperre wird nach dem Schließen der
Datenbank explizit entsperrt. Die Gegenprobe mit einem parallel gehaltenen
Dateideskriptor meldete vorher beim erneuten Öffnen einen belegten
Arbeitsbereich. Nach der Korrektur gelang die Wiedereröffnung, während
der Zugriff einer zweiten Instanz auf die laufende App gesperrt blieb.

**Linux, 26.12.2026, Version 0.1.0**. Unter Ubuntu 26.04 bestanden
226 reguläre Rust-Tests auf `e430454`, Formatierung und Clippy. Die zwölf optionalen
Tests laufen einzeln, unter anderem für Chrome, Quellen, Dokumente und Last.

- Offline-Ablauf im nativen Debug-Fenster mit Xvfb und xdotool, ohne Netzwerk und mit eigener
  Testdatenbank. Profil angelegt, „Rust“ und „Berlin“ eingegeben, Offline-Demo mit drei Treffern
  gestartet. „Rust Developer“ mit Notiz gemerkt und nach Neustart unter „Bewerbungen“ mit
  unveränderter Notiz wiedergefunden. „Frontend Engineer“ mit Alt+I ignoriert, mit Strg+Z
  zurückgenommen und den Suchverlauf mit Strg+6 geöffnet. Pfeile und Einzahl nach Korrektur geprüft.
- Anschreiben und Lebenslauf mit fiktiven Daten, Umlauten, Fettdruck und Liste als PDF ausgegeben.
  Beide Seiten mit Poppler bei 83 dpi angesehen. Die einzeln gerenderten Seiten waren pixelgleich
  mit den jeweiligen Seiten der Mappe.
- Vierseitige Mappe einschließlich externer Anlage und Entwurf mit Thunderbird unter Linux
  [geprüft](dokumentenpruefung.md). Öffentliche [Board- und Feedabrufe](quellenpruefung.md)
  mit neutralen Daten, keine Bewerbung. Die lokale Websuche und der GitHub-Versionsvergleich
  lieferten echte Antworten.
- Der [Linux-Pakettest](../packaging/linux/smoke.py) entpackt das Archiv in einen frischen Ordner,
  prüft SearXNG aus einem anderen Arbeitsverzeichnis und erstellt im X11-Fenster ein Profil per
  Maus und Tastatur. Er hinterlegt einen Demo-Zeitplan in der Testdatenbank und prüft nach zwei
  Neustarts genau einen Lauf mit drei gespeicherten Treffern. Der ältere Stand mit minütlicher
  Prüfung verpasste das kurze Testfenster. `e430454` bestand unter Ubuntu 24.04 und 26.04
  mit Xvfb und Softwaregrafik. Ein separater Fenstertest bestand unter nativem
  Wayland mit Weston ohne X11 auf Ubuntu 26.04 sowie im
  [Ubuntu-24.04-Lauf](https://github.com/justStellaxo/Job-FAInder/actions/runs/52031909422) für 0.1.1.
- Im entpackten Linux-Paket zu `e430454` wurden zusätzlich „rust“ und „berlin“ eingegeben,
  die Offline-Demo gestartet und anschließend die Startquellen aktiviert. Nach dem Neustart
  blieben die drei Demo-Treffer, beide Eingaben, SearXNG und alle neun Feeds gespeichert.
  Beim Aktivieren der Startquellen wurde keine Suche ausgelöst.
- Unter Windows öffnet der [Pakettest](../packaging/windows/smoke.py) die entpackte EXE
  mit einer für den Test bereitgestellten Mesa-Laufzeit. Der
  [Lauf zu 7ce5d5c](https://github.com/justStellaxo/Job-FAInder/actions/runs/52019760242)
  prüfte das minimierte Fenster und die gespeicherten Demo-Treffer. Die Grafikbibliotheken
  des Testrechners sind kein Bestandteil des ZIP. Die Bilder aus dem
  [Test des veröffentlichten ZIP](https://github.com/justStellaxo/Job-FAInder/actions/runs/52031909346)
  zeigten vor und nach dem Wechsel per UI Automation die Suche bzw. die drei
  Treffer. Die Paketprüfung für 0.1.1 verwendet denselben Wechsel.
- Im [Plattformlauf zu e430454](https://github.com/justStellaxo/Job-FAInder/actions/runs/52020820462)
  bestanden unter Windows und Ubuntu jeweils 226 reguläre Tests und zwei zusätzliche
  Chrome-Tests. Der Oberflächentest `click_through_offline_workflow` klickt in egui durch
  die Profilanlage, die Demo, Merken, Ignorieren und Bewerbungen. Er prüft die Merkliste
  nach dem Neustart und öffnet jede Hauptansicht.
- Die Chrome-Tests prüfen ausschließlich lokale Formulare. Ein separater Test in einer
  Linux-VM ohne Netzwerkkarte nutzte den Formularteil einer gespeicherten
  [Lever-Seite](formularpruefung.md). Der zweite Upload im synthetischen Test und
  die Sicherheitsabfrage blieben unangetastet. Externe Formulare erhielten keine Daten.

```sh
cargo fmt --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked
cargo test --locked browser:: -- --ignored --skip local_lever_form
# Mindestabstände vor Wiederholung beachten, insbesondere Remotive (6 Stunden).
cargo test --locked live_sources -- --ignored --nocapture
cargo test --locked live_employer_choices -- --ignored --nocapture
cargo test --locked live_pinpoint_board -- --ignored --nocapture
cargo test --locked live_version_check -- --ignored --nocapture
cargo test --locked live_searxng_pages -- --ignored --nocapture
cargo test --release --locked ui::load -- --ignored --nocapture --test-threads=1
cargo run --locked -- --smoke-test
# Ubuntu 24.04 oder neuer mit Xvfb, xauth, python3-xlib und genau einem Linux-Archiv in dist/
xvfb-run -a /usr/bin/python3 packaging/linux/smoke.py
```

`browser::` braucht Chrome oder Chromium und nutzt im Standardlauf mit
`--skip local_lever_form` nur lokale, künstliche Formulare. Der
[Test mit einer leeren HTML-Kopie](formularpruefung.md) läuft getrennt.
Die Tests mit `live` rufen öffentliche Schnittstellen ohne
Bewerberdaten ab. `--smoke-test` arbeitet mit einer temporären Datenbank und
beendet sich nach drei Bildern.

## Paketprüfung und Freigabe

### 0.5.0 als öffentliche Vorabversion

Nach Freigabe durch den Nutzer ist [v0.5.0](https://github.com/justStellaxo/Job-FAInder/releases/tag/v0.5.0)
seit dem 31.12.2026 um 06:51 UTC öffentlich. Alle drei Pakete stammen vom
[Quellstand `8a909d7`](https://github.com/justStellaxo/Job-FAInder/tree/8a909d776d20dfd9e2cd818ddcf4dbd8568a4840).
Der [Lauf für Windows und Linux](https://github.com/justStellaxo/Job-FAInder/actions/runs/52900844829),
der [Lauf für macOS](https://github.com/justStellaxo/Job-FAInder/actions/runs/52900849030)
und die [Prüfung der Abhängigkeiten](https://github.com/justStellaxo/Job-FAInder/actions/runs/52900845042)
sind bestanden, einschließlich des Starts der entpackten Pakete.

| Archiv | Größe in Byte | SHA-256 |
| --- | ---: | --- |
| `JobFINDER-0.5.0-Windows-AMD64.zip` | 64.332.074 | `3b7da74fdbca829e7bb23b3997d201fb118b176f84f21d2677fa3cee8ec466ac` |
| `JobFINDER-0.5.0-Linux-x86_64.tar.gz` | 91.807.837 | `ed49a264913d11494f1942e0f9d6819710e4f524d9e2983b43ad1f6dafbe2dc9` |
| `JobFINDER-0.5.0-Darwin-arm64.tar.gz` | 62.280.112 | `80c4cbce1b66921b7b4ff16ebecc83aa126240cd39152a7a0a94fdde2186a722` |

Vor der Freigabe und danach beim Abruf ohne Anmeldung stimmten alle drei
Archive, Größen und Prüfsummen. Programmversionen (`0.5.0`) und
Prozessorarchitekturen passen, alle fünf Python-Dateien des Glimmer-Dienstes im
Linux-Paket sind mit dem Quellstand identisch und die Herkunftshinweise der
vier angepassten Bibliotheken (`zbus`, `zvariant`, `zvariant_derive`,
`accesskit_atspi_common`) sind enthalten. Die Pakete haben keine
Herausgebersignatur.

Der [Wechsel](#versionswechsel-unter-linux) von 0.1.2, 0.2.0 und 0.4.1 auf das
Linux-Paket 0.5.0 erhielt alle Testdaten (mit Sicherung und Sperre gegenüber
0.1.2 und 0.2.0 sowie ohne Formatänderung ab 0.4.1), ebenso der Rückweg von
0.5.0 zu 0.4.1. Der [Test mit Orca](screenreaderpruefung.md#paketprüfung-050-am-31122026)
und die Prüfung gesperrter Schaltflächen bestanden.

### 0.4.1 als öffentliche Vorabversion

Nach Freigabe durch den Nutzer ist [v0.4.1](https://github.com/justStellaxo/Job-FAInder/releases/tag/v0.4.1)
seit dem 31.12.2026 um 00:36 UTC öffentlich. Alle drei
Pakete stammen vom [Quellstand `6eaf65e`](https://github.com/justStellaxo/Job-FAInder/tree/6eaf65e9237d3113cb2b5f34bf73a258963cc6d7).
Der [Lauf für Windows und Linux](https://github.com/justStellaxo/Job-FAInder/actions/runs/52844290456)
und der [Lauf für macOS](https://github.com/justStellaxo/Job-FAInder/actions/runs/52844302372)
sind bestanden, einschließlich des Starts der entpackten Pakete.

| Archiv | Größe in Byte | SHA-256 |
| --- | ---: | --- |
| `JobFINDER-0.4.1-Windows-AMD64.zip` | 64.292.990 | `6f81663f1edca12623c61d41f4a3beaf62b297cc9ffa7cebeb3c76d8a0f1f526` |
| `JobFINDER-0.4.1-Linux-x86_64.tar.gz` | 91.768.330 | `f9266b7e23d0483db2ca76d66abe7101650bfceaabaed3261713e76bb01deaa9` |
| `JobFINDER-0.4.1-Darwin-arm64.tar.gz` | 62.236.893 | `aff7366318a998edc6d102a6dd1ec3a0c1d4fb48353b245cacf04265192e1e36` |

Vor der Freigabe und danach beim Abruf ohne Anmeldung stimmten alle drei
Archive, Größen und Prüfsummen. Programmversionen und Prozessorarchitekturen
passen, die vier Python-Dateien des Glimmer-Dienstes im Linux-Paket sind mit
dem Quellstand identisch und die Herkunftshinweise der angepassten Bibliotheken
sind enthalten. Die Pakete haben keine Herausgebersignatur.

Der [Wechsel](#versionswechsel-unter-linux) von 0.1.2, 0.2.0, 0.3.0 und 0.4.0
auf das Linux-Paket 0.4.1 erhielt alle Testdaten, ebenso der Rückweg
von 0.4.1 zu 0.4.0. Der [Test mit Orca](screenreaderpruefung.md#paketprüfung-041-am-30122026)
bestand.

**Hintergrundprobe zum Speichern beim Tippen unter Windows 11 am 30.12.2026:**
Mit einem eigenen Release-Bau von `6eaf65e` auf einem getrennten, unsichtbaren
Windows-Desktop (Windows 11 Home 10.0.26300, getrennte Daten- und Temp-Ordner)
ging in keinem gewerteten Durchgang mehr Text verloren als vorgesehen:
Minimieren nach 22 bis 385 ms und Beenden nach 1 s (11/11 vollständig),
Fensterwechsel und Beenden nach 1 s (5/5), Beenden schon 150 ms nach dem
Verlassen (6/6), 1,5 s Tipppause (5/5), Schließen über das Fenstersymbol (3/3),
Minimieren mit anschließendem Weitertippen (1/1) sowie ein Datenpfad mit
Leerzeichen, Umlauten und `&` (1/1). Die Datenbank schrieb jeweils 4 bis 25 ms
nach dem Verlassen. Beim harten Beenden mitten im ununterbrochenen Tippen (6/6)
fehlten höchstens 1,6 s (Sicherung etwa alle 2 s). Grenzen: keine echten
Tastendrücke und kein echtes Alt+Tab auf dem unsichtbaren Desktop; das fertige
ZIP-Paket, die Windows-Warnung beim ersten Start und die Darstellung bei 250 %
Skalierung wurden dabei nicht geprüft.

### 0.4.0 als öffentliche Vorabversion

Nach Freigabe durch den Nutzer ist [v0.4.0](https://github.com/justStellaxo/Job-FAInder/releases/tag/v0.4.0)
seit dem 28.12.2026 um 22:32 UTC öffentlich. Die [Pakete für Linux und Windows](https://github.com/justStellaxo/Job-FAInder/actions/runs/52396507546)
stammen beide vom [Quellstand `23dbc28`](https://github.com/justStellaxo/Job-FAInder/tree/23dbc283071e66ad38a6be80ac328ea65cf8f0d3).
Beide Plattformprüfungen dieses Laufs sind bestanden, auch der Start der
entpackten Pakete. Die Versionsmarke verweist auf denselben Stand. Der
[Abgleich bei der Freigabe](https://github.com/justStellaxo/Job-FAInder/actions/runs/52399883702)
erkannte die vorhandene Version und baute nichts neu. Der Entwurf 0.3.0
blieb zunächst liegen und wurde am 30.12.2026 gelöscht.

| Archiv | Größe in Byte | SHA-256 |
| --- | ---: | --- |
| `JobFINDER-0.4.0-Linux-x86_64.tar.gz` | 91.695.679 | `dc8cf6657de9043fa7eb0674cf23522bdc7e10401d1d110871fa08a84fe59cbf` |
| `JobFINDER-0.4.0-Windows-AMD64.zip` | 64.255.237 | `8654676cc43bbebe4868b546175d795d05db4992d172d99799632e7e61c1c7dc` |

Vor der Freigabe und danach beim Abruf ohne Anmeldung stimmten beide
Prüfsummen. Programmversion und Prozessorarchitektur passen, die vier
Python-Dateien des Glimmer-Dienstes sind mit dem Quellstand identisch.
Die Pakete haben keine Herausgebersignatur, ein Mac-Paket ist nicht enthalten.

Der [parallele Lauf desselben Stands](https://github.com/justStellaxo/Job-FAInder/actions/runs/52396499107)
scheiterte unter Linux zunächst an der Grenze von 100 ms bei 5.000 Stellen.
Zwei von 54 Messungen lagen mit 131 und 422 ms darüber, alle Trefferlisten
waren richtig. Im Entwurfslauf dauerte dieselbe Messung höchstens 17 ms,
lokal höchstens 30 ms. Das spricht für einen kurzzeitig ausgelasteten
Rechner bei GitHub. Test und Grenze blieben unverändert. Die
Wiederholung bestand mit höchstens 26 ms.

Vor dem Bau auf GitHub wurde ein Linux-Paket lokal unter Ubuntu 26.04
gebaut und entpackt geprüft. Es dient nur dem Test.

| Lokale Prüfung | Ergebnis |
| --- | --- |
| Formatprüfung, Clippy und reguläre Tests | Bestanden, 1.204 Tests unter Linux |
| Paketprüfungen | 17 bestanden |
| Entpacktes Linux-Paket | Profil, geplante Suche, Neustart und Einfügen aus der Zwischenablage |
| [Wechsel von 0.1.2 und 0.2.0](#versionswechsel-unter-linux) | Testdaten erhalten, Sicherung mit altem Stand angelegt, alte App abgewiesen |
| Wechsel vom Entwurf 0.3.0 | Testdaten erhalten, Datenformat unverändert, keine automatische Sicherung |

Neu im Linux-Paket sind vier lesbare Python-Dateien des optionalen
[Glimmer-Dienstes](../tools/glimmer/README.md) samt Einrichtung, zusammen
rund 65 KB. Damit passen App und Dienst auch dann zusammen, wenn es zur
Version noch keine Marke auf GitHub gibt. Die [Paketprüfung](../packaging/test_signing.py)
vergleicht die Dateien mit dem Quelltext und stellt sicher, dass kein
benötigter Teil fehlt. Beim Entpacken und beim Start der App läuft
davon nichts. Modell und Laufzeit sind nicht enthalten. Die Pakete für
Windows und macOS enthalten den Dienst nicht, weil er dort nicht läuft.

### 0.3.0 als Entwurf

Vom 27.12.2026 bis zum 30.12.2026 lag `v0.3.0` als unveröffentlichter Entwurf
auf GitHub. Durch 0.4.0 war er überholt, der Nutzer ließ ihn löschen. Die [Pakete für Linux und Windows](https://github.com/justStellaxo/Job-FAInder/actions/runs/52174632261)
stammen beide vom [Quellstand `1f89100`](https://github.com/justStellaxo/Job-FAInder/tree/1f891004a1d99ec426fa881226c708b06b8b6606).
Die [Plattformtests und Bedienversuche](#bedienung-und-pakete-von-030-am-27122026)
und die [Messungen mit 5.000 Stellen](lastpruefung.md) beziehen sich auf
diesen Stand.

**Vor dem Umstieg** die App schließen und den
[gesamten Datenordner sichern](rust-desktop.md#daten-und-wechsel).
0.3.0 aktualisiert die Datenbank beim ersten Start. Wer zu 0.2.0
zurückkehrt, benötigt eine eigene Kopie des bisherigen Datenordners.

| Archiv im Entwurf | Größe in Byte | SHA-256 |
| --- | ---: | --- |
| `JobFINDER-0.3.0-Linux-x86_64.tar.gz` | 91.449.025 | `470dab2af35dc02056663c9adb0ca7e4b791172b1c839ce611f102ba6bf38b3a` |
| `JobFINDER-0.3.0-Windows-AMD64.zip` | 64.020.922 | `5dad505226d521db69ad092d05dd6ea3888b712dfba686c156e5cfb90b12d7a8` |

Kontrolliert wurden die enthaltene Programmversion, die Prozessorarchitektur,
der lokale Suchdienst, sechs Anleitungen samt internen Verweisen sowie die
Lizenzen einschließlich der vier Schriften. Das Linux-Paket enthält auch die
Lizenzen und Herkunftsnachweise der beiden angepassten Bibliotheken.
Die Pakete haben keine Herausgebersignatur.

Nach dem Hochladen stimmten Dateinamen, Größen und SHA-256-Werte auf
GitHub für beide Archive und die beiden Prüfsummendateien mit den lokalen
Dateien überein. Der Entwurf verwies auf den geprüften Quellstand.
Es war keine Versionsmarke gesetzt. Der Abruf ohne Anmeldung zeigte
weiterhin nur `v0.2.0`, `v0.1.2` und `v0.1.0`.

Für macOS stellte GitHub bei [beiden Versuchen](https://github.com/justStellaxo/Job-FAInder/actions/runs/52174644302)
keinen freien Rechner für Apple Silicon bereit. Die Tests konnten dort
nicht starten. Der Entwurf enthält daher kein Mac-Paket.

### 0.2.0 als öffentliche Vorabversion

Nach Freigabe durch den Nutzer ist [v0.2.0](https://github.com/justStellaxo/Job-FAInder/releases/tag/v0.2.0)
seit dem 27.12.2026 um 18:51 UTC öffentlich. Die Versionsmarke verweist
auf [den geprüften Stand `2beacd9`](https://github.com/justStellaxo/Job-FAInder/tree/2beacd99b7fdd2f141c6ae82dee47d4a149c0e2f).
Der [Abgleich bei der Freigabe](https://github.com/justStellaxo/Job-FAInder/actions/runs/52155285944)
erkannte die vorhandene Version und erstellte keinen zweiten Entwurf.

Der Download ohne Anmeldung bestätigte alle sechs Dateien. Die drei
Archive und ihre Prüfsummendateien waren bytegenau mit dem geprüften
Entwurf identisch. Alle Archive bestanden auch die Prüfung mit der
jeweils heruntergeladenen SHA-256-Datei. Der Versionsvergleich
`live_version_check` meldete „Version 0.2.0 ist aktuell.“

#### 0.2.0 als Entwurf

Am 27.12.2026 wurde `v0.2.0` zunächst als Entwurf auf GitHub gespeichert.
Alle Pakete stammen aus [dem geprüften Quellstand `2beacd9`](https://github.com/justStellaxo/Job-FAInder/tree/2beacd99b7fdd2f141c6ae82dee47d4a149c0e2f).
Die [Plattformtests und Bedienversuche](#paket-und-verwendete-funktionen-am-27122026)
und der [Wechsel von 0.1.x](#versionswechsel-unter-linux) beziehen sich auf
diesen Stand. Vor dem Wechsel die bisherige App schließen und den ganzen
Datenordner mit den Sicherungen aufbewahren. Ältere Fassungen können die
aktualisierte Datenbank nicht öffnen.

Für jedes Archiv wurden das Programm, der mitgelieferte Suchdienst, sechs
Anleitungen und die Lizenzdateien kontrolliert. Die Lizenztexte für die
vier Schriften der Bedienoberfläche waren in allen drei Archiven vorhanden.
Die Pakete haben keine Herausgebersignatur. macOS kann den Start wegen
fehlender Notarisierung blockieren.

| Archiv im Entwurf | Größe in Byte | SHA-256 |
| --- | ---: | --- |
| `JobFINDER-0.2.0-Linux-x86_64.tar.gz` | 92.308.541 | `72fa1837815427f4d82dcfb4efd8365c488c7c22eeb9227e4a7c2dc9fec85c04` |
| `JobFINDER-0.2.0-Windows-AMD64.zip` | 63.884.314 | `1901dd8a2154d4c6607d3bd0864cb42b4e03d48fd9ff515389ffd3658fc3552f` |
| `JobFINDER-0.2.0-Darwin-arm64.tar.gz` | 61.844.570 | `727a4ec8867118655221c89ad279435b7a0911cecccd6adedfed3911668f8374` |

Nach dem Hochladen wurden die drei Archive und die jeweils zugehörige
Prüfsummendatei aus dem Entwurf erneut heruntergeladen. Alle sechs Dateien
stimmten bytegenau mit den geprüften Dateien überein. Das Prüfen der
Archive mit ihren Prüfsummendateien gelang ebenfalls. Der Abruf ohne
Anmeldung lieferte weiterhin nur `v0.1.2` und `v0.1.0`. Für `v0.2.0` war
keine Versionsmarke gesetzt.

### 0.1.2 als öffentliche Vorabversion

Nach Freigabe durch den Nutzer ist [v0.1.2](https://github.com/justStellaxo/Job-FAInder/releases/tag/v0.1.2)
seit 27.12.2026 um 05:53 UTC öffentlich. Die Versionsmarke verweist auf
[den geprüften Stand `4c24f74`](https://github.com/justStellaxo/Job-FAInder/tree/4c24f74d2f5dfc736c473a365d1189c46f05dd1a).
Der [Abgleich bei der Freigabe](https://github.com/justStellaxo/Job-FAInder/actions/runs/52065326574)
erkannte die vorhandenen Pakete. Es wurde kein zweiter Entwurf erzeugt.

Alle drei Archive und die drei Prüfsummendateien wurden ohne Anmeldung
über die öffentlichen Links heruntergeladen. Größen und SHA-256-Werte
stimmten mit dem geprüften Entwurf überein. Alle drei Archive bestanden
zusätzlich die Prüfung gegen die mitgelieferten Prüfsummen. Öffentlich
sichtbar waren v0.1.2 und v0.1.0. Der Test `live_version_check` meldete
„Version 0.1.2 ist aktuell.“

#### 0.1.2 als Entwurf

Am 27.12.2026 wurden alle drei Pakete und die zugehörigen Prüfsummendateien
als unveröffentlichter GitHub-Entwurf `v0.1.2` gespeichert. Sie stammen aus
demselben [Quellstand `4c24f74`](https://github.com/justStellaxo/Job-FAInder/tree/4c24f74d2f5dfc736c473a365d1189c46f05dd1a).
Die [Prüfung der Abhängigkeiten](https://github.com/justStellaxo/Job-FAInder/actions/runs/52062850493)
und alle zehn Aufträge für [Windows und Linux](https://github.com/justStellaxo/Job-FAInder/actions/runs/52062850511)
bestanden. Die Formularprüfungen liefen in Chrome mit lokalen Testseiten.

| System | Reguläre Tests | Formulartests | Pakettests | Weitere Prüfungen |
| --- | ---: | ---: | ---: | --- |
| [Linux x86_64](https://github.com/justStellaxo/Job-FAInder/actions/runs/52062850511/job/160979676594) | 448 | 3 | 11 | [X11, Wayland und 5.000 Stellen](https://github.com/justStellaxo/Job-FAInder/actions/runs/52062850511/job/160979676456), [Profil, geplante Suche und Neustart](https://github.com/justStellaxo/Job-FAInder/actions/runs/52062850511/job/160980365090) |
| [Windows x64](https://github.com/justStellaxo/Job-FAInder/actions/runs/52062850511/job/160979676250) | 447 | 3 | 11 | [Suche im minimierten Fenster, Wechsel zur Trefferliste und UI Automation](https://github.com/justStellaxo/Job-FAInder/actions/runs/52062850511/job/160981034100), [Thunderbird offline](dokumentenpruefung.md) |
| [macOS mit Apple Silicon](https://github.com/justStellaxo/Job-FAInder/actions/runs/52062877723/job/160979771390) | 448 | 3 | 11 | Ad-hoc-Signatur mit `codesign --verify --strict`, lokaler Suchdienst und natives Fenster aus dem Archiv |

Auch auf dem Referenzrechner unter Ubuntu 26.04.1 bestanden Formatprüfung,
Clippy, 448 reguläre Tests im Debug- und im optimierten Build, elf
Pakettests und der zusätzliche Dokumententest mit PyMuPDF.
Die [Kontrolle der 172 Kriterien](abnahme-kriterien.md) fand alle 314
darin genannten Testnamen. Die [Zeitmessung für 0.1.2](lastpruefung-0.1.2.md) gehört zu N-6.

| Archiv | SHA-256 |
| --- | --- |
| `JobFINDER-0.1.2-Linux-x86_64.tar.gz` | `51838644cf866f35ca1afd33f6fdba54c7b7900a692a769c366d5fcc2876b560` |
| `JobFINDER-0.1.2-Windows-AMD64.zip` | `fdc82c5e2341b74e8ed197d5fd7a570f7a6895bb6849c9041b4e5f06c5afdf24` |
| `JobFINDER-0.1.2-Darwin-arm64.tar.gz` | `b8ec4800cba6b5e37281b3455b2b22ffff7230e3acda146ba48b8770f5708e75` |

Nach dem Herunterladen wurden Prüfsummen, Zielsystem, Version, Suchdienst,
sechs Anleitungen mit ihren lokalen Verweisen und die Lizenzdateien
einschließlich der Carlito-Schrift kontrolliert. Das Linux-Paket lief
zusätzlich auf dem Referenzrechner ohne externen Netzwerkzugriff.
Die lokale Suche, das Anlegen eines Profils unter X11, die geplante
Offline-Suche mit drei gespeicherten Treffern, der Neustart und der
Fensterstart unter Wayland mit Weston 14.0.2 ohne X11 bestanden.
Die weiteren Tests betrafen [Orca](screenreaderpruefung.md) und den
[Versionswechsel](#versionswechsel-unter-linux).

Nach dem Hochladen stimmten Quellstand, Beschreibung, Größen und SHA-256-Werte
aller sechs Dateien mit den lokalen Daten überein. Vor der Freigabe war für `v0.1.2` kein
Git-Tag angelegt. Die öffentliche Abfrage ohne Anmeldung zeigte weiterhin nur
`v0.1.0`. Auch `v0.1.1` blieb ein Entwurf. Die Pakete haben keine
Herausgebersignatur. Die macOS-App ist nicht notarisiert.

### 0.1.1 als Entwurf

Am 27.12.2026 wurden die Archive von [Windows und Linux](https://github.com/justStellaxo/Job-FAInder/actions/runs/52042807614)
und [macOS mit Apple Silicon](https://github.com/justStellaxo/Job-FAInder/actions/runs/52042832604)
mit den drei Prüfsummendateien als unveröffentlichter GitHub-Entwurf
`v0.1.1` hinterlegt. Alle Pakete stammen aus
[`4dafe85`](https://github.com/justStellaxo/Job-FAInder/tree/4dafe8507018a5a555045d4a1e4ce8489cf202b9).
Auch die [Prüfung der Abhängigkeiten](https://github.com/justStellaxo/Job-FAInder/actions/runs/52042835213)
bestand für diesen Stand.

Dem ersten macOS-Lauf konnte GitHub innerhalb von 15 Minuten keinen
Rechner zuweisen. Beim zweiten Versuch bestanden auf macOS 26 für ARM64
248 reguläre Tests, drei Chrome-Tests und zehn Pakettests. Im entpackten
Archiv prüfte der Lauf die Ad-hoc-Signatur mit `codesign --verify --strict`,
die lokale Suche und den Start des nativen Fensters.

| Archiv | SHA-256 |
| --- | --- |
| `JobFINDER-0.1.1-Linux-x86_64.tar.gz` | `b6e8e623a118210bd80f33c860bb4925ebf4cb1f2aebe21d40ed5c741b26fbcd` |
| `JobFINDER-0.1.1-Windows-AMD64.zip` | `80e3b8c422b1c7d086b32524511d69f1dadd48bf2f416674df751dda34eaf295` |
| `JobFINDER-0.1.1-Darwin-arm64.tar.gz` | `cc566b792cc98cba87d3c1ffb3d557f32e46a0d0d1e2f87073010539509f6b92` |

Nach dem Herunterladen wurden Prüfsummen, Plattform, Programmversion,
Suchdienst, Anleitungen, lokale Verweise und Lizenzdateien kontrolliert.
Nach dem Hochladen stimmten Zielcommit, Größen und SHA-256-Werte aller
sechs Dateien mit den lokalen Daten überein. Die öffentliche GitHub-API
zeigte weiterhin nur `v0.1.0` mit sechs Dateien. Die App aus dem Entwurf
meldete „Version 0.1.1 ist aktuell.“ Die Pakete haben keine
Herausgebersignatur und die macOS-App ist nicht notarisiert.

### 0.1.0 als öffentliche Vorabversion

Der [Abhängigkeitscheck](https://github.com/justStellaxo/Job-FAInder/actions/runs/52018979864)
bestand mit den dokumentierten Ausnahmen für die Build-Abhängigkeit `quick-xml 0.30`.
Der [Entwurf zu e430454](https://github.com/justStellaxo/Job-FAInder/actions/runs/52020846747)
wurde als unveröffentlichte Vorabversion `v0.1.0` erstellt. Beide Archive ließen sich nach
dem Hochladen mit den beigefügten SHA-256-Dateien verifizieren. Der entpackte Linux-Inhalt
war bytegleich mit den Dateien aus dem separaten Plattformlauf. In der anonymen
Versionsabfrage blieb der Entwurf unsichtbar.

Am 26.12.2026 wurde [v0.1.0](https://github.com/justStellaxo/Job-FAInder/releases/tag/v0.1.0)
als öffentliche Vorabversion freigegeben. Die sechs Dateien und ihre SHA-256-Werte
wurden vor der Freigabe abgeglichen. Der Tag verweist auf `e430454` und liegt in der
Historie von `master`. Die anonyme API lieferte anschließend alle sechs Downloadlinks.
Die Versionsprüfung meldete „Version 0.1.0 ist aktuell.“

Unter macOS auf Apple Silicon bestand der [Paketbau zu f3b1d7e](https://github.com/justStellaxo/Job-FAInder/actions/runs/52018977052)
nach Wiederholung eines Jobs, dem GitHub zunächst keinen Runner zuordnen konnte.
Der [Lauf zu e430454](https://github.com/justStellaxo/Job-FAInder/actions/runs/52021234353)
bestand ebenfalls mit 226 regulären Tests, beiden Chrome-Tests, Clippy, dem Fensterstart,
SearXNG und dem Paketbau. Das Archiv für Apple Silicon wurde nach Prüfung der
SHA-256-Datei, der Versionsangabe und der ausführbaren Programme separat demselben
Entwurf hinzugefügt. Alle drei Pakete enthalten den gleichen Rust-Quellstand.

Die macOS-App nutzt eine Ad-hoc-Signatur. Die [Signierung mit Zertifikat](signierung.md)
wurde mit simulierten Werkzeugen geprüft.

## Lastmessungen

Für die Abnahme zählt die [Messung mit 5.000 gespeicherten Stellen](lastpruefung.md)
einschließlich aller Filteränderungen und ihrer Rücknahme.

**Stand 0.3.0 vom 27.12.2026** mit [Quellstand `1f89100`](https://github.com/justStellaxo/Job-FAInder/commit/1f89100)
auf dem [Referenzrechner](lastpruefung.md). Alle 162 Einzelwerte blieben
unter 100 ms. Der langsamste erste Listenaufbau lag bei 36,393 ms und die
langsamste Filteränderung bei 14,743 ms. Die beiden ergänzenden Prüfungen
liefen nacheinander mit niedriger Priorität und einem Testthread.

- `large_backup_roundtrip` erzeugte und speicherte 50.000 Teststellen
  in 53,54 s. Die Sicherung mit 292.892.672 Byte dauerte 1,10 s, die
  gesonderte Prüfung 955,97 ms, das Wiederherstellen mit Rücksicherung
  3,36 s und das erneute Öffnen 1,15 s. Der Vergleich der Daten und
  der nachträglich gesetzten Versandsperre bestand.
- `large_workspace` bestand mit 1.500 und 10.000 Stellen. Bei 10.000
  Stellen dauerten Aufnahme und Bewertung 10,231 s, der erneute Lauf
  2,476 s und die Neubewertung 807 ms. Die jeweils schnellsten von drei
  Messungen lagen bei 5,13 ms für die Liste und 7,95 ms für den
  Textfilter. Die Abnahme mit 5.000 Stellen wertet jeden Einzelwert.

**Entwicklungsstand 0.2.0 vom 27.12.2026** mit [Quellstand `2beacd9`](https://github.com/justStellaxo/Job-FAInder/commit/2beacd9)
unter Ubuntu 26.04.1 auf dem [Referenzrechner](lastpruefung.md). Beide
Lasttests liefen nacheinander in der optimierten Fassung mit jeweils einem
Testthread und niedriger Priorität.

- `large_backup_roundtrip` erzeugte und speicherte 50.000 erfundene Stellen
  in 49,40 s. Sichern einschließlich der Prüfung des Inhalts dauerte 1,08 s,
  die gesonderte Prüfung der Sicherung 906,28 ms, das Wiederherstellen mit
  Rücksicherung 3,05 s und das erneute Öffnen 1,09 s. Die Sicherung umfasste
  292.892.672 Byte. Alle Einträge und die später hinzugekommene
  Versandsperre blieben erhalten.
- `large_workspace` bestand mit 1.500 und 10.000 Stellen. Beim großen
  Bestand dauerten Aufnahme und Bewertung 10,764 s, der erneute Lauf 2,686 s
  und eine Neubewertung nach einer Änderung am Profil 1,081 s. Das erste
  Bild der Liste dauerte 5,75 ms, die Änderung des Textfilters 8,37 ms.
  Für die vereinbarte Grenze zählen die [162 Einzelmessungen mit 5.000 Stellen](lastpruefung.md).

**Zusätzliche Lasttests mit 0.1.2 am 27.12.2026** unter Ubuntu 26.04.1
mit sechs virtuellen Prozessoren, 24 GB RAM, im optimierten Build mit einem
Testthread und niedriger Priorität. Die folgenden Einzelwerte stammen aus
einem Lauf bei wechselnder Systemlast.

- `large_backup_roundtrip` erzeugte und speicherte 50.000 erfundene Stellen
  in 49,40 s. Sichern dauerte 633 ms, Prüfen 904 ms, Wiederherstellen mit
  Rücksicherung 3,19 s und das erneute Öffnen 1,13 s. Die Sicherung war
  292.884.480 Byte groß. Bei allen Stellen stimmten Kennung, Beschreibung,
  Notiz und Status. Die nach der Sicherung gesetzte Versandsperre blieb
  erhalten.
- `large_workspace` prüfte 1.500 und 10.000 Stellen. Im größeren Bestand
  blieben auch bei geänderten Adressen genau 10.000 Einträge erhalten.
  Für die Bedienung nimmt dieser ältere Test den kleinsten von drei
  Werten. Die [Abnahme mit 5.000 Stellen](lastpruefung.md) prüft dagegen
  die Grenze für jede einzelne Messung.

### Frühere Lastmessungen

**Last** (Windows, Release, Leerlauf-Priorität, Stand 26.12.2026, Beschreibungen mit durchschnittlich 4 KB):

| | 1.500 Stellen | 10.000 Stellen |
| --- | --- | --- |
| Alle Stellen aufnehmen und bewerten | 1,4 s | 4,1 s |
| Alle Stellen nach einer Profiländerung neu bewerten | 0,25 s | 1,6 s |
| Trefferliste, erstes Bild | 57 ms | 76 ms |
| Trefferliste, Folgebilder | 1,3 ms | 7 ms |
| Textfilter, erstes Bild | 6 ms | 42 ms |

**Last unter Ubuntu 26.04, Version 0.1.1, 27.12.2026**. Die optimierte
Testdatei lief mit einem Testthread auf einem System mit sechs logischen
CPUs und 24 GB RAM. Das Profil hatte fünf Kenntnisse und die Beschreibungen
waren durchschnittlich 4 KB groß. Die Messwerte stammen aus einem einzelnen
Lauf mit `4dafe85` bei niedriger Priorität und wechselnder Systemlast.

| Vorgang | 1.500 Stellen | 10.000 Stellen |
| --- | ---: | ---: |
| Aufnehmen und bewerten | 1,01 s | 2,71 s |
| Erneut abrufen, aus lokalen Testdaten | 715 ms | 3,81 s |
| Nach Profiländerung neu bewerten | 132 ms | 1,24 s |
| Trefferliste, erstes Bild | 36,57 ms | 50,32 ms |
| Trefferliste, Folgebild | 0,23 ms | 0,22 ms |
| Textfilter, erstes Bild | 2,59 ms | 18,87 ms |

Laden und Speichern der Datenbank sind darin nicht enthalten. In 0.1.1
konnten Neubewertung, Import und Wiederherstellung das Fenster vorübergehend
blockieren. Stand 0.1.2 laufen Import und Wiederherstellung im Hintergrund.
Die Neubewertung nach Änderungen des Suchprofils kann bei großen Beständen
weiterhin Zeit beanspruchen.

Der separate Test `large_backup_roundtrip` erzeugt 50.000 fiktive Stellen
in einer temporären SQLite-Datenbank. Er erstellt und prüft die Sicherung,
setzt danach eine Versandsperre, stellt den alten Stand wieder her und öffnet
die Datenbank erneut. Alle 50.000 Kennungen, Beschreibungen, Notizen und
Status stimmten. Die neuere Sperre blieb bei der richtigen Stelle wirksam.
Die Sicherung war 270.811.136 Byte groß. Für diesen Test rund 2 GB freien
Platz im temporären Verzeichnis einplanen.

Während der Erstellung und Prüfung der Sicherung sank der beobachtete
Spitzenwert des Prozessspeichers von 380 auf 28 MiB. Gemessen wurde unter
Linux mit Stichproben von `VmRSS` etwa alle 18 ms, vor und nach der Umstellung
auf zeilenweises Lesen. Beim erneuten Öffnen des gesamten Profils benötigt
die App weiterhin Speicher für alle Stellen. Der Testprozess erreichte in
dieser Phase rund 377 MiB. Auf `8fc91ae` bestätigte ein weiterer Lauf mit
50.000 Stellen 28 MiB beim Sichern und Prüfen sowie 378 MiB beim erneuten
Öffnen. Der gesamte Test dauerte 30,22 Sekunden. Auf `a3b6192` dauerte er
24,76 Sekunden und erreichte in den beiden Phasen 29 und 378 MiB.

Beim Entwurfsstand `4dafe85` dauerte der gesamte Test 32,27 Sekunden.
Davon entfielen 1,63 Sekunden auf die Sicherung, 0,96 auf die Prüfung,
8,09 auf die Wiederherstellung einschließlich automatischer Rücksicherung
und 1,39 auf das erneute Öffnen. Die beobachteten Spitzenwerte lagen bei
28 MiB beim Sichern und Prüfen sowie 378 MiB beim Wiederherstellen und Öffnen.

Mit einer Kopie dieser Sicherung lief **das entpackte Linux-Paket** zweimal
unter X11 mit Softwaregrafik und ohne Netzwerk. Die Trefferliste umfasste
50.000 Stellen auf 2.500 Seiten. Nach Eingabe von `49999` erschien bei beiden
Starts genau die Stelle „Data Analyst (m/w/d) 49999“. Die Fensterbilder der
gefilterten Liste waren bytegleich. Nach Wechsel zu den Bewerbungen und
regulärem Beenden ergab die SQLite-Prüfung jeweils `ok`, 50.000 Einträge und
keinen Suchlauf. Der größte bis dahin gemessene Prozessspeicher
(`VmHWM` vor dem Schließen des Fensters) war 525 bzw. 516 MiB.

Ein weiterer Durchlauf öffnete die Dateidialoge der entpackten App unter
X11 mit demselben Testprofil. Der CSV-Export war 12.834.516 Byte groß.
Alle 50.000 Zeilen hatten 23 Spalten. Jede Testnummer kam genau einmal vor.
Originallinks, Notizen mit Umlauten, Firmennamen, Quellen und Status stimmten
für jede Stelle. Anschließend wurden die Daten über die Oberfläche gesichert,
in der Vorschau geprüft und wiederhergestellt. Sicherung, automatische
Rücksicherung und Arbeitsbereich nach dem Neustart bestanden jeweils die
SQLite-Integritätsprüfung und enthielten alle 50.000 Stellen.

Die [CI](../.github/workflows/desktop.yml) baut und prüft Windows und Ubuntu 24.04
bei Codeänderungen. Reine Änderungen der Abnahmeberichte lösen keinen Paketbau aus.
macOS läuft nach Start von Hand. Maßgeblich ist das jeweilige CI-Ergebnis.
Die offenen externen Prüfmittel stehen in der [Aufgabenliste](aufgaben.md#was-noch-offen-ist).
