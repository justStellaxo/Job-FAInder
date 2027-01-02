# Änderungen

## Noch nicht veröffentlicht

- English is now the default interface language. German systems start in
  German. Choose **System**, **English** or **Deutsch** at first launch or
  in **Settings → Language**. The choice is saved on this device.
- Bei deutscher Systemsprache öffnet sich die App auf Deutsch, sonst auf
  Englisch. Die Auswahl unter **Einstellungen → Sprache** gilt für alle
  Profile. CSV-Importe erkennen beide Sprachen unabhängig von der Auswahl.

[Die neue Oberfläche in sechs Bildern](docs/automatik-rundgang.md) · [Automatik einrichten](docs/rust-desktop.md#automatik-im-entwicklungsstand-nach-050)

- Unter **Einstellungen → Automatik** lassen sich gespeicherte Suchen für
  mehrere Profile freigeben. Auf Wunsch laufen sie bei geschlossenem Fenster
  weiter. Unter Windows ist ein Start bei der Anmeldung möglich.
- **Heute** zeigt passende Stellen mit den Gründen für die Auswahl. Wer möchte,
  kann frühere Entscheidungen im selben Profil berücksichtigen lassen.
- **Bewerbung vorbereiten** erstellt lokale Entwürfe für Anschreiben und
  Lebenslauf. Vorhandene Texte bleiben erhalten. Du entscheidest über den Versand.
- Ein freigegebener lokaler EML-Ordner liefert Hinweise auf Jobalarme, Absagen
  und Einladungen. Die Zuordnung zu Bewerbungen prüfst du selbst.
- Bei Ausfällen versucht JobFINDER die betroffenen Quellen zweimal erneut.
  Systemhinweise für Treffer, Einladungen, Fristen und Ausfälle sind optional.

- JobFINDER zeigt die Suche und die Listen auf weißem Grund. Beim ersten Start
  steht der Profilname im Mittelpunkt. Unter **Einstellungen** lassen sich
  **Weiteres Suchprofil anlegen**, **Daten aus der früheren Version** und
  **Version und Lizenz** einzeln öffnen.
- **Quellen und Importe** bündelt die Firmenquellen, Adzuna und Jobalarm-Mails.
  Die Links für Arbeitgeber, Portale und eigene Stellen öffnen den passenden
  Bereich direkt.
- In den Treffern steht der Umkreis unter **Weitere Filter**. Ein aktiver
  Umkreis bleibt sichtbar und lässt sich mit dem × entfernen. Bei mehrdeutigen
  Ortsnamen fragt JobFINDER weiterhin direkt nach.

## [0.5.0](https://github.com/justStellaxo/Job-FAInder/releases/tag/v0.5.0) · Vorabversion vom 31.12.2026

Pakete gibt es für Windows, Linux und macOS mit Apple Silicon. Diese Version
bringt die überarbeitete Oberfläche für alle sieben Bereiche, das neue
Programmsymbol und den neuen 24-GB-Weg für die lokale KI unter Linux (mit
llama.cpp und DFlash-2 als Standard). Das Datenformat bleibt wie in 0.4.0 und
0.4.1. Beim [Wechsel](docs/rust-desktop.md#wechsel-auf-050) entsteht deshalb
**keine** automatische Sicherung.

- Die sieben Seiten haben eine gemeinsame Navigation und ein neues
  Programmsymbol. Im kleinen Fenster wechselt die Seitenleiste zu einem
  Menü. Der Einstieg führt direkt zum Anlegen oder Importieren eines Profils.
- In der Suche stehen Rollen und Umkreis bei ihren Eingabefeldern. Treffer
  und Bewerbungen zeigen Status und Arbeitgeber zusammen. Auf breiten
  Fenstern stehen Termine und nächste Schritte daneben.
- Die Stellenansicht zeigt die Beschreibung vor den eigenen Notizen.
  Die Berechnung der Passung lässt sich aufklappen. Lebenslauf, Entwurf,
  Ausgabe und Formularhilfe sind in einzelne Arbeitsschritte gegliedert.
- In den Einstellungen steht die Sicherung an erster Stelle. Das Löschen
  eines Profils steht getrennt am Ende der Seite.
- Unter Linux liest Orca nach der Rückkehr zur Suche die Felder für Rolle
  und Ort sowie die Schaltfläche für die Offline-Demo wieder vor.
- Glimmer lässt sich jetzt auch für NVIDIA-Karten mit 24 GB einrichten, zum
  Beispiel für eine L4. Bisher ging das nur mit den neuesten Karten und mehr
  Speicher. Der [neue Weg](tools/glimmer/README.md#einrichten-mit-llamacpp)
  nutzt eine kleinere Fassung des Modells, die Meta selbst dafür anbietet,
  und beschleunigt die Antworten standardmäßig mit DFlash-2 (abschaltbar mit
  `--no-dflash`). Eine Vorprüfung sagt dir vor dem großen Download, welcher
  Weg zu deiner Karte passt. Auf einer NVIDIA L4 hat der neue Dienst alle 40
  festen Testanfragen samt Abbruch und sauberem Beenden bestanden, im Median
  in 1,75 Sekunden je Antwort
  ([Messbericht](docs/lokale-kipruefung.md#messung-des-dienstes-und-von-dflash-2-auf-einer-l4-am-31122026)).
- Wechselst du zwischen den beiden Wegen, verlangt die App eine neue
  Verbindungsprobe. Gespeicherte Auswertungen bleiben erhalten.

## [0.4.1](https://github.com/justStellaxo/Job-FAInder/releases/tag/v0.4.1) · Vorabversion vom 31.12.2026

Pakete gibt es für Windows, Linux und macOS mit Apple Silicon. Diese Version
verbessert vor allem, wie die App deine Angaben im Lebenslauf versteht, und
reagiert beim Schreiben schneller. Das Datenformat bleibt wie in 0.4.0. Beim [Wechsel](docs/rust-desktop.md#wechsel-auf-041)
entsteht deshalb **keine** automatische Sicherung.

- Glimmer schlägt für gewöhnliche Stichpunkte im Lebenslauf etwas häufiger
  eine brauchbare Änderung vor. Im [Vergleich mit erfundenen Beispielen](docs/lokale-kipruefung.md#vergleich-der-anweisungen-für-stichpunkte-am-29122026)
  gelang das in 8 statt 6 von 11 Fällen. Falsche Vorschläge lehnt die App
  weiterhin ab.
- „Statt SAP habe ich Excel genutzt“ und „Zusammenarbeit mit SAP-Beratern“
  gelten nicht mehr als deine eigene SAP-Kenntnis. Die App führt SAP dann
  nur als erwähnt auf und fragt im Anschreiben nach. Das gilt auch für ganze
  Aufzählungen wie „Statt SAP, DATEV und Salesforce nutze ich Excel“ und für
  „Beauftragung von SAP-Dienstleistern“.
- „Zusammenarbeit mit Vertrieb und Controlling“ zählt nicht mehr als deine
  eigene Erfahrung in diesen Bereichen, weil hier Abteilungen gemeint sind.
  „Mitarbeit im Vertrieb“ zählt weiterhin.
- In Stellenanzeigen erkennt die lokale Auswertung auch „vorteilhaft“, „gern
  gesehen“ und ähnliche Wendungen als Wunsch.
- Steht in einer Anzeige unter „Voraussetzungen:“ zum Beispiel „SQL ist von
  Vorteil“, zeigt die lokale Auswertung das jetzt als Wunsch. Bisher meldete
  sie einen Widerspruch. Nennt derselbe Punkt vorher etwas ohne diesen
  Zusatz, etwa „Führerschein, Staplerschein von Vorteil“, ordnet sie ihn
  nicht ein.
- Eigene Kenntnisse werden auch erkannt, wenn sie im Lebenslauf hinter einer
  Personalsuche stehen, etwa „Entwickler mit SQL-Erfahrung gesucht, Rust
  nutze ich täglich“. Die gesuchte Kenntnis zählt weiterhin nicht als deine.
- Brichst du eine Anfrage an OpenAI ab, trennt die App die Verbindung sofort.
  Du kannst gleich danach eine neue Anfrage stellen und musst nicht mehr bis
  zu drei Minuten warten. Schon gesendete Anfragen können trotzdem Kosten
  verursachen.
- Bei sehr langen Lebensläufen reagiert die App beim Schreiben von Entwurf und
  Anschreiben deutlich schneller. Belege und Bestätigungen gehören weiterhin
  immer zum aktuellen Text.
- Beim Tippen wartet die App nicht mehr nach jeder Taste auf die Festplatte.
  Sie speichert nach einer kurzen Pause, spätestens nach zwei Sekunden, und
  sofort, wenn du etwas anklickst, wechselst oder die App schließt. Stürzt
  die App ab oder beendest du sie gewaltsam, kann die letzte Eingabe fehlen.
- Unter Linux kann ein anderes Programm auf deinem Rechner die Verbindung zum
  Bildschirmleser nicht mehr mit den bekannten fehlerhaften Nachrichten beenden.
  Die App übernimmt dafür [Korrekturen für D-Bus](vendor/zbus/NOTICE).

## [0.4.0](https://github.com/justStellaxo/Job-FAInder/releases/tag/v0.4.0) · Vorabversion vom 28.12.2026

Pakete gibt es für Windows und Linux. Diese Version enthält auch alle [Änderungen aus dem Entwurf 0.3.0](#030--entwurf-vom-27122026),
der nie veröffentlicht wurde.

**Vor dem Umstieg** die App schließen und den [gesamten Datenordner sichern](docs/rust-desktop.md#daten-und-wechsel).
Kommst du von 0.2.0 oder 0.1.x, sichert JobFINDER beim ersten Start den
bisherigen Stand und ändert das Datenformat. Ältere Programme können den
Arbeitsbereich danach nicht mehr öffnen. Beim Wechsel vom Entwurf 0.3.0
bleibt das Datenformat gleich. Dann entsteht **keine** automatische Sicherung.

### Lokale KI auf dem eigenen Rechner

- In den Einstellungen kannst du Glimmer auswählen. Das ist eine KI, die auf
  deinem eigenen Rechner läuft. Sie hilft bei der Stellenanalyse,
  bei Gesprächsfragen und bei Vorschlägen für den Lebenslauf.
  Du brauchst dafür Linux, eine [starke Grafikkarte](tools/glimmer/README.md)
  und eine getrennte Einrichtung. Auf dem vorgesehenen Gerät ist
  das Modell [noch nicht geprüft](docs/lokale-kipruefung.md). Eine andere Fassung
  beantwortete auf einer kleineren Karte alle 46 erfundenen Beispiele.
- Das Linux-Paket enthält jetzt die Programmdateien des lokalen Dienstes und
  die [Einrichtung](tools/glimmer/README.md#einmalige-einrichtung).
  Modell und Laufzeit sind nicht dabei. Nichts davon startet von selbst.
- Die Einrichtung nennt Grafikspeicher und Downloadgröße vor dem ersten
  Befehl. Mit `--check-device` prüfst du deine Grafikkarte, bevor du das große
  Modell herunterlädst. Ungeeignete Karten erkennt die Prüfung vorher.
- **Glimmer testen** gibt es auch direkt bei der Stelle und beim Anpassen
  des Lebenslaufs. Die Probe sendet keine Bewerbungsdaten. Einen
  geänderten Zugang kannst du vorher eintragen.
- Reicht die Zeit der lokalen Sitzung nicht mehr, sperrt die App neue Anfragen.
  Geprüfte Vorschläge kannst du weiter bearbeiten und als Entwurf speichern.
  Nach einem Ausfall oder Verbindungsabbruch ist eine neue Probe nötig.
- Dauert eine Anfrage zu lange, bleibt die lokale Sitzung danach benutzbar.
  Nach dem Beenden lässt sich der Dienst sofort neu starten. Er meldet,
  wenn das Modell nicht regulär beendet wurde.
- Für Interessierte gibt es einen [Prüflauf mit 40 erfundenen Beispielen](tools/glimmer/REVIEW.md#einmal-auf-dem-eigenen-gerät-messen)
  für das eigene Gerät. Ein [Nachweis je Auswertung](tools/glimmer/REVIEW.md#bericht-lesen)
  erleichtert den Vergleich und trennt fehlende Messwerte von rechtzeitigen
  Antworten. Schließt du dabei das Terminal, endet auch das Modell.

### KI-Antworten lesen und aufbewahren

- Lässt sich eine Antwort nicht speichern, geht sie nicht mehr verloren.
  Du kannst sie lesen, kopieren oder später speichern. Die bisherige
  Fassung bleibt bis dahin erhalten.
- Gespeicherte Antworten nennen den Anbieter. Sie zeigen, ob sich die
  Anzeige oder der einbezogene Lebenslauf seitdem geändert hat. Beim
  Kopieren bleiben diese Hinweise erhalten.
- Ein neuer Bericht öffnet sich einmal. Beim Scrollen bleibt deine
  Leseposition erhalten. Auf den Schaltflächen zum Kopieren und Löschen
  steht, um welchen Bericht es geht. Schlägt das Löschen fehl, bleibt
  der Bericht sichtbar.
- Der lokale Bericht zeigt Textstellen im Zusammenhang und jedes Zitat nur
  einmal. Wechselst du Profil, Text oder Anbieter, überschreibt eine
  verspätete Antwort keine andere Fassung.
- Nach dem Abbrechen erklärt ein Hinweis, warum die Schaltflächen noch
  gesperrt sind. Sie werden von selbst wieder frei. Fehlt der Name des
  OpenAI-Modells, steht das direkt bei der Stelle.

### Schutz deiner Daten bei KI-Anfragen

- Das Häkchen für den Lebenslauf gilt nur für eine Anfrage. Es entfällt auch,
  wenn die Stelle aktualisiert wird oder du den OpenAI-Schlüssel oder das
  Modell wechselst.
- Bei einem Jobalarm wartet die KI auf den ergänzten Anzeigentext. Absender
  und Datum der Benachrichtigung bleiben in der App.
- Glimmer hält erkannte Kontaktdaten aus den Zitaten heraus, auch häufige
  ausgeschriebene Mailadressen. Gehalt und Eintrittsdatum gelten nicht mehr
  als private Kontaktdaten.

### Lebenslauf und Belege

- Stehen Arbeitgeber, Zeitraum und Rolle in deinem Entwurf anders zusammen
  als im Lebenslauf, fragt die App vor der Ausgabe nach. Ganze Stationen
  darfst du ohne Rückfrage umsortieren oder weglassen.
- Nennt dein Lebenslauf nur Grundkenntnisse, einen Kurs oder eine frühere
  Nutzung, verlangt eine Aussage wie „Ich nutze Rust“ eine Bestätigung.
- Der Vergleich mit der Anzeige trennt eigene Kenntnisse, bloße Erwähnungen
  und Widersprüche, auch ohne KI. „Mir fehlt Erfahrung mit SAP“ oder
  „SAP: nein“ zählen nicht mehr als Kenntnis. Das gilt auch für Lernziele,
  eine Wunschstelle, eine Bewerbung für eine Tätigkeit und die Arbeit anderer
  Personen. Den vollständigen Originaltext kannst du weiter übernehmen.
- Fehlt nicht dir, sondern einem Lieferanten eine Kenntnis, bleibt dein
  eigenes Beispiel als Beleg verwendbar.
- Beim Bestätigen aller Kenntnisse für die Suche bleiben Lernziele, fremde
  Aufgaben und widersprüchliche Angaben außen vor. Für eine umformulierte
  strittige Kenntnis fragt die App vor der Ausgabe nach. Fremde
  Qualifikationen bestätigen auch in der E-Mail keine eigene Kenntnis.
- Ein KI-Vorschlag darf deine Rolle, Verantwortung oder Kenntnisstufe nicht
  verändern. Aus „Unterstützung der Teamleitung“ wird keine Teamleitung.
- Glimmer darf auch gewöhnliche Stichpunkte umformulieren. Aus „Angebote
  erstellt und Rechnungen geprüft“ wird zum Beispiel „Rechnungen geprüft
  und Angebote erstellt“. Versteht die App eine Zeile nicht vollständig,
  bleibt sie unverändert.
- Jedes Auswahlkästchen nennt die Textstelle der Anzeige, deinen bisherigen
  Text und den Vorschlag. Kürzungen sind gekennzeichnet. Die App nennt auch,
  wie viele Änderungen sie ausgelassen hat. Unveränderter Text aus
  deinem Lebenslauf bleibt bestätigt.
- Während die KI Vorschläge erstellt, ist der Entwurf gesperrt. Bisher
  verwarf eine Eingabe die Antwort.

### Anzeigen genauer auswerten

- „Remote: 100 %“, „Remote-Anteil: 40 %“ und „Remote: ja“ werden bei der
  Arbeitsweise erkannt. Das Einrichten von Homeoffice-Arbeitsplätzen gilt
  nicht mehr als Remote-Angebot.
- Glimmer liest auch Listen unter „Das wünschen wir uns:“ oder „Ihre
  zukünftigen Aufgaben:“ und Alternativen im nächsten Absatz. Pflichten für
  eine einzelne Gruppe überträgt es in den geprüften Listen nicht auf alle.
  Widerspricht eine Überschrift der Anforderung darunter, zählt die Stelle
  nicht als Beleg.
- Gewöhnliche Stichpunkte wie „Wareneingang in SAP gebucht“ gelten bei
  Glimmer als Beleg. „Machine Learning“, „Planen von Touren“ oder „ohne
  Beanstandung“ werden nicht mehr missverstanden. „Java-Script“ zählt auch
  nach einem Zeilenumbruch als JavaScript.
- Glimmer prüft, von wem eine Aussage handelt, auch bei weiteren Kenntnissen
  im selben Zitat. Wer Fachkräfte einstellt, liest oder anderen zusieht,
  hat damit in den geprüften Fällen noch keine eigene Erfahrung belegt.
- Bei einer geforderten Dauer weist Glimmer auf den Zeitraum im Lebenslauf
  hin. Es unterscheidet gewünschte Praxis von vorhandener Praxis und
  ein gefordertes Sprachniveau vom höheren Wunschniveau.
- Die Gesprächsvorbereitung fragt bei angekündigter Einarbeitung nach Zeit und
  Unterstützung, sofern die Anzeige das nicht schon beantwortet. Die Einarbeitung
  anderer und ein Starttermin zählen dabei nicht. Ist die Wochenstundenzahl
  genannt, entfällt die Frage nach dem Umfang der Teilzeit.
- Fügt Glimmer einer richtigen Aufgabe eine unnötige Zeile aus deinem
  Lebenslauf hinzu, bleibt die Aufgabe trotzdem sichtbar.
- Bei einer genannten Kenntnis schlägt die App als eigene Rückfrage vor,
  wofür sie im Arbeitsalltag gebraucht wird.
- Aus „Ich lerne Rust“ folgt keine fehlende Erfahrung. Bei einer
  Wunschqualifikation schlägt die App stattdessen eine Übungsfrage vor.

## 0.3.0 · Entwurf vom 27.12.2026

Der [Entwurf für Linux und Windows](docs/rust-abnahme.md#030-als-entwurf)
ist auf GitHub gespeichert. Die öffentliche Freigabe steht aus.
Für die Prüfung auf dem Mac war bei beiden Versuchen kein Rechner frei.

**Vor dem Umstieg** die App schließen und den [gesamten Datenordner sichern](docs/rust-desktop.md#daten-und-wechsel).
JobFINDER sichert beim ersten Start den bisherigen Stand und aktualisiert das
Datenformat. Ältere Programme bis einschließlich 0.2.0 können diesen
Arbeitsbereich anschließend nicht mehr öffnen.

### Suche und Treffer

- Die Suche beginnt mit zwei Eingabefeldern. Für jede Rolle und jedes
  Stichwort entsteht mit Enter, Komma oder beim Einfügen einer Liste eine
  kleine Schaltfläche mit ×. Die Rücktaste holt den letzten Begriff zur Bearbeitung
  zurück. **Suchoptionen** und **Weitere Filter** zeigen bei Bedarf die
  weiteren Eingaben.
- Für einen Treffer muss eine der eingegebenen Rollen vollständig passen.
  Bei „Rust Developer, Python“ reicht „Developer“ allein nicht. SearXNG
  und Adzuna erhalten bis zu drei verschiedene Rollen, auch wenn ein älteres
  Profil doppelte Begriffe enthält.
- Wer einen Ort eingibt, grenzt die Ergebnisse auf die Zielregion ein.
  Das gilt auch ohne Umkreis und für Remote-Angebote. Unklare Orte werden
  bei verbindlicher Region ausgeschlossen. Bei älteren Suchprofilen greifen
  die neuen Regeln nach einer Änderung von Rolle oder Ort oder beim Start
  einer Live-Suche. Für bestehende Bewerbungen bleibt die eigene Liste erhalten.
- SearXNG sucht gezielter nach Einzelanzeigen. Erkannte Übersichtsseiten
  und Indeed-Links werden aussortiert. Die Websuche bleibt auf Ausschnitte
  beschränkt. Einzeltreffer können dadurch fehlen.
- Die Trefferzahl nennt den betrachteten Suchlauf oder verweist auf die
  gespeicherten Stellen. Unterstrichene Titel führen zur Anzeige. Die
  Tastatur kehrt zur geöffneten Zeile zurück. Bleibt ein Lauf leer, nennt
  die App den häufigsten Ausschlussgrund oder ausgefallene Quellen.
- Hinweise zu geplanten Suchen behalten die damalige Mindestpassung auch
  nach einer Profiländerung oder einem Neustart.

### Profil und Bewerbungsunterlagen

- Über **Profil einfügen** lässt sich der kopierte Text des eigenen Profils
  aus LinkedIn, XING oder MyGreenhouse lokal übernehmen. Die bearbeitbare
  Vorschau erhält Überschriften und Listen. Die App ruft das Profil nicht ab.
  Kontaktdaten, Suchrolle und Ort ergänzt sie nur auf Wunsch.
- Kontakt, Anlagen und Kenntnisse lassen sich einzeln öffnen. Auch nach
  einem langen Lebenslauf führt **Zum Anfang** zu den Aktionen zurück.
  Verneinungen über mehreren Listenpunkten bleiben beim Abgleich erhalten.
- **Lebenslauf mit KI anpassen** erstellt Vorschläge zur geöffneten Anzeige,
  auch mit eigenem Anzeigentext. Der kostenpflichtige Aufruf benötigt einen
  eigenen OpenAI-Schlüssel und eine ausdrückliche Zustimmung. Die Vorschau
  zeigt den Bezug zur Anzeige und jede Änderung zur Auswahl. Die App
  überspringt unter anderem erkannte Berufswünsche und mehrdeutige Zitate.
  Prüfe die Bedeutung selbst.
- Nur die gewählten Formulierungen gelangen in die bearbeitbare Vorschau.
  Die Übernahme speichert einen eigenen Stellenentwurf. Das Original bleibt
  erhalten. Zusätzliche Angaben brauchen vor der Ausgabe eine Prüfung.
  Eine Bewerbung wird dabei nicht versendet.

### Linux

- Die Dateiauswahl verwendet eine neue Anbindung an das Desktop-Portal.
  Ein Abbruch der Mehrfachauswahl lässt Hinweise, Anlagen und Jobalarme
  unverändert.
- Eine [Korrektur für D-Bus](https://github.com/z-galaxy/zbus/pull/2251)
  schützt die Verbindung zur Sprachausgabe bei neueren Desktop-Nachrichten.
  Die Linux-Anbindung für Bildschirmleser braucht noch eine ältere Bibliothek.
  Die [lokale Anpassung](vendor/zbus/NOTICE) wird separat gegen neue Meldungen geprüft.
- Bildschirmleser unter Linux erkennen gesperrte Schaltflächen, etwa für
  die kostenpflichtige Anfrage, jetzt als inaktiv. Die Änderung übernimmt
  die [Korrektur von AccessKit](https://github.com/AccessKit/accesskit/commit/6ee0558b6315b3ef1594db24ce45a030ecac7cb5).

## [0.2.0](https://github.com/justStellaxo/Job-FAInder/releases/tag/v0.2.0) · Vorabversion vom 27.12.2026

**Vor dem ersten Start** bitte die bisherige Version schließen und den
Datenordner mit den Sicherungen aufbewahren. Beim [Wechsel von 0.1.x](docs/rust-desktop.md#daten-und-wechsel)
erstellt JobFINDER eine Sicherung und aktualisiert das Datenformat. Ältere
Versionen können die aktualisierte Datenbank nicht öffnen.

### Vom Einstieg zur Bewerbung

- Die [weiße Oberfläche](docs/weiterentwicklung.md) zeigt Rolle, Ort und
  Suchaktionen direkt beim Einstieg. Die sieben Bereiche lassen sich per
  Tastatur erreichen. Bei schmalen Fenstern und bis zu 200 % Vergrößerung
  rücken die Felder untereinander. Die Texteingabe bleibt dabei aktiv.
- Die Trefferliste zeigt mehr Stellen auf einmal. Die Schaltflächen für die vorherige
  und nächste Stelle wechseln auch die Listenseite. Beim Zurückkehren bleibt
  die gerade gelesene Stelle markiert. Beim Blättern per Tastatur
  behalten „Weitere“ und „Vorherige“ ihre Position. Das gilt auch für
  mehrseitige Hinweise im Monatsnachweis und beim Tabellenimport.
- Nach dem Import führt die Tastatur zurück zur Tabellenauswahl oder
  zum Bericht über die alte Datenbank. Vor einer Wiederherstellung
  beginnt die Prüfung beim Vergleich der Daten. Eine fällige Suche
  wartet danach auf die Profilwahl.
- Die Liste prüft gleiche Suchwörter nur einmal. Ist ein Wort zu lang,
  erscheint ein Hinweis. Der Textfilter bleibt auch dann einzeln entfernbar.
- In der Arbeitgeberauswahl führt die Tastatur zur nächsten verfügbaren
  Firma. Beim Nachladen wird die erste neue Auswahl sichtbar. Wer schon
  im Filter weiterschreibt, behält die Eingabeposition.
- Die Anzeige steht vor der Bearbeitung. Ein eigener Entwurf führt zurück
  zur Schreibposition. Eine ausgewählte Anlage bleibt auch ohne Entwurf
  auffindbar. Vor dem Export stehen Empfänger, Dateinamen und Reihenfolge
  der Unterlagen fest. Ein ungenutzter Entwurf kann für später erhalten
  bleiben, wenn etwa der Lebenslauf im Original verwendet wird.
- Jede neue Aussage im Anschreiben wird mit ihrem Satz gezeigt.
  Bei einer Unterbrechung geht es mit der nächsten offenen Angabe weiter.
  Gedrückt gehaltene Tasten lösen keine weiteren Bestätigungen aus.
  Auch ein Doppelklick beim Anlegen der E-Mail gibt die Unterlagen nicht
  frei. Die Eingabe beginnt im Empfängerfeld.
- Die Bewerbungsübersicht führt direkt zu Aufgaben, Fristen, Gesprächen und
  ungeklärten Übergaben. Ändert sich die Anzeige, bleiben die ursprünglichen
  Angaben erkennbar, auch in Erinnerungen und im Kalender. Fehlende Angaben
  lassen sich aus dem Monatsnachweis heraus ergänzen. Das Versanddatum
  lässt sich vor der Bestätigung prüfen und korrigieren. Die Demo zählt
  im Nachweis nicht als Bewerbung.
- Im Monatsnachweis bleiben Titel, Arbeitgeber und Link möglichst auf
  derselben Seite. PDF und Word übernehmen auch Sternchen in Stellenbezeichnungen,
  Firmennamen und Links wörtlich.

### Suche und Stellenangebot

- Jetzt stehen [88 Arbeitgeber](docs/arbeitgeber.md) zur Wahl, 38 mehr als
  in 0.1.2. Namen und Branchen sind durchsuchbar. Hinzu kommen weiterhin
  [zehn Feeds](docs/feeds.md) und [116 Portale zum manuellen Öffnen](docs/portale.md).
- Mehrere benannte Suchen je Profil speichern auch Quellen und Filter.
  Die Treffer lassen sich auf reine Remote-Stellen oder auf Angebote ohne
  bekannte Schließung beschränken. Die Ortsauswahl für Deutschland,
  Österreich, die Schweiz und Liechtenstein erkennt weitere Orte und Postleitzahlen.
- Die App erläutert vor einer Suche, wohin Suchbegriffe gehen. Für die
  Wiederholung mit einer abgewählten Suchmaschine ist eine neue Zustimmung
  nötig. Zeitpläne berücksichtigen laufende Eingaben und merken sich die
  gewählte Schwelle für Hinweise.
- Unvollständige Abrufe markieren Stellen nicht als verschwunden. Wiederverwendete
  Links, getrennte Bewerbungen und nachträglich ergänzte Anzeigen werden
  beim Abgleich mit den gespeicherten Angaben berücksichtigt.

### Schutz der eigenen Daten

- Die [Formularhilfe](docs/rust-browser.md) zeigt das genaue Formularziel und
  prüft den sichtbaren Stellentitel vor der ersten Eingabe und während der
  Übergabe. Offene Fragen und Einwilligungen bleiben manuell. Bei unklarem
  Versand schützt die Sperre auch über Profilgrenzen hinweg.
- Texte, Dateivorschauen, Jobalarme und die Funktion „Rückgängig“ bleiben
  beim zugehörigen Profil. Beim Ersetzen des Lebenslaufs werden Original
  und Text gemeinsam gespeichert. Zusätzliche Behauptungen und Verneinungen
  werden auch über Zeilenumbrüche hinweg geprüft.
- Vor einer manuellen Sicherung oder einer Profillöschung prüft die App,
  ob die Kopie lesbare Profile, Stellen und Suchläufe enthält. Eine
  Wiederherstellung vergleicht den lokalen Stand erneut und verwendet die
  geprüfte Kopie aus der Vorschau. Geplante Suchen anderer oder wiederhergestellter
  Profile warten auf eine ausdrückliche Auswahl.
- Die Pakete enthalten die Lizenztexte aller vier eingebundenen
  Oberflächenschriften. Für ältere Pakete stehen die [ergänzenden Hinweise](docs/schriftlizenzen-0.1.txt)
  separat bereit.

Die [172 Einzelkriterien](docs/abnahme-kriterien.md), die
[Messungen mit 5.000 Stellen](docs/lastpruefung.md) und die
[verbleibenden externen Prüfungen](docs/aufgaben.md) sind einzeln dokumentiert.

## [0.1.2](https://github.com/justStellaxo/Job-FAInder/releases/tag/v0.1.2) · Vorabversion vom 27.12.2026

### Unterlagen und Bewerbungen

- Der eigene Lebenslauf gilt für Entwurf, Export und Bewerbung als bestätigt.
  Zusätzliche persönliche Aussagen sind einzeln zu prüfen, auch in Betreff
  und Text der E-Mail. Aus der Anzeige zählen nur Firma, Titel und Ansprechperson
  als Beleg. Eine geforderte Qualifikation gilt nicht als eigene Erfahrung.
- Bei einem Wechsel von Profil, Lebenslauf, Kontaktdaten, Anzeige oder Ziel
  verfällt die Freigabe für das Formular. Bei ungewissem Versand bleiben
  die ursprüngliche Adresse und die Sperre auch nach einem Neustart erhalten.
- Neu ausgegebene Unterlagen bleiben in der damaligen Fassung abrufbar,
  wenn der Lebenslauf ersetzt oder eine Anlage gelöscht wird.
  Die PDF-Ausgabe unterstützt zusätzliche europäische Schriftzeichen.
- Notizen, Termine und der Bewerbungsstand bleiben beim Zusammenführen
  und späteren Trennen von Treffern erhalten. Korrigierte Bewerbungsdaten
  zählen in Monatsnachweisen und Statistiken nur noch für den richtigen Monat.

### Suche und Bedienung

- Bei mehrdeutigen Orten wie Frankfurt und Neustadt bietet die App eine Auswahl.
  Die Filter berücksichtigen auch Gehalt und Vertragsart aus dem Anzeigentext.
  Die Liste lässt sich nach Titel oder Firma sortieren.
- Eine unvollständige Arbeitgeberliste reicht nicht aus, um eine Stelle als
  verschwunden zu markieren. Vor dem Öffnen einer prüfbaren Arbeitgeberanzeige
  oder eines Formulars zeigt die App das Ergebnis der erneuten Abfrage.
- Einzelne Quellen lassen sich abbrechen und wiederholen. Auch bei Import,
  Sicherung und Wiederherstellung bleibt das Fenster bedienbar.
  Die CSV-Vorschau zeigt Probleme mit der jeweiligen Zeilennummer.
- Die Tastaturbedienung und die Beschriftung für Bildschirmleser wurden
  überarbeitet. Erinnerungen aus anderen Profilen bleiben sichtbar.
- Die [Messung mit 5.000 Stellen](docs/lastpruefung-0.1.2.md) prüft den Aufbau der
  Trefferliste und jede Filteränderung einzeln. Für die
  [172 Kriterien](docs/abnahme-kriterien.md) sind die Belege und Grenzen aufgeführt.

### Wechsel von einer älteren Version

Vor dem Wechsel eine Sicherung anlegen. Bereits gelöschte Dateien lassen
sich rückwirkend nicht ergänzen. Ältere Erinnerungen bleiben sichtbar,
wenn die Daten keinen gemeinsamen Löschvorgang erkennen lassen. Beim
ersten erneuten Import einer früher exportierten Wiedervorlage kann im
Kalender ein zweiter Eintrag erscheinen. Ab jetzt hat jede Wiedervorlage
eine eigene Kennung, auch bei derselben Stelle in zwei Profilen.

## 0.1.1

- [50 Arbeitgeber](docs/arbeitgeber.md) lassen sich nach Name und Branche filtern.
  30 davon sind neu. Alle 50 lieferten bei den Probeabrufen Stellen.
  Wenn die Liste nur die technische Kennung liefert, zeigt die App bei diesen
  Arbeitgebern den Firmennamen an.
- [Karriere.NRW](docs/feeds.md) ergänzt als zehnter Feed Stellen und Ausbildungsangebote
  im öffentlichen Dienst. Die App weist auf die begrenzte erste Seite hin
  und verlinkt die vollständige Suche. Fehlt der Anzeigentext, verweist die
  Detailansicht auf das Original.
- Die Portalübersicht enthält Jobspresso und Startup Jobs. Veraltete oder eingeschränkte Links
  wurden ersetzt und die Suche bei Jobware sowie Randstad angepasst.
- Die Websuche fragt gezielt nach Stellenangeboten. Sie lässt bekannte Lexika
  und erkennbare Berufsratgeber aus und zählt sie im Suchverlauf separat.
- Die Trefferliste und die Meldung nach einer geplanten Suche unterscheiden
  Stellen von Suchhinweisen. Gemischte Ergebnisse heißen „Treffer“.
- Der Import von [Jobalarm-Mails](docs/jobalarmpruefung.md) erkennt die Titellinks von
  zehn Anbietern einschließlich PeelJobs. Zieladressen lassen sich vor der Übernahme
  aufklappen. Der Aktivitätsverlauf enthält keine zusätzliche Kopie des Links.
- Regionale [Berufsbezeichnungen](docs/berufspruefung.md) und Schreibvarianten werden
  besser erkannt. Eine Kochhilfe gilt bei der Suche nach einem Koch als eigener Beruf.
- Die [Gehaltsorientierung](docs/rust-desktop.md#gehaltsorientierung-in-deutschland)
  zeigt für Deutschland und alle Bundesländer den Median und die mittleren 50 Prozent.
- Die Formularassistenz zeigt bei offenen Lever-Fragen den Fragetext an.
  Der Start von Chrome hat bei hoher Systemlast mehr Zeit. Die Assistenz
  wiederholt keine Formulareingaben und keinen Versand.
- Die App benennt Fenster, Filter und Bildlaufleisten für Bildschirmleser. Bei schmalen
  Fenstern wechseln Auswahlfelder bei Bedarf in die nächste Zeile.
- Dateidialoge erhalten das Hauptfenster als übergeordnetes Fenster. Die
  Sicherungsvorschau, der CSV-Import und der Bewerbungsnachweis verwenden bei
  einem Eintrag die Einzahl.
- Die Prüfung großer Sicherungen liest Stellen und Suchläufe einzeln.
- Beim Neustart unter Linux bleibt der Arbeitsbereich auch dann verfügbar,
  wenn ein gerade gestarteter Hilfsprozess noch einen Dateideskriptor hält.
- Die Archive enthalten zusätzlich Anleitungen für Arbeitgeber und Feeds.
- Die Paketprüfung erfasst auch Wayland und die Navigation im Windows-Fenster.
  Unter Linux gibt es einen [Test für den Versionswechsel](packaging/linux/upgrade.py).

## [0.1.0](https://github.com/justStellaxo/Job-FAInder/releases/tag/v0.1.0) · Vorabversion vom 26.12.2026

Erste Fassung der Desktop-App in Rust. Sie ersetzt die frühere Python-Version.

### Neu

- Neun öffentliche Feeds einschließlich Nomado24, Euro Remote Talent und Remote Backend Jobs.
  Pinpoint ist als weitere Arbeitgeberplattform verfügbar. 20 Firmen lassen sich direkt auswählen.
- 116 externe Stellenportale in sieben Gruppen mit Filter für Namen und Gruppen.
- Windows und Linux prüfen die entpackten Pakete in GitHub Actions mit einer geplanten
  Offline-Suche. Für lokale Pakete gibt es optionale Signierung und Apple-Notarisierung.
- **Suche:** Umkreis für DE, AT, CH und LI, softgarden, Lever EU, Adzuna mit eigenem Schlüssel, Boards
  aus einer eingefügten Adresse, Stellen aus einem Link, Jobalarm-Mails, geplante Suche.
- **Bewertung:** Berufe und Orte in Deutsch und Englisch, Homeoffice-Angaben mit Tagen und Absagen,
  Erfahrungsstufe und Gehalt aus dem Text, Grund für ausgeschlossene Stellen.
- **Treffer:** Gruppen für dieselbe Stelle aus mehreren Quellen, Hinweise auf neue, geänderte und nicht
  mehr gefundene Stellen, mehr Filter.
- **Unterlagen:** Original-Lebenslauf, Anschreiben, Anlagen, Bewerbungsmappe als PDF, E-Mail-Entwurf,
  Checkliste und Gesprächsfragen.
- **Bewerbungen:** Kontakte, Termine, Warnung vor Doppelbewerbungen, Hinweise auf auffällige Anzeigen,
  Nachweis je Monat, CSV-Import.

### Geändert

- Die Treffer zeigen Quellenlinks, Adzuna-Logo und die Herkunft geschätzter Gehälter.
- Abrufabstände der Feeds gelten auch nach Abbruch und Fehlern. Ist der Zwischenspeicher
  nicht beschreibbar, fällt der Abruf mit einem Hinweis aus.
- Treffer und CSV zeigen das Aktualisierungsdatum der Quelle und den Tag, an dem JobFINDER eine
  Textänderung erkannt hat, getrennt an.
- Beim Windows-Paketbau startet die lokale SearXNG-Prüfung jetzt aus dem fertig entpackten ZIP.
  Die Anleitung zur Browserassistenz liegt allen Paketen bei.
- Stellen ohne erkennbaren Ort werden trotz „Zielregion erforderlich“ nicht mehr ausgeschlossen, sondern
  gekennzeichnet.
- Der Firmenname zählt nicht mehr für Suchbegriffe und Kenntnisse.
- „Nur ausfüllen“ endet nicht mehr bei CAPTCHA oder Zusatzfragen, sondern listet sie als offen auf.
  Die Assistenz bedient CAPTCHA nie.
- Der Original-Lebenslauf geht unter seinem eigenen Dateinamen an das Formular.
- Beim Löschen des Lebenslaufs fragt die App, ob exportierte Fassungen und Anlagen bleiben.

### Behoben

- Fehlende Anzeigentexte zählen bei der Bewertung als unbekannt. Fehlt bei derselben
  Arbeitgeberstelle der nächste Text, bleibt der letzte bekannte Text gekennzeichnet erhalten.
- Die Vorschau löst verknüpfte Firmennamen in JobPosting-Daten auf. softgarden liefert
  das Änderungsdatum teilweise auf der Ebene des Listeneintrags.
- Jobalarme behalten getrennte Stellen hinter unterschiedlichen URL-Fragmenten bei.
  Angehängte HTML-Dateien liefern keine Treffer.
- Die geplante Suche berücksichtigt den nächsten Fälligkeitstermin beim Aufwecken des Fensters.
- Gleich lange Textänderungen konnten falsche Dublettengruppen bestehen lassen. Eine manuelle
  Trennung wird jetzt für beide Stellen in einer Transaktion gespeichert.
- Eine laufende Suche aktualisiert offene Treffer und Hinweise auch bei unveränderter Trefferzahl.
- In der Stellenansicht fehlten Richtungspfeile. Bei einer einzelnen Stelle oder Quelle stand der Plural.
- Treffer gingen verloren, wenn das Fenster während einer Suche geschlossen wurde.
- Eine Suche konnte selbst erfasste Stellen überschreiben.
- „Homeoffice kann nicht angeboten werden“ galt als Homeoffice.
- „Köln, DE“ traf jede Stelle in Deutschland.
- Gespeicherte Stellen behielten nach einer Profiländerung ihre alte Bewertung.
