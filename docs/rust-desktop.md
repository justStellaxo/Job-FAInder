# JobFINDER Desktop · 0.5.0

## Language and first steps in the development build

The version after 0.5.0 follows your system language at launch. German is
used for German locales such as `de-DE`, `de-AT` and `de-CH`. English is
the default for all other locales and when the system has no preference.

1. Choose **System**, **English** or **Deutsch** on the welcome screen.
   You can change this later in **Settings → Language** or
   **Einstellungen → Sprache**. The app saves the choice in `language.txt`
   in the local data folder, separately from profile backups.
2. Enter a profile name and choose **Create profile**. Select **Start offline
   demo** for three example jobs. A live search only uses selected sources.
3. Open a job in **Results** and choose **Save**. Use **Applications** to
   track drafts, follow-ups and interviews. Confirm a submission only after
   checking that it went through.
4. To schedule a saved search, enable it in **Settings → Automation**.
   Background operation and reading a local email folder are optional.
5. Under **Settings**, choose **Back up all profiles** and keep the
   unencrypted file in a secure place.

A language change affects new templates, controls and reports. The app
preserves the original wording of existing notes, drafts, saved messages,
source quotes and listings. The 0.5.0 download has a German interface.

## Sprache im Entwicklungsstand nach 0.5.0

JobFINDER startet bei deutscher Systemsprache auf Deutsch, sonst auf Englisch.
Wähle beim ersten Start oder unter **Einstellungen → Sprache** zwischen
**System**, **English** und **Deutsch**. Die Auswahl gilt sofort für alle
Profile. Sie liegt als `language.txt` im lokalen Datenordner und bleibt beim
Wiederherstellen einer Profilsicherung erhalten. **System** folgt wieder der
Sprache des Geräts. Eigene Texte und vorhandene Entwürfe bleiben unverändert.

## Start

Entpacke das ganze Archiv. Unter Windows öffnest du `JobFINDER\jobfinder.exe`,
unter Linux `JobFINDER/jobfinder` und auf dem Mac `JobFINDER.app`. Lass den
Ordner `searxng` neben dem Programm. Du brauchst einen Desktop mit OpenGL
und unter Linux für die Dateiauswahl ein XDG-Portal mit der
D-Bus-Bibliothek (`libdbus-1.so.3`) oder Zenity. Die Vorabversion
hat keine Herausgebersignatur. macOS kann die App beim ersten Start
blockieren, weil sie nicht notarisiert ist. Die Lizenzen liegen in `licenses`.

**Beim [Wechsel von einer älteren Version](#wechsel-auf-050)** sichere zuerst
deine Daten. Nach dem ersten Start ab 0.4.0 kann 0.2.0 oder 0.1.x den
Arbeitsbereich nicht mehr öffnen.

**Zum Ausprobieren** legst du ein Profil an und wählst **Offline-Demo starten**.
Die drei fiktiven Stellen haben keinen Bewerbungslink und zählen im Nachweis
nicht mit. Die Demo selbst ruft keine Dienste auf.

Mit `Strg+1` bis `Strg+7` wechselst du zwischen Suche, Treffern, Bewerbungen,
Nachweis, Lebenslauf, Verlauf und Einstellungen. Mit `Tab` gehst du vor,
mit `Umschalt+Tab` zurück. `Strg` und `+` oder `−` ändern die Größe, `Strg+0`
setzt sie zurück. Auf dem Mac steht `⌘` anstelle von `Strg`.
In einem längeren Entwurf springst du mit `Strg+Pos1` zum Anfang und
mit `Strg+Ende` zum Schluss. Auf dem Mac gehen auch `⌘+↑` und `⌘+↓`.

## Eigenes Profil einfügen

1. Klicke beim ersten Start oder unter **Lebenslauf** auf **Profil einfügen**.
2. Öffne dein eigenes Profil bei LinkedIn, XING oder Greenhouse im Browser.
   Klappe die Bereiche auf, die du übernehmen möchtest. Markiere mit
   `Strg+A` die sichtbare Seite, kopiere mit `Strg+C` und füge sie mit
   `Strg+V` in das Feld **Profiltext** ein. Auf dem Mac verwende `⌘`.
   Auch Text aus einem eigenen Dokument ist möglich. Ein Link allein genügt
   nicht. JobFINDER ruft keine Profilseiten ab und braucht keine Anmeldung.
3. Prüfe die **Vorschau**. Die App erkennt typische Menüs, Profilabschnitte,
   Überschriften und Listen. Das Ergebnis ist bearbeitbarer Text. Bilder,
   Spalten und das grafische Layout der Website werden nicht kopiert.
   `#` und `##` kennzeichnen Überschriften. Entferne Reste der Navigation,
   fremde Angaben, Anmeldedaten und private Links. Beim Anlegen kannst du
   den Profilnamen ändern.
4. Übernimm auf Wunsch die angezeigten Kontaktdaten, die Rolle oder den Ort.
   Vorhandene Felder bleiben erhalten. Bei einer geplanten Suche ändern
   sich die Suchbegriffe und der Ort nicht. Prüfe Änderungen an Vorschlägen
   erneut. Die Übernahme startet keine Suche.
5. Lege das Profil an oder bestätige den Lebenslauf für das aktuelle Profil.
   Der übernommene Text gilt als dein eigener, bestätigter Lebenslauf.
   Beim Ersetzen entfällt die bisherige Originaldatei am Profil. Bestehende
   Bewerbungen, frühere Fassungen, Anlagen und bestätigte Kenntnisse bleiben
   erhalten. **Verwerfen** schließt die Vorschau ohne Speicherung.

## Stellen finden

1. Trage unter **Suche** eine Rolle und einen Ort ein. Trenne mehrere
   Rollen mit Enter oder Komma. Du kannst auch eine ganze Liste einfügen.
   Für jede Rolle erscheint eine kleine Schaltfläche. Das × entfernt sie.
   Mit der Rücktaste im leeren Feld bearbeitest du die letzte Rolle.
   Mehrere Orte trennst du mit Kommas. **Suchoptionen** öffnet die
   Einstellungen für Titel, Zielregion, Präsenzstellen, Kenntnisse und Firmen.
   Ein Hinweis erinnert beim Zuklappen an aktive Einschränkungen.
   Eine Rolle muss vollständig im Titel oder Text
   vorkommen. „Rust Developer, Python“ findet eine Entwicklerstelle mit Rust
   oder eine Stelle mit Python. Nur „Developer“ genügt hier nicht. Bei
   mehreren passenden Rollen zählt die beste. **Alle Suchwörter im Titel**
   grenzt die Auswahl auf die Überschrift ein.
   Sobald du einen Ort eingibst oder auswählst, ist **Zielregion erforderlich**
   aktiv. Das gilt auch bei **Nur Ortsname** und für Remote-Stellen.
   **Firmen ausschließen** gilt für neue Suchen. Bereits gespeicherte
   Angebote dieser Firmen bleiben erhalten. Bei älteren Suchprofilen greifen
   die neuen Regeln, sobald du Rolle oder Ort bearbeitest oder **Live suchen**
   wählst. Ein früherer Lauf bleibt über **Verlauf** vollständig einsehbar.
   Das × bei **Suche** zeigt in der aktuellen Liste auch gespeicherte Stellen
   ohne passende Suchbegriffe. Die Bewerbungsübersicht bleibt unabhängig.
2. Ein **Umkreis** erweitert die Suche zum Beispiel von Köln bis nach
   Leverkusen. Bei verbindlicher Region zeigt die Liste nur Angebote mit
   passendem Arbeitsort. Neue Läufe nennen ungeklärte Arbeitsorte unter den
   Ausschlüssen. Ein Klick auf das × beim Ort oder Umkreis zeigt in dieser
   Liste auch bereits gespeicherte Stellen mit unklarem Fundort. Suchprofil, Verlauf und Bewerbungen
   bleiben erhalten. Bei abgewählter Zielregion beeinflusst der Ort die
   Reihenfolge. Ein eingestellter Umkreis filtert dann weiter, lässt aber
   vollständig ortsunabhängige Stellen und zunächst auch unbekannte
   Entfernungen zu. Die App berechnet
   die Luftlinie zwischen Ortsmittelpunkten in Deutschland, Österreich,
   der Schweiz und Liechtenstein auf diesem Rechner. Wähle bei mehrdeutigen
   Ortsnamen den passenden Ort aus. Eine Angabe wie „Paris, Frankreich“
   bleibt bei der Websuche eine Ortsangabe. Außerhalb der eingebetteten
   Ortsdaten vergleicht die App Stadt und Land im Text. Sie schätzt dort
   keine Entfernung. Trenne ganze Adressen am besten mit einem Semikolon.
3. Über **Live-Quellen wählen** legst du fest, wo gesucht wird. **Startquellen
   übernehmen** wählt bei einem leeren Profil die Websuche und zehn öffentliche
   Stellenlisten. Prüfe den Hinweis direkt über **Live suchen**. Er nennt die
   Empfänger deiner Suchbegriffe. Während der Suche kannst du weiterarbeiten.
   Die App speichert die Treffer nach jeder Quelle.
4. Unter **Gespeicherte Suchen** kannst du mehrere Varianten pro Profil
   benennen. **Suche laden** übernimmt die Suchfelder, Quellen und Trefferfilter
   ohne Abruf. Bei aktivem Zeitplan bestätigst du die Übernahme für künftige
   Läufe. Kontakt, Lebenslauf, Zugänge und Bewerbungen bleiben gleich.
   **Aktualisieren** ersetzt die Auswahl, **Löschen** entfernt nur den Auftrag.

### Woher kommen die Stellen?

- **Arbeitgeber wählen** öffnet [88 Vorschläge](arbeitgeber.md). Suche nach
  Firma oder Branche und aktiviere einzelne Firmen. Über **Arbeitgeber
  hinzufügen** kannst du eine Karriereadresse einfügen. Die Auswahl siehst
  du unter **Aktive Firmenquellen**. Bei großen Firmen kann
  diese gekürzt sein. Einen übernommenen früheren Anzeigentext erkennst du
  am Hinweis in der Stelle.
- Die [öffentlichen Stellenlisten](feeds.md) und Arbeitgeberlisten werden
  ohne Suchbegriffe geladen und auf dem Rechner gefiltert. Bei Karriere.NRW
  wird die erste Seite abgerufen.
- Die Websuche mit **SearXNG** sucht nach einzelnen Ausschreibungen. Bis
  zu drei verschiedene Rollen und die eingegebenen Orte gehen an Suchmaschinen.
  „Rust, rust, Python, SQL“ verwendet Rust, Python und SQL. Mehrere
  Orte zählen als Alternativen. „Halle, NRW“ bleibt zusammen. Die App
  überspringt Indeed-Links, erkennbare Übersichten und Ratgeber. Wie viele
  herausfallen, steht im Verlauf. Ein **Suchhinweis** ist ein Ausschnitt.
  Bei mehreren Ausschnitten derselben Anzeige bevorzugt die App einen mit
  der vollständigen gesuchten Rolle. Jeder Ausschnitt bleibt für sich.
  Der gesuchte Ort allein belegt keinen Arbeitsort. Fehlt die Ortsangabe der
  Quelle, verwendet JobFINDER einen eindeutig genannten Ort in Überschrift
  oder Ortsfeld. Prüfe die Ausschreibung auf der Zielseite. Frühere Funde
  bleiben gespeichert.
- [Adzuna](adzuna.md) erhält bis zu drei verschiedene Titel, den ersten Ort und deine
  Zugangsdaten. Der Zugang gilt für **alle Profile**, die Länderauswahl je
  Profil. Sobald du den Zugang einträgst, kann eine fällige Suche mit
  bereits gewähltem Adzuna sofort starten. Windows speichert die Angaben in
  der Anmeldeinformationsverwaltung, sonst gelten sie bis zum Beenden.
- **Portale im Browser** enthält 116 Links in sieben Gruppen. Suche nach
  Name oder Gruppe und wähle gegebenenfalls Rolle und Ort. Der Browser
  öffnet das gewählte Ziel mit den im Link enthaltenen Suchangaben.
  JobFINDER liest die Portale nicht aus.

### Eigene Stelle oder Jobalarm übernehmen

Über **Stelle erfassen** kannst du eine Anzeige auch ohne Link eintragen
oder eine Initiativbewerbung anlegen. **Stelle aus dem Link lesen** prüft
`robots.txt` und ruft die Seite bei erlaubtem Zugriff einmal ab. Gesperrte
Portale und private Adressen sind ausgeschlossen.

**Jobalarm-Mails einlesen (.eml)** liest Titel, Link, Absender-Domain und
Datum. Mit **Vollständige Adresse anzeigen** kannst du den Link prüfen.
Der Import öffnet keinen Link. Erst nach Auswahl und Bestätigung landen die
Hinweise im Profil. Weiterleitungen können persönliche Kennungen enthalten,
auch in Exporten und Sicherungen. Prüfe das vor der Weitergabe.
[Geprüfte Vorlagen](jobalarmpruefung.md).

Bevor du KI für einen Jobalarm nutzt, trage über **Stelle erfassen**
die vollständige Anzeige mit demselben Link ein. Der Hinweis mit
Absenderdomain und Datum bleibt in der App. Du kannst einen früheren
Bericht weiterhin lesen oder löschen.

Bei **Gleicher Link, andere Angaben** oder **Mehrere Stellen mit demselben
Link** vergleiche Titel, Firma und Ort. Wähle **Dieselbe Stelle ergänzen**
nur für die passende Ausschreibung. Wenn mehrere Hinweise infrage kommen,
ist keine eindeutige Ergänzung möglich. **Als weitere Stelle speichern**
legt eine eigene Stelle mit getrennten Notizen und Entwürfen an.

## Treffer auswählen

Neben der Trefferzahl siehst du, ob du die **gespeicherten Stellen** oder
einen einzelnen **Suchlauf** mit seinen damaligen Suchbegriffen ansiehst.
Klicke auf den unterstrichenen Stellentitel oder wähle ihn mit der Tabulatortaste
und drücke Enter. Blättere mit **Vorherige Stelle** und **Nächste Stelle**.
Dabei bleibt ihr Status gleich. **Zur Liste** führt zur markierten Zeile.
**Merken** und **Ignorieren** wechseln zur nächsten neuen Stelle. Dafür
kannst du auch das Wischfeld, `Alt+M` oder `Alt+I` verwenden. `Strg+Z` nimmt
die letzte Entscheidung zurück. Wischen verschickt keine Bewerbung.

- **Filtern nach** durchsucht Titel, Firma, Ort und Beschreibung. Alle
  Wörter müssen vorkommen. Für „Köln“ kannst du auch „Koeln“ schreiben.
  Ein langer Suchtext erscheint in der Übersicht gekürzt. Im Eingabefeld
  bleibt der ganze Text erhalten. Mit dem × entfernst du den Filter.
- Neben dem Suchfeld wählst du den Status. **Weitere Filter** öffnet die
  Sortierung und die übrigen Einstellungen. Ein aktiver Filter bleibt auch
  eingeklappt sichtbar und lässt sich mit dem × entfernen. Die Liste unter
  **Bewerbungen** hat eine eigene Auswahl.
- **Remote oder hybrid** kann Stellen mit einzelnen Präsenztagen einschließen.
  **Nur aktive Stellen** blendet bekannte Schließungen, abgelaufene Fristen
  und nicht mehr gefundene Stellen aus. Der Filter ruft keine Seite auf.
- Die Auswahl umfasst auch Passung, Umkreis, Alter, Arbeitszeit,
  Vertrag, Sprache, Stufe, Quelle und Gehalt. Für das Alter zählt das
  Veröffentlichungsdatum. Angaben aus dem Text können falsch erkannt sein.
  Die Passung vergleicht das Angebot mit dem Profil. Sie sagt nichts über
  die Aussicht auf eine Zusage aus.
- **Aktualisiert laut Quelle** ist das Datum des Anbieters.
  **Textänderung erkannt am** nennt den Tag, an dem die App einen anderen
  Titel oder Text festgestellt hat. Beides steht auch in der CSV-Datei.
  „Nicht mehr gefunden“ setzt einen vollständigen Abruf der Arbeitgeberliste voraus.
- Dieselbe Stelle aus mehreren Quellen erscheint einmal, die Arbeitgeberanzeige
  hat Vorrang. Mit **Gehört nicht zusammen** trennst du eine falsche Zuordnung.
  Status, Notizen und Aufgaben gelten normalerweise für alle Fundorte.
  Bestehende Entwürfe und versandte Bewerbungen bleiben am jeweiligen Fundort.
  Zwei getrennte Bewerbungen behalten eigene Notizen, Aufgaben und Termine.
  Über **Zur Ausgangsstelle** kommst du vom anderen Fundort zurück.

## Bewerbung vorbereiten

1. Öffne die Anzeige. **Bewerbung vorbereiten** setzt den Status auf
   **In Arbeit**. Damit wird nichts gesendet. **Entwurf weiterbearbeiten**
   öffnet den vorhandenen Text an der Schreibposition, ohne den Status zu
   ändern. Zuerst wird der Lebenslaufentwurf berücksichtigt, dann das
   Anschreiben und zuletzt die Nachricht über **Zum E-Mail-Entwurf**.
   Achte bei mehreren Fundorten auf die Kennzeichnung **Entwurf**.
   Eine allein ausgewählte Anlage bleibt unter **Bewerbungen** sichtbar.
   Der Filter **Entwurf** zeigt nur Stellen mit bearbeitbarem Text.
2. Unter **Lebenslauf** kannst du TXT, Markdown, DOCX oder PDF mit Textebene
   importieren. Die Grenze liegt bei 20 MB für die Datei und 2 MB für den Text.
   PDF und DOCX bis 10 MB bleiben auch als Original erhalten. Ergänze
   Kontaktdaten über **Zum Kontakt** und PDF-Dateien über **Anlagen**.
   **Kenntnisse prüfen** öffnet die freiwillige Auswahl für die Suche.
   Nach dem Dateiimport erscheint diese Auswahl einmal automatisch.
   **Zum Anfang** schließt den geöffneten Bereich. Wenn du von einer Stelle
   kommst, führt die Schaltfläche mit ihrem Titel zurück.
3. **Dein Lebenslauftext ist bereits bestätigt.** Die Auswahl erkannter
   Kenntnisse ist freiwillig. Sie ergänzt die gewünschten Kenntnisse für
   die Passung. Stehen unter „Keine Erfahrung mit“ mehrere Listenpunkte,
   bleibt diese Einschränkung beim Abgleich erhalten. Lernziele, fremde
   Aufgaben und widersprüchliche Kenntnisse sind von der Sammelauswahl
   ausgenommen. Das gilt auch beim Ergänzen einer Kenntnis von Hand.
   Bestätigungen aus einem früheren Lebenslauf kannst du hier abwählen.
   Suchwünsche kannst du weiterhin frei eintragen. Prüfe den Zusammenhang
   nach einem Import. Verwende für die Stelle passende Passagen, die Vorlage
   für das Anschreiben, die Checkliste und die Gesprächsfragen.
4. Unter **Zur Prüfung und Ausgabe** siehst du die ausgewählten Unterlagen.
   Wenn du **In der Mappe das Original-PDF statt des Entwurfs verwenden**
   wählst, bleibt ein unfertiger Lebenslaufentwurf gespeichert. Für den
   separaten Export oder das Ausfüllen eines Formulars mit diesem Entwurf
   musst du ihn wieder auswählen und prüfen. Mit **E-Mail später prüfen**
   kannst du die fertigen Unterlagen ohne die Nachricht speichern. Wähle
   das Feld wieder ab, um den E-Mail-Entwurf mit der Mappe zu prüfen.
   Ein Wechsel der Auswahl hebt die bisherige Freigabe auf.
   Prüfe zusätzliche persönliche Angaben einzeln oder ändere den Entwurf.
   Die Anzeige belegt nur Firma, Stellentitel und Ansprechperson.
   Prüfe Dateien, Reihenfolge, Adressat und Inhalt, bevor du die Unterlagen
   für diese Stelle freigibst. Bei Änderungen kann eine neue Freigabe nötig sein.
5. Speichere einzelne Dokumente als PDF, Word oder Text oder erstelle eine
   **Bewerbungsmappe** als PDF. Verschlüsselte PDFs sind ausgeschlossen.
   Digitale Signaturen gelten in der Mappe nicht mehr. Die PDF-Ausgabe
   verwendet Carlito mit erweiterten lateinischen und kyrillischen Zeichen.
   Fehlende Zeichen nennt die App vor der Ausgabe. Verwende die vorgeschlagene
   Dateiendung und prüfe vor dem Ersetzen den Dateinamen.

### Glimmer auf diesem Rechner

Ab 0.4.0 kannst du eine lokale KI wählen. Sie ist freiwillig und für
Menschen mit einem Linux-Rechner und einer starken NVIDIA-Grafikkarte
gedacht. In Versionen bis 0.4.1 reichen Karten mit 24 GB Speicher oder weniger
nicht. Ab 0.5.0 gibt es für Karten mit 24 GB, zum Beispiel eine NVIDIA L4, einen
[eigenen Weg](../tools/glimmer/README.md#einrichten-mit-llamacpp) mit
llama.cpp und DFlash-2 (standardmäßig an, abschaltbar mit `--no-dflash`).
Auf einer NVIDIA L4 hat dieser Dienst alle 40 festen Testanfragen samt
Abbruch und sauberem Beenden bestanden, im Median in 1,75 Sekunden je Antwort
([Messbericht](lokale-kipruefung.md#messung-des-dienstes-und-von-dflash-2-auf-einer-l4-am-31122026)).
Der vLLM-Weg für Blackwell-Karten ist [noch nicht auf einem Gerät geprüft](lokale-kipruefung.md).
Unter Windows und macOS siehst du die Auswahl ebenfalls, der Dienst läuft
dort aber nicht. Schlägt die erste Probe direkt nach dem Start fehl,
versuche es noch einmal.

Die App startet kein Modell. Für Glimmer brauchst du einen
[separat eingerichteten Dienst](../tools/glimmer/README.md) auf deinem Rechner
mit dem Modell `glimmer-local` und einem eigenen lokalen Zugang für JobFINDER.
Das Linux-Paket enthält die Programmdateien des Dienstes im Ordner
`tools/glimmer`. Sie passen zur App im selben Paket. Das Modell und
seine Laufzeit sind in keinem Download enthalten.
Prüfe vor dem Herunterladen des Modells die Grafikkarte mit
`--check-device`. Die Anleitung zeigt, wie du damit
[den passenden Weg findest](../tools/glimmer/README.md#den-passenden-weg-finden).
Nach einem Wechsel des Wegs wählst du erneut **Glimmer testen**.
Lass das Terminal des gestarteten Dienstes während der Sitzung offen.

1. Wähle **Einstellungen** → **KI** → **Glimmer auf diesem Rechner**.
   Gib den lokalen Zugang für JobFINDER ein. Wähle **Glimmer testen**.
   Die Probe enthält weder Stellen noch Lebensläufe. Die Rückmeldung
   nennt die verfügbare Kontextlänge. Bei einem Wechsel des Anbieters
   oder beim Beenden wird der Zugang aus der App entfernt.
2. Öffne eine Stelle und wähle **Stelle lokal analysieren** oder
   **Gespräch lokal vorbereiten**. Glimmer erhält Titel, Firma, Ort
   und Beschreibung. Nur mit dem Häkchen für diesen einen Aufruf
   geht auch der vollständige Lebenslauftext mit Kontaktdaten an den
   lokalen Dienst. Deine Notizen und Anlagen bleiben in der App.
3. Vergleiche die ausgewählten Zitate mit deinen Unterlagen. Eine
   fehlende Fundstelle sagt nichts darüber aus, was du kannst. Die
   Auswertung kann wichtige Textstellen übersehen. Sie ändert weder
   dein Profil noch die berechnete Passung. Nach erfolgreichem Speichern
   öffnet sich der aktualisierte Bericht einmal. Den anderen Bericht
   kannst du eingeklappt lassen. Mit **Stellenanalyse löschen** oder
   **Gesprächsvorbereitung löschen** entfernst du den jeweiligen Bericht
   samt Zitaten. Frühere Sicherungen können ihn weiter enthalten.

**Gespeicherte Antworten** nennen den Anbieter und zeigen, ob der
Lebenslauf Teil der Anfrage war. JobFINDER speichert dafür lokal
Prüfsummen der einbezogenen Texte. Ändert sich einer dieser Texte,
siehst du den Hinweis bei der früheren Antwort und in der Kopie.
Ältere Antworten ohne diese Angaben bleiben als solche erkennbar.
**Stellenanalyse kopieren** und **Gesprächsvorbereitung kopieren** ergänzen
die Art der Auswertung und die aktuell angezeigte Stelle, soweit die
Überschrift keine erkannten Kontaktdaten enthält. Prüfe die Zitate vor dem Weitergeben. Beim Löschen der Antwort
werden auch ihre Prüfsummen entfernt.

**Wenn die Sitzung endet** und weniger als 183 Sekunden übrig sind,
sperrt die App neue Textanfragen. Bei vorzeitigem Dienstende bleibt
eine vollständig geprüfte Antwort erhalten. Eine offene Vorschau kannst
du weiter prüfen und als Entwurf speichern. Bei einem Verbindungsabbruch
bleibt der vorige Bericht erhalten. Starte den Dienst bei Bedarf neu.
Wähle **Glimmer testen** direkt bei der Stelle oder beim Anpassen des
Lebenslaufs. Hat sich der Zugang geändert, ersetze ihn im verdeckten Feld
vor der Probe. Die Probe sendet keine Bewerbungsdaten. **Anpassung schließen**
lässt eine laufende Probe weiterlaufen. Mit **Aufgabe abbrechen** beendest
du die Probe. Für die nächste Anfrage mit Lebenslauf setze das Häkchen
nach der Probe erneut.

Fehlt der Dienst oder ist der Text zu lang, bleibt dein bisheriger
Bericht erhalten. Ist der Lebenslauf zu lang, kannst du die Anzeige
allein auswerten. Du kannst den Entwurf auch von Hand bearbeiten.
Die App wechselt nie automatisch zu OpenAI.

### Lebenslauf mit KI anpassen

1. Öffne eine Stelle mit Anzeigentext. Du kannst den Text auch über
   **Stelle erfassen** selbst einfügen. Lade unter **Lebenslauf** eine
   Datei oder füge deinen Profiltext ein.
2. Wähle bei der Stelle unter **Lebenslauf abgleichen** die Schaltfläche
   **Lebenslauf mit KI anpassen**. Mit [Glimmer](#glimmer-auf-diesem-rechner)
   bestätigst du die lokale Verarbeitung für diesen Vorschlag und wählst
   **Lokal anpassen**. Bleib bis zur Antwort bei dieser Stelle.
   Falls du stattdessen **OpenAI** ausgewählt hast, gibst du deinen eigenen
   Schlüssel für diese Sitzung ein, bestätigst die einmalige Übermittlung an
   **api.openai.com** und wählst **Kostenpflichtig anpassen**. **Aufgabe
   abbrechen** schließt die Verbindung zu OpenAI sofort. Bereits gesendete
   Anfragen können trotzdem Kosten verursachen.
3. Der gewählte Anbieter erhält Titel, Firma, Ort, Anzeigentext und den
   vollständigen Lebenslauftext mit den darin enthaltenen Kontaktdaten.
   Notizen, separate Kontaktfelder, Anlagen, frühere Fassungen und andere
   Stellen gehören nicht zur Anfrage.
4. Vergleiche je Änderung die Stelle in der Anzeige, deine bisherige
   Formulierung und den Vorschlag. Die Beschreibung jedes Auswahlkästchens
   nennt diese drei Texte. **Aus dem Original gekürzt** bedeutet bei
   Glimmer, dass die App „Ich habe“ entfernt und den Satzanfang
   großgeschrieben hat. So vermeidet sie mehrdeutige Formulierungen wie
   „Automatisierte Tests mit Rust“. Auch gewöhnliche Stichpunkte wie
   „Angebote erstellt und Rechnungen geprüft“ kann Glimmer umstellen.
   Versteht die App eine Zeile nicht vollständig, bleibt sie unverändert.
   Bei einem Teilzitat siehst du auch den
   Satz aus der Anzeige. Fehlt im Zitat eine erkannte Verneinung oder ist
   die Fundstelle mehrdeutig, entfällt der Vorschlag. Die App schützt auch
   Zahlen, erkannte Abschlüsse und Berufswünsche. Die Bedeutung kann sie
   falsch verstehen. Wähle nur zutreffende Änderungen.
5. Über **Vorschau bearbeiten** kannst du den Text noch korrigieren.
   Erst **Als Stellenentwurf übernehmen** speichert ihn bei dieser Anzeige.
   Einen vorhandenen Entwurf ersetzt du nur mit zusätzlichem Häkchen.
   Das Original bleibt erhalten. Die Übernahme erteilt keine Freigabe.
   Prüfe zusätzliche Angaben vor der Ausgabe einzeln.

Auch ohne KI zeigt der Vergleich, welche Kenntnisse aus der Anzeige
du selbst nennst. Ein Lernwunsch zählt als Erwähnung. Bei widersprüchlichen
Angaben schlägt die App die betroffene Passage nicht für den Entwurf vor.
**Im Lebenslauf nicht erkannt** sagt nur etwas über den Text aus.
Du kannst einzelne belegte Passagen oder den ganzen Lebenslauf übernehmen
und selbst bearbeiten. Die Einzelanalyse und die Gesprächsvorbereitung
bleiben getrennte optionale Anfragen.

### E-Mail oder Formular

Der **E-Mail-Entwurf** bleibt bei der Stelle gespeichert, auch wenn noch
eine Anlage fehlt. Eine eindeutige Kontaktperson kann die App für die
Anrede vorschlagen. Prüfe Anrede und Empfänger nach jedem Wechsel.
Korrigiere zusätzliche Angaben in Betreff und Nachricht oder bestätige sie
einzeln. Die fertige Datei mit Mappe hat die Endung `.eml`. Die App öffnet
sie nur, wenn sie noch zur freigegebenen [Archivkopie](#aufbewahrte-bewerbungen)
passt. **E-Mail-Entwurf verwerfen** lässt frühere Fassungen bestehen.
Öffnen und Speichern verschicken keine Nachricht.

Nutze die Originalanzeige oder bei passenden Stellen aus Arbeitgeberlisten
die [Browserassistenz](rust-browser.md). Ein selbst eingefügter Link allein
reicht dafür nicht. **Schon „Nur ausfüllen“ kann Daten übertragen.**
Die App vergleicht den Stellentitel vor der ersten Eingabe mit der Überschrift
im Browser. Sie weist auf frühere Bewerbungen auch in anderen
Profilen hin. Bei **Versand prüfen** zuerst im Portal und im Postfach
nachsehen. Eine aufgehobene Sperre kann zu einer doppelten Bewerbung
führen. Hinweise auf auffällige Formulierungen sind keine Garantie dafür,
dass eine Anzeige echt ist.

## Nachfassen und Nachweis erstellen

- Unter **Bewerbungen** findest du Entwürfe, Angebote, Absagen und offene
  Rückmeldungen. Pflege Status, Bewerbungsdatum, Weg, Kontakte und Termine
  an der Stelle. Eine Statuskorrektur kann Datum und Weg in den Verlauf
  verschieben. Sie zieht keine versandte Bewerbung zurück.
- Beim Status **Versand prüfen** siehst du, welches Datum für **Beworben**
  gilt. Vergleiche es mit der Versandbestätigung. Falls es abweicht, wähle
  **Versanddatum bearbeiten** und trage den tatsächlichen Tag ein.
- Weichen Titel, Arbeitgeber oder Ort später ab, nennt die Detailansicht
  zuerst die Angaben **Bei der Bewerbung** und danach die **Aktuelle
  Anzeige**. Ungültige Wiedervorlagedaten sind in beiden Listen mit
  **Wiedervorlage prüfen** gekennzeichnet.
- **Aufgaben und Termine** zeigt auch Aufgaben ohne Datum und Fristen für
  gemerkte oder in Arbeit befindliche Stellen. Die Übersicht ist unabhängig
  von den Listenfiltern. **Erledigt** schließt eine Aufgabe ab. **Auf morgen**
  verschiebt eine fällige oder undatierte Aufgabe. Ein Termin führt zu
  seinem Eintrag. Auf der Suchseite erscheinen fällige Wiedervorlagen und
  die Termine und Fristen der nächsten sieben Tage auch aus anderen Profilen.
  Achte beim Öffnen auf den Profilnamen.
- Wiedervorlagen und Termine lassen sich als Kalenderdatei (`.ics`) speichern.
  Bei einer Bewerbung verwendet die App die damals gespeicherte Anzeige,
  auch wenn Titel oder Firma inzwischen anders lauten. Die Kalenderdateien
  enthalten den vollständigen Link, eine Termindatei außerdem die Kontakte
  der Stelle samt Telefon und E-Mail. Prüfe vor dem Import, wer deinen
  Kalender sehen kann. Die erste Ausgabe speichert eine Kennung für die
  Wiedervorlage. Prüfe früher importierte Wiedervorlagen einmal auf
  doppelte Einträge. Termine behalten ihre Kennungen. Es gibt keine Systembenachrichtigung.
- Unter **Nachweis** wählst du den Monat und öffnest fehlende Angaben direkt
  bei der Bewerbung. Ohne gültiges Datum erscheint sie nur unter **Alle Monate**.
  Die Übersicht als CSV, PDF oder Word zählt bestätigte Bewerbungen.
  Demodaten und unklare Übertragungen zählen nicht. Frage die zuständige
  Stelle, welche Form sie anerkennt.

## Verlauf und Einstellungen

**Verlauf** zeigt die Suchläufe, neue Treffer, das Quellenprotokoll und die
beobachteten Firmen. **Treffer anzeigen** oder **Nur neue Treffer anzeigen**
schränkt die Ansicht auf einen Lauf ein. **Alle Läufe** hebt diese Auswahl
auf. Die Filter deines Profils bleiben für die normale Suche erhalten.

Bleibt der jüngste Suchlauf leer, siehst du den häufigsten erkannten
Ausschlussgrund oder einen Hinweis zu ausgefallenen Quellen. Mit
**Suche anpassen** kehrst du zu deinen Eingaben zurück. Wenn du noch
tippst, bleibt deine Eingabe im Vordergrund. **Suchverlauf ansehen**
führt dich in diesem Fall zum gerade abgeschlossenen Lauf.

**Fehlende Quellen mit aktuellem Profil wiederholen** verwendet deine
heutigen Suchangaben für die früheren Fehlerquellen. Prüfe Titel, Ort und
Empfänger. Hast du die Websuche oder das betreffende Adzuna-Land inzwischen
abgewählt, fragt die App nach deiner Zustimmung. **Einmalig wiederholen** gilt
nur für diesen Lauf. Mit **Nicht wiederholen** kannst du abbrechen.
Die gespeicherte Auswahl bleibt in beiden Fällen unverändert.

### Automatik im Entwicklungsstand nach 0.5.0

1. Speichere unter **Stellen suchen › Gespeicherte Suchen** eine Suche mit Rolle, Ort und Quellen. Prüfe jede Quelle, bevor du sie regelmäßig abfragen lässt.
2. Öffne **Einstellungen › Automatik**. Setze ein Häkchen neben die gewünschte Suche. Sie beginnt sofort und läuft danach alle 24 Stunden. Du kannst 6 oder 12 Stunden und einen anderen Mindestwert wählen. Wiederhole das bei Bedarf in weiteren Profilen. Das Umbenennen, Aktualisieren oder Löschen einer Suche beendet ihre Freigabe.
3. Aktiviere bei Bedarf **Nach dem Schließen im Hintergrund weiterarbeiten**. Öffne JobFINDER wie gewohnt, um die Laufzeit zu ändern oder den Hintergrundbetrieb auszuschalten. Unter Windows kannst du zusätzlich den Start bei der Anmeldung aktivieren. Vor einem Umzug des Programms beide Optionen abschalten. Der Rechner muss eingeschaltet und dein Benutzer angemeldet sein.
4. Über **Heute** siehst du die Zahl der geprüften Anzeigen und der neuen Stellen im aktuellen Profil. Die Auswahl zeigt bis zu fünf passende offene Treffer aus den letzten Läufen. Merken oder Ignorieren macht Platz für weitere Vorschläge. Der Verlauf enthält auch Treffer unter der Hinweisschwelle.
5. Mit **Bewerbung vorbereiten** entstehen aus der Anzeige und dem hinterlegten Lebenslauf zwei lokale Entwürfe. Prüfe den Brief und den Lebenslauf bei der Stelle. Vorhandene Texte bleiben erhalten. Die App versendet keine Bewerbung.

**Lernen** ist je Profil abschaltbar. Merken und Ignorieren wirken auf ähnliche Titel und Arbeitgeber mit höchstens zehn Punkten. Ein ausgeschlossener Arbeitgeber, eine abgelaufene Anzeige oder eine bereits zu schwache Bewertung lässt sich dadurch nicht aufwerten.

**Posteingang** liest alle fünf Minuten einen selbst gewählten Ordner mit lokal synchronisierten EML-Dateien einschließlich Unterordnern bis zur vierten Ebene. Wähle einen eigenen Bewerbungsordner. Die App liest Betreff und Nachrichtentext für die Einordnung. Sie speichert bis zu 100 Hinweise samt möglichen Zuordnungen und Jobalarm-Links. Prüfe Vorschläge im Mailprogramm. Absender lassen sich fälschen und Links können persönliche Kennungen enthalten. Ein Klick auf einen Suchhinweis speichert die Stelle lokal. Das Trennen löscht die Hinweise und die Liste erkannter Nachrichten. Bereits übernommene Stellen bleiben erhalten.

**Systemhinweise** melden neue passende Stellen, Einladungen, heute fällige Aufgaben und anhaltende Quellenfehler ohne persönliche Angaben. Linux benötigt dafür `notify-send`. Ausgefallene Quellen werden nach fünf und weiteren 30 Minuten erneut versucht. Ein erfolgreicher Abruf mit null Treffern gilt als Erfolg.

**Datenschutz** · Die Datei `automation.json` im persönlichen Datenordner enthält Freigaben, Ordnerpfad, Zeitpunkte und lokale Hinweise. Schütze sie wie die Datenbank. Die Datenbanksicherung enthält diese Datei nicht. Nach einer Wiederherstellung musst du Suchaufträge und Mailordner neu freigeben. Vor dem Kopieren des kompletten Datenordners den Hintergrundbetrieb abschalten.

### Einzelne Suche bei geöffnetem Fenster

Die **Geplante Suche** ist anfangs aus. Sie läuft alle 6, 12 oder 24 Stunden
nur in der geöffneten App mit dem gewählten Profil. Eine verpasste Suche wird
höchstens einmal nachgeholt. Nach Änderungen an Rolle oder Ort wartet
eine fällige Suche drei Sekunden oder bis du die Seite verlässt. Das gilt
auch für die Ortsauswahl in der Trefferliste. Fehlen Suchbegriff oder Quellen,
beginnt nach dem Ergänzen bei einer überfälligen Suche ein neuer Zeitraum.
Die Auswahl unter **Hinweis bei** bleibt beim Aus- und Wiedereinschalten
erhalten. Für einen Hinweis zählt die Mindestpassung beim Start des Laufs.
Ein Wechsel der Suche oder der Mindestpassung entfernt einen bereits
erhaltenen Hinweis auch nach einem Neustart nicht. **Neue Stellen ansehen**
öffnet alle neuen Treffer des damaligen Laufs. Bei älteren Hinweisen ohne
gespeicherte Mindestpassung siehst du die Anzahl ohne Prozentangabe.
Eine Bewerbung startet nie automatisch.

Eine eigene lokale SearXNG-Adresse mit JSON-Unterstützung gilt für die Sitzung.
Die Firmenrecherche gibt den Firmennamen an die Suche weiter. Die Wahl der
[örtlichen KI](#glimmer-auf-diesem-rechner) ist davon unabhängig. Die optionale
**OpenAI**-Einzelanalyse sendet die Anzeige und nur mit deiner Zustimmung den
vollständigen Lebenslauftext. Dabei können Kosten entstehen. Die Antwort
bleibt bei der Stelle, der Schlüssel gilt bis zum Beenden.
**Nach neuer Version suchen** fragt auf Klick bei GitHub nach und lädt
kein Programm herunter.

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

**Diese Angaben speichert die App beim Tippen von selbst:** Entwurf,
Anschreiben, E-Mail, Notizen, Aufgaben, Kontakte und Termine, Angaben zur
Bewerbung, deine Kontaktdaten sowie Suche und Filter. Sie wartet eine halbe
Sekunde nach der letzten Taste. Schreibst du ohne Pause weiter, speichert sie
spätestens nach zwei Sekunden. Sofort speichert sie, wenn du etwas anklickst,
das Feld, die Stelle, die Seite oder das Profil wechselst, zu einem anderen
Fenster gehst oder die App schließt. Auch vor einem Export, einer Sicherung,
einer Suche und einer KI-Anfrage ist dieser Text gespeichert.

Wenn die App oder der Rechner abstürzt oder du die App gewaltsam beendest,
etwa im Task-Manager, können bis zu zwei Sekunden deiner Eingabe fehlen.
Klappt das Speichern nicht, siehst du eine Meldung mit **Erneut speichern**.
Dein Text bleibt so lange in der App.

**Formulare und Vorschauen speichert die App erst, wenn du sie übernimmst.**
Das gilt zum Beispiel für eine eigene Stelle, eingefügten Lebenslauftext und
Links aus Jobalarmen. Vorher gehen sie beim Schließen verloren. Die App warnt
dich davor.

Unter **Einstellungen** kannst du mit **Sicherung aller Profile erstellen**
eine private Kopie anlegen. Sie enthält auch begonnene Entwürfe,
Anschreiben und E-Mails, die du in der App bearbeitest. Zugangsschlüssel
und noch nicht übernommene Importvorschauen bleiben ausgenommen.
**Die Datei ist unverschlüsselt.** Bewahre sie geschützt auf.
**Sicherung wiederherstellen** zeigt beide Arbeitsbereiche zum Vergleich.
Die App übernimmt die geprüfte Kopie aus der Vorschau. Hat sich die
ausgewählte Datei inzwischen geändert, wähle sie erneut aus. Vor dem
Ersetzen vergleicht die App den lokalen Stand erneut und sichert ihn.
Versandsperren werden dabei nur ergänzt, nie entfernt. Tausche die
Datei nicht von Hand als `workspace.sqlite3` aus. Sonst können neuere
Sperren verloren gehen. Vor Änderungen am Datenbankformat
entsteht automatisch eine Sicherung.

**Wenn ein Profil nicht lesbar ist.** Beim Start kannst du ein anderes
Profil öffnen oder eine Sicherung prüfen. Das Öffnen eines anderen Profils
ändert den defekten Eintrag nicht. Vor einer manuellen Sicherung und vor
dem Löschen eines Profils prüft die App die Kopie auf lesbare Profile,
Stellen und Suchläufe. Scheitert die Prüfung, wird kein Profil gelöscht.
Behalte den Datenordner und frühere Sicherungen. Eine bestätigte
Wiederherstellung aus einer lesbaren Sicherung ersetzt alle Profile.
Sie legt den bisherigen Stand als Rettungskopie im Unterordner
`backups` ab. Darin können weiterhin beschädigte Einträge stecken.
Auch nach einem Neustart warten geplante Suchen auf deine
Profilwahl. Sobald du ein Profil öffnest, können fällige Suchen starten.

**Wenn die Datenbank nicht lesbar ist.** Schließe JobFINDER, kopiere den
gesamten oben genannten Datenordner samt Unterordnern an einen sicheren,
privaten Ort und hole fachkundige Hilfe zur Wiederherstellung. Lass die
Originaldateien unverändert. Auch eine beschädigte Datenbank kann noch
Einträge und Versandsperren enthalten, die in älteren Sicherungen fehlen.

### Wechsel auf 0.5.0

**Von 0.4.0 oder 0.4.1.** Schließe die App, kopiere den gesamten [Datenordner](#daten-und-wechsel)
an einen sicheren, privaten Ort und entpacke 0.5.0 in einen neuen Ordner.
Das Datenformat ist dasselbe. Es entsteht **keine** automatische Sicherung,
und du kannst weiterhin zu 0.4.1 oder 0.4.0 zurück. Alle Profile, Stellen,
Notizen, Entwürfe, Anlagen, Termine und gespeicherten Suchen bleiben erhalten.
Wenn du Glimmer unter Linux nutzt und zwischen vLLM und llama.cpp wechselst,
wähle einmal erneut **Glimmer testen**.

**Von 0.2.0, 0.1.x oder dem Entwurf 0.3.0.** Es gilt alles aus dem Abschnitt
[Wechsel auf 0.4.0](#wechsel-auf-040) auch für 0.5.0.

### Wechsel auf 0.4.1

**Von 0.4.0.** Schließe die App, kopiere den gesamten [Datenordner](#daten-und-wechsel)
an einen sicheren, privaten Ort und entpacke 0.4.1 in einen neuen Ordner.
Das Datenformat ist dasselbe. Es entsteht **keine** automatische Sicherung,
und du kannst weiterhin zu 0.4.0 zurück. Für dieselbe Angabe im Lebenslauf
kann die App anders entscheiden als bisher, zum Beispiel „nur erwähnt“
statt „eigene Kenntnis“. Dann fragt sie im Anschreiben nach.

**Von 0.2.0, 0.1.x oder dem Entwurf 0.3.0.** Es gilt alles aus dem folgenden
Abschnitt auch für 0.4.1.

### Wechsel auf 0.4.0

**Lege vor dem ersten Start selbst eine Sicherung an.**

1. Schließe die bisherige App.
2. Kopiere den gesamten Datenordner, der [oben](#daten-und-wechsel) genannt
   ist, samt Unterordnern an einen sicheren, privaten Ort. Alternativ wählst
   du vor dem Schließen **Einstellungen** → **Sicherung aller Profile erstellen**.
3. Entpacke 0.4.0 in einen neuen Ordner und starte es. Deine Daten liegen
   getrennt vom Programm. Die App findet sie von selbst.

| Bisherige Version | Was beim ersten Start geschieht |
| --- | --- |
| 0.1.x oder 0.2.0 | Die App legt im Unterordner `backups` eine Sicherung an. Ihr Name endet auf `vor-schema-4.sqlite3`. Danach stellt sie das Datenformat um. Gelingt die Sicherung nicht, bleibt der alte Stand unverändert. |
| Entwurf 0.3.0 | Das Datenformat ist dasselbe. Es entsteht **keine** automatische Sicherung. |

In beiden Fällen bleiben Profile, Stellen, Entwürfe, Anlagen und gespeicherte
Suchen erhalten. Die App berechnet die Passung der gespeicherten Stellen neu.
Einzelne Werte können sich dadurch ändern.

**Zurück zur alten Version.** 0.2.0 und 0.1.x öffnen den umgestellten
Arbeitsbereich nicht mehr. Dafür brauchst du deine eigene Kopie des
Datenordners. Spätere Änderungen fehlen darin. Der Entwurf 0.3.0 öffnet die Daten
noch. Er verliert aber beim Speichern die Angabe, von welcher KI eine
gespeicherte Antwort stammt und ob sie noch zum aktuellen Text passt.

### Dateien und Rechte

Unter Linux und macOS legt die App neue Datenordner, Sicherungen, temporäre
Browserprofile und ausgegebene Unterlagen nur für das eigene Benutzerkonto an.
Vorhandene Ordner und Quelldateien behalten ihre Rechte. Bei einem geteilten
Rechner die Zugriffsrechte älterer Bestände separat prüfen. Datenbank,
Sperrdatei und Datenbankjournale lassen sich im Arbeitsbereich nicht als
Ziel einer Ausgabe wählen.

**Automatische Sicherungen** liegen im Ordner `backups` und werden nicht
aufgeräumt. Sie enthalten auch Daten, die später in der App gelöscht wurden.
Wer Daten vollständig entfernen will, muss diese Dateien ebenfalls löschen.

**Tabellen für Excel** enthalten je nach Auswahl alle Stellen oder nur
Bewerbungen samt Merkliste und Stellen mit dem Status „In Arbeit“. In der
CSV-Datei stehen auch Notizen, Bewerbungsstatus und nächste Aufgabe. Der
Bewerbungsexport bündelt mehrere Fundorte derselben Stelle und verwendet für
eine Bewerbung die damalige Anzeige. Zwei getrennte Bewerbungen bleiben zwei
Zeilen. Der vollständige Stellenexport enthält weiterhin alle Fundorte.
Eigene Tabellen lassen sich mit Spaltenzuordnung und Vorschau importieren.
Zeilen mit mehr Werten als Spalten werden mit ihrer Zeilennummer angezeigt
und ausgelassen. Vorhandene Stellen ändert der Import nicht. Mit
**Weitere Hinweise** und **Vorherige Hinweise** blätterst du durch die
Probleme. Erst **Zeilen übernehmen** speichert die in der Vorschau angekündigten Zeilen.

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
eine Sicherung, die das Profil noch enthält. Hat ein verbleibendes Profil
einen Zeitplan, warten die Suchen bis zur nächsten Profilwahl. Die
formularbezogenen Versandsperren bleiben erhalten. Exportierte Dokumente
und von Dritten empfangene Daten müssen separat behandelt werden.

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
