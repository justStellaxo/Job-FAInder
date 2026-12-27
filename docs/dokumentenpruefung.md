# Bewerbungsmappe und E-Mail prüfen

## Stand 0.3.0 vom 27.12.2026

Mit [Quellstand `1f89100`](https://github.com/justStellaxo/Job-FAInder/commit/1f89100)
bestand `external_documents` unter Linux und
[unter Windows](https://github.com/justStellaxo/Job-FAInder/actions/runs/52174646944/job/161337640919).
Die [Gegenprüfung](../packaging/check_documents.py) verglich alle vier
Seiten der PDF-Mappe mit den einzelnen Vorlagen bei 96 dpi und den einzigen
Anhang der Nachricht mit dieser Mappe. Beides stimmte überein. Aus dem
erfundenen Jobalarm las die Linux-App genau die beiden vorgesehenen Stellen.

Thunderbird 162.0 öffnete den Entwurf auf beiden Systemen offline.
Empfänger, Betreff, vollständiger Text und Name der Anlage stimmten.
Beide Testprofile hatten keinen Postausgangsserver. Die zusätzliche
Prüfung des öffentlichen Windows-Archivs im Mailtest bezog sich auf
0.1.2. Das [neue Windows-Paket](https://github.com/justStellaxo/Job-FAInder/actions/runs/52174632261/job/161340035270)
wurde separat geprüft. Auf dem Testrechner fehlten Outlook und Windows Mail.

### November mit 45 Bewerbungen

Im entpackten Linux-Paket wurden aus 48 erfundenen Einträgen über die
Dateiauswahl von GTK eine CSV-Tabelle, eine PDF- und eine Word-Datei
gespeichert. Die Testdaten entsprechen dem unten beschriebenen Versuch
mit 0.2.0. Die 45 Datenzeilen der Tabelle stimmten in allen zehn Spalten.
In beiden Dokumenten standen bei jeder Bewerbung Datum, ursprünglicher
Titel, Arbeitgeber, Ort, Weg, Fundort, Ergebnis, Quelle und ursprüngliche
Adresse zusammen auf einer Seite.

Die Word-Datei verwendete 45 Gruppen zu je acht Absätzen. Die ersten
sieben Absätze jeder Gruppe blieben mit dem jeweils folgenden verbunden.
LibreOffice Writer 26.2.7.3 öffnete sie ohne Netzwerkverbindung. Der
Ausdruck und die PDF-Datei aus JobFINDER hatten je zehn Seiten. Ein
eigener Vergleich prüfte die Angaben und Abstände in beiden Ausgaben.
Die Datenbank enthielt weiter 48 Einträge und keinen Versandversuch.
Die Ansicht in Microsoft Word selbst bleibt ungeprüft.

## Stand 0.2.0 vom 27.12.2026

Der Test `external_documents` mit [Quellstand `2beacd9`](https://github.com/justStellaxo/Job-FAInder/commit/2beacd9)
bestand unter Linux. Ein unabhängiger Vergleich mit PyMuPDF 2.3 bestätigte
die Reihenfolge und das Bild aller vier Seiten der Bewerbungsmappe. Die
Maildatei enthielt genau diese Mappe und den vollständigen Entwurf.
Der Jobalarm lieferte die beiden erwarteten Stellen. Alle Angaben waren
erfunden. Es wurde keine Nachricht verschickt.

In Thunderbird 162.0 öffnete sich der Entwurf sowohl unter Linux als auch
im [Windows-Test](https://github.com/justStellaxo/Job-FAInder/actions/runs/52110364533/job/161131719446)
mit dem Export aus `2beacd9` zum Bearbeiten. Der [Fenstervergleich](../packaging/windows/thunderbird.py)
prüfte den Offlinemodus, die Empfängeradresse, den vollständigen Betreff,
den Text und den Namen der einzigen Anlage. Die beiden Fensterbilder
zeigten die Umlaute in Köln, Düsseldorf und Müller sowie die
`Bewerbung_Mueller.pdf` mit 29,7 kB.

Unter Linux diente dafür die deutsche Mozilla-Version in einer vom Netzwerk
getrennten Umgebung mit einem Wegwerfprofil. Beide Testprofile hatten
keinen Postausgangsserver. Die zusätzliche Prüfung des öffentlichen ZIP
unter Windows betraf weiterhin JobFINDER 0.1.2. Auf dem Windows-Testrechner
waren weder Outlook noch die frühere Mail-App installiert.

### Monatliche Übersicht aus dem Linux-Paket

Auf Ubuntu 26.04.1 öffneten alle drei Speicheraktionen den GTK-Dateidialog
des Programmfensters. Im Testprofil standen 48 erfundene Einträge. Der
November enthielt 45 Bewerbungen. Ein Demoeintrag, eine ungeklärte
Übergabe und eine Bewerbung aus dem Oktober gehörten nicht dazu.

- **CSV** Alle 45 Datenzeilen und zehn Spalten stimmten. Die Tabelle
  enthielt die ursprünglichen Stellentitel, den Arbeitgeber und Berlin als
  Arbeitsort, auch wenn die aktuelle Anzeige eine andere Firma und Dresden
  nannte. Der im Profil ergänzte Fundort „Betriebsmesse“ blieb erhalten.
- **PDF** PyMuPDF las alle 45 Titel und die 45 zugehörigen Originallinks
  aus den zehn Seiten. Zu jeder Überschrift standen Arbeitgeber und
  Link auf derselben Seite. Der Abstand zum eigenen Arbeitgeber war
  kleiner als der zur vorigen Bewerbung.
- **Word** Die Datei enthielt je Bewerbung acht zusammenhängende Absätze.
  Der letzte Absatz war von der nächsten Bewerbung getrennt. LibreOffice
  Writer 26.2.7.3 öffnete die Datei ohne Netzverbindung. Der Ausdruck
  ergab zehn Seiten. Alle 45 Titel, Arbeitgeber und Links blieben
  zusammen. Die Seitenzahl kann mit dem Textprogramm oder der Schrift
  wechseln. Die Ansicht in Microsoft Word selbst steht noch aus.

Die vier ergänzenden [Prüfungen im Quellcode](../native/ui/report.rs)
decken auch einen Eintrag mit 1.200 Wörtern im Fundort und wörtliche
Sternchen in Bezeichnungen und Links ab. Die Datenbank enthielt nach den
drei Exporten weiterhin alle 48 Einträge und keinen Versandversuch.

## Frühere Prüfungen

Am 26.12.2026 unter Linux mit fiktiven Daten geprüft. Der Test verwendet die Import- und
Exportfunktionen der Rust-App direkt. Der anschließende Sichttest lief in Thunderbird.

| Prüfung | Beobachtung |
| --- | --- |
| Externe Anlage | PyMuPDF 2.3 erzeugte ein zweitseitiges Musterzeugnis mit komprimierten PDF-Objekten. Die erste Seite enthält Text und einen Rahmen, die zweite ein eingebettetes Bild im Querformat. |
| Bewerbungsmappe | Alle vier Seiten bei 96 dpi angesehen. Anschreiben, Lebenslauf und beide Zeugnisseiten stehen in dieser Reihenfolge und sind pixelgleich mit den Einzeldokumenten. Der Zeugnistext ist weiterhin auslesbar. |
| Entwurf | Pythons `email`-Modul las Empfänger, mehrzeiligen codierten Betreff, Nachricht mit Umlauten und die Kennzeichnung `X-Unsent: 1` korrekt. Die einzige Anlage ist bytegleich mit der exportierten PDF-Mappe. |
| Thunderbird 162.0 | Die deutsche Linux-Version öffnete `Bewerbung.eml` im Fenster „Verfassen“. Nach dem Laden waren `team@example.org`, der vollständige Betreff, alle Textabsätze und ein Anhang `Bewerbung_Mueller.pdf` (11,3 kB) sichtbar. Getrenntes Offline-Testprofil unter Xvfb ohne SMTP-Server. Kein Versand ausgelöst. |
| Jobalarm | Aus der künstlichen mehrteiligen Mail blieben zwei Stellen mit unterschiedlichen Adressen hinter `#` erhalten. Absenderdomain und Datum stimmen. Der Abmeldelink und ein Link in einer angehängten HTML-Datei wurden ausgelassen. |
| Thunderbird unter Windows | Im [Windows-Test](https://github.com/justStellaxo/Job-FAInder/actions/runs/52031909346) öffnete Thunderbird 162.0 die Datei im Verfassen-Fenster. Der Empfänger, der Betreff, der Text und die einzige PDF-Anlage stimmten beim automatischen Vergleich und bei der Sichtprüfung. Auch der Wechsel zur Trefferliste in JobFINDER gelang per UI Automation. |

Beim [erneuten Windows-Test am 27.12.](https://github.com/justStellaxo/Job-FAInder/actions/runs/52038435673)
wurden die Unterlagen mit dem Rust-Export aus `8fc91ae` erstellt. Thunderbird
162.0 zeigte Empfänger, Betreff mit Umlauten, alle Absätze und die einzige
PDF-Anlage im Verfassen-Fenster. Der automatische Abgleich und die Sichtprüfung
bestanden. Das zusätzlich geprüfte öffentliche JobFINDER-ZIP war Version 0.1.0.

Die [Wiederholung mit dem Export aus `a3b6192`](https://github.com/justStellaxo/Job-FAInder/actions/runs/52041195227)
bestand ebenfalls. Die Sichtprüfung bestätigte erneut das Verfassen-Fenster
mit der richtigen Adresse, dem vollständigen Betreff, den Absätzen und der
einzigen PDF-Datei (11,3 kB). Es wurde keine Nachricht versendet.

Am 27.12.2026 bestätigte der [Windows-Test mit dem Export aus 0.1.2](https://github.com/justStellaxo/Job-FAInder/actions/runs/52062952577/job/160980019469)
in Thunderbird 162.0 erneut Empfänger, Betreff, Nachricht und eine PDF-Datei
im Offline-Entwurf. Das Fensterbild zeigt die Umlaute in Köln, Düsseldorf
und Müller sowie genau einen Anhang `Bewerbung_Mueller.pdf` mit 29,7 kB.
Die zusätzliche lokale Prüfung verglich die angehängte PDF-Datei mit der
erzeugten Mappe. Es wurde keine Nachricht verschickt.

Auf dem Windows-Testsystem waren weder klassisches noch neues Outlook noch
die frühere Mail-App installiert. Der [Import von Jobalarmen](jobalarmpruefung.md)
wurde separat mit anonymisierten Originalnachrichten geprüft.
Das Musterzeugnis enthält keine Formularfelder
oder digitalen Signaturen.

## Monatsnachweis und Kalender

Am 27.12.2026 lief das entpackte [Linux-Paket 0.1.1](rust-abnahme.md#011-als-entwurf)
unter Ubuntu 26.04 in einer eigenen X11-Sitzung ohne Internetzugang.
Die Offline-Demo lieferte drei Stellen. Im temporären Profil erhielt
die erste eine Bewerbung im Dezember, die zweite ein Gespräch nach einer
Bewerbung im November und die dritte den Status „Versand prüfen“.
Alle drei enthielten außerdem eine fiktive private Notiz.

Über „Nachweis“ und den GTK-Dateidialog wurden für jeden Zeitraum
eine CSV-, eine PDF- und eine DOCX-Datei gespeichert.

| Auswahl | Enthaltene Bewerbungen | Ergebnis |
| --- | --- | --- |
| November 2026 | Data Analyst vom 18.11.2026 | Gespräch |
| Dezember 2026 | Rust Developer vom 22.12.2026 | Noch keine Antwort |
| Alle Monate | beide in zeitlicher Reihenfolge | beide Ergebnisse |

Die neun Dateien enthielten weder die ungeklärte Bewerbung noch die
Notizen. In jeder CSV stimmten die acht Spalten mit den erwarteten Werten
überein. LibreOffice Writer 26.2.7.3 öffnete die drei DOCX-Dateien und
exportierte sie jeweils als einseitige PDF. Nach Vereinheitlichen von
Leerraum und Aufzählungszeichen stimmte der Text der Writer-Ausgabe,
der App-PDF und des mit `python-docx` 1.2.0 gelesenen Word-Dokuments
überein. Für die PDF-Texte kam PyMuPDF 2.3 zum Einsatz. Microsoft Word
selbst wurde hier nicht verwendet.

Aus der Detailansicht wurden außerdem drei ICS-Dateien gespeichert.
`icalendar` 6.3.1 las jeweils genau einen Eintrag. Alle drei hatten
verschiedene Kennungen und keine Einladungsempfänger.

| Eintrag | Eingelesener Beginn | Prüfung |
| --- | --- | --- |
| Wiedervorlage | 31.12.2026, ganztägig | Datum und Status ohne private Notiz |
| Gespräch im Winter | 30.12.2026 um 10:30 Uhr, UTC+1 | eine Stunde, Kontakt und Ort mit Umlauten, Komma und Semikolon |
| Gespräch im Sommer | 07.07.2027 um 14:45 Uhr, UTC+2 | eine Stunde, Kontakt und Ort |

Auf der Startseite erschien der Dezembertermin innerhalb der nächsten
sieben Tage. Der Julitermin lag außerhalb dieses Zeitraums und blieb
ausgeblendet. Es wurde kein Kalenderkonto verbunden.

## Jobalarm von PeelJobs

Die unveränderte [Django-Vorlage von PeelJobs](https://github.com/MicroPyramid/opensource-job-portal/blob/master/backend/templates/email/job_alert.html)
wurde mit zwei fiktiven Anzeigen gerendert und als mehrteilige E-Mail lokal gespeichert.
Die Vorlage verlinkt außer den Stellentiteln unter anderem Firmen, Orte und Kenntnisse.
Die Version 0.1.0 zeigte zwölf Vorschläge. Seit 0.1.1 vergleicht der Import die Adressen
der Titel mit den Bewerbungslinks im selben PeelJobs-Abschnitt. Der [lokale
Dateitest](lokale-abnahme.md) fand danach genau zwei Stellen. Der reguläre
Regressionstest prüft außerdem die Titel und einen unabhängigen Link eines
anderen Anbieters. Kein Link wurde geöffnet, keine Nachricht verschickt.

## Prüfung wiederholen

Der optionale Test benötigt Python 3 mit PyMuPDF. Die App selbst braucht PyMuPDF nicht.
Im Projektordner unter Linux mit einer eigenen Python-Umgebung ausführen.

```sh
python3 -m venv target/document-check
. target/document-check/bin/activate
python3 -m pip install PyMuPDF==2.3
JOBFINDER_KEEP_DOCUMENTS=1 cargo test --locked documents::tests::external_documents -- --ignored --exact --nocapture
```

Der [Prüfhelfer](../packaging/check_documents.py) erzeugt die Testanlage und den Jobalarm
und vergleicht nach dem Export die Dokumente. Ohne `JOBFINDER_KEEP_DOCUMENTS` löscht der Test
das temporäre Verzeichnis automatisch. Mit der Variable gibt der Test den Ordner aus.
Für die Sichtprüfung dort `Seite-1.png` bis `Seite-4.png` ansehen und `Bewerbung.eml`
im Offline-Testprofil des Mailprogramms öffnen. Empfänger, Betreff, Text und Anhang mit der
Tabelle vergleichen. Das Fenster schließen, ohne „Senden“ oder „Später senden“ auszuwählen.

Der reguläre Test `cargo test --locked mail::tests` benötigt keine Python-Umgebung.
Er prüft zusätzlich Base64, ältere Zeichensätze, doppelte Links und beschädigte Eingaben.

## Thunderbird auf dem Windows-Runner

Der [CI-Test](../packaging/windows/thunderbird.py) läuft nur auf einem frischen
Windows-Runner von GitHub. Nach `cargo test --locked` braucht er Python 3.12,
7-Zip im Suchpfad und `RUNNER_ENVIRONMENT` aus dem GitHub-Kontext `runner.environment`.

```powershell
python -m pip install PyMuPDF==2.3
python packaging/windows/thunderbird.py
```

Der Test erzeugt die Musterbewerbung mit dem Rust-Export. Er lädt die deutsche
Windows-Ausgabe von Thunderbird 162.0 und vergleicht sie vor dem Entpacken mit
dem fest hinterlegten SHA-512-Wert aus [Mozillas Prüfsummenliste](https://download-installer.cdn.mozilla.net/pub/thunderbird/releases/162.0/SHA512SUMS).
7-Zip entpackt die Programmdateien im temporären Verzeichnis. Es erfolgt keine Installation.

Thunderbird öffnet den Entwurf offline und ohne sichtbaren Desktop. Im temporären
Profil stehen eine fiktive Absenderidentität und ein lokaler Posteingang ohne
Abruf. Es gibt weder Zugangsdaten noch einen SMTP-Server. Mozillas Testschnittstelle
Marionette ist über die lokale Loopback-Adresse mit dem Testprozess verbunden.
Der Test prüft das Profil, den Offlinezustand und im Verfassen-Fenster den
Empfänger, den vollständigen Betreff, den Nachrichtentext und den Namen der
einzigen Anlage. Er speichert ausschließlich dieses Fenster als
`target/thunderbird.png` und schließt Thunderbird ohne Versand.

Die Fensterprüfung lief lokal mit Linux-Thunderbird 162.0 und dem Rust-Testexport
erfolgreich. Die Prüfsumme und das Entpacken der Windows-Ausgabe wurden unter Linux
geprüft. Für den Windows-Nachweis zählt der jeweilige CI-Lauf mit seinem Fensterbild.

## Windows-Prüfung mit dem lokalen Entwurf

Der [Windows-Prüfhelfer](../packaging/windows/check_mail.py) erzeugt bei jedem Lauf einen neuen
Entwurf mit dem Rust-Test. Er akzeptiert keine vorhandene Maildatei. Ohne `--thunderbird`
startet er kein Mailprogramm. Unter Linux wurden die Dateiprüfung, die manuelle Variante
mit Eingabe im Terminal und die Bereinigung mit einem kompilierten Testprogramm ausgeführt.
Der Windows-Aufruf von Thunderbird wurde nur mit einem simulierten Programmstart geprüft.

### Vorbereitung

Ein separates Windows-Testsystem mit dem Projektquelltext, eingerichteter Rust-Toolchain
und Python 3.11 oder neuer verwenden. Für die einmalige Vorbereitung in PowerShell im
Projektordner die Rust-Abhängigkeiten und [PyMuPDF 2.3 von PyPI](https://pypi.org/project/pymupdf/2.3/)
laden. Die Python-Umgebung bleibt im Build-Ordner.

```powershell
cargo fetch --locked
py -3 -m venv target\document-check
$python = ".\target\document-check\Scripts\python.exe"
& $python -m pip install PyMuPDF==2.3
```

Danach offline arbeiten. Der folgende Aufruf prüft die Dateien und räumt den Testordner
wieder auf. Der Helfer nutzt Cargo im Offline-Modus. Mit `--test-binary` kann alternativ
die selbst kompilierte Rust-Testdatei aus diesem Projekt angegeben werden.

```powershell
& $python packaging\windows\check_mail.py --check-only
```

### Thunderbird

Den Pfad bei abweichendem Installationsort anpassen.

```powershell
& $python packaging\windows\check_mail.py --thunderbird "C:\Program Files\Mozilla Thunderbird\thunderbird.exe"
```

Der Helfer startet Thunderbird offline in einem leeren temporären Profil mit
`-no-remote`. Keine Anmeldung durchführen, kein Konto anlegen und keine Änderung
der Standardprogramme bestätigen. Falls sich ein Einrichtungsdialog nicht überspringen
lässt, „durch Kontoeinrichtung blockiert“ protokollieren. Sonst die Prüfliste unten
durchgehen. Alle Fenster des Testprofils schließen, damit der Helfer die Dateien
einschließlich des Profils entfernen kann.

### Klassisches Outlook, neues Outlook und Windows-Mail

Nur in einer isolierten Testumgebung ohne private Postfächer prüfen. Den folgenden
Aufruf für jedes vorhandene Programm wiederholen. Er zeigt den Pfad zur erzeugten
`Bewerbung.eml` und wartet auf Eingabe.

```powershell
& $python packaging\windows\check_mail.py
```

1. Den ausgegebenen Ordner im Explorer öffnen. Die Datei `Bewerbung.eml` mit der rechten
   Maustaste anklicken und „Öffnen mit“ wählen. Nur für diesen Öffnungsvorgang entscheiden.
2. Je Lauf genau ein Programm wählen. Beim klassischen Outlook auf den Zusatz „klassisch“
   achten. Beim [neuen Outlook](https://support.microsoft.com/de-de/outlook/mail/open-eml-msg-and-oft-files-in-new-outlook-and-outlook-on-the-web)
   den Eintrag „Outlook (neu)“ wählen. Die Datei lokal öffnen. Keine Nachrichten importieren
   oder ins Web ziehen. Anmelde- und Einrichtungsdialoge abbrechen.
3. Windows-Mail nur prüfen, falls noch vorhanden. [Microsoft hat den Support eingestellt](https://support.microsoft.com/de-de/outlook/outlook-for-windows-the-future-of-mail-calendar-and-people-on-windows-11).
   Eine Weiterleitung zum neuen Outlook gesondert vermerken.
4. Nach der Prüfung das Fenster schließen, Änderungen verwerfen und erst danach im
   Terminal Enter drücken. Dann entfernt der Helfer die temporären Dateien.

### Prüfliste je Programm

- Windows- und Programmversion sowie das tatsächlich geöffnete Programm festhalten.
- Öffnet sich direkt ein bearbeitbarer Entwurf? Ein reines Lesefenster gesondert vermerken.
- Ist `team@example.org` der einzige Empfänger? Sind CC und BCC leer?
- Lautet der Betreff „Bewerbung für die Prüftechnik in Köln und Düsseldorf – Lea Müller“?
- Sind „Guten Tag,“, „anbei meine Unterlagen.“ und „Viele Grüße“ mit „Lea Müller“ auf der
  nächsten Zeile korrekt dargestellt?
- Gibt es genau eine Anlage `Bewerbung_Mueller.pdf`? In der lokalen Vorschau die vier
  Seiten mit den PNG-Dateien im Testordner vergleichen.
- **Kein Versand.** Weder „Senden“ noch „Später senden“ wählen. Fehlende Programme,
  Kontozwang und nicht verfügbare Vorschau ausdrücklich als ungeprüft festhalten.

## Mehrsprachige Namen · 27.12.2026

Unter Linux haben wir mit `external_documents` einen Lebenslauf mit Łukasz,
Şahin und Олена als PDF erstellt und zusammen mit dem Anschreiben und
einer extern erzeugten Anlage in einen lokalen Mailentwurf übernommen.
PyMuPDF 2.3 las die PDF-Texte unabhängig von JobFINDER zurück und verglich
die Seiten der Mappe mit den einzelnen Dokumenten. Alle Prüfungen bestanden.
Es wurde keine Nachricht versendet.

`multilingual_lines_keep_their_text_and_font_subsets` und
`wide_letters_and_long_character_maps_survive_line_breaks` prüfen zusätzlich
Zeilenumbruch und Lesereihenfolge. `mail_attachment_preserves_names_and_order`
liest den tatsächlichen Anhang aus der Maildatei zurück. Nur automatisch
vorgeschlagene Dateinamen verwenden eine lateinische Umschrift.

Die unveränderten Schriftdateien stammen aus dem
[Carlito-Verzeichnis von Google Fonts](https://github.com/google/fonts/tree/main/ofl/carlito).
Der [Lizenztext](https://raw.githubusercontent.com/google/fonts/main/ofl/carlito/OFL.txt)
liegt den Paketen als `licenses/Carlito-OFL.txt` bei.
`python3 -m unittest discover -s packaging` bestand mit elf Tests,
darunter `test_pdf_font_license_in_all_packages`.
