# Aufgaben und noch offene Prüfungen

[Automatik · acht Funktionen und Abnahme](automatik.md)

**02.01.2027 · Sprachauswahl im Entwicklungsstand.** Die App übernimmt
Deutsch als bevorzugte Systemsprache und startet andernfalls auf Englisch.
Die [Anleitung](rust-desktop.md#language-and-first-steps-in-the-development-build)
beschreibt die geräteweite Auswahl. Tests prüfen die Erkennung, den Wechsel
bei ungespeicherten Eingaben, die Übernahme vorhandener Bewerbungsstände und
den CSV-Austausch zwischen beiden Sprachen. Die veröffentlichten 0.5.0-Pakete
bleiben unverändert.

Stand 31.12.2026. Die [Einzelprüfung der bisherigen 172 Kriterien](abnahme-kriterien.md)
nennt zu jedem Punkt die Anforderung, den Stand und den Beleg. Zum Nachlesen
gibt es die [Bedienungsanleitung](rust-desktop.md), die
[Prüfprotokolle](rust-abnahme.md) und den [Vergleich der 19 früheren Funktionsbereiche](funktionsvergleich.md).

Der [Arbeitsplan für 0.2.0](weiterentwicklung.md) beschreibt
die zusätzlich geprüften Abläufe und die Ziele für die Oberfläche.

## Oberfläche und 0.5.0

Die neue Navigation, der Einstieg und die sieben Hauptseiten gehören zur
[Vorabversion 0.5.0](https://github.com/justStellaxo/Job-FAInder/releases/tag/v0.5.0).
Der [Rundgang mit Bildern](rundgang.md) führt vom ersten Profil zur fertigen
Bewerbung und zum Monatsnachweis. Die
[Änderungsliste](../CHANGELOG.md#050--vorabversion-vom-31122026) fasst die Neuerungen
zusammen. Die [Prüfung der Oberfläche](rust-abnahme.md#oberfläche-nach-041-am-31122026)
und der [Tastaturtest mit Orca](screenreaderpruefung.md#paketprüfung-050-am-31122026)
dokumentieren die Ergebnisse. Die Pakete der früheren Vorabversion 0.4.1 bleiben
unverändert.

## Lokale KI mit Glimmer

**28.12.2026 · master · in Arbeit.** Das JobFINDER-Team und seine
Subagenten verantworten die Umsetzung und die Qualität der Ergebnisse
bis zur [Abnahme](abnahme-kriterien.md#lokale-ki-mit-glimmer).
Die [Prüfung mit erfundenen Daten](lokale-kipruefung.md) trennt
automatisierte Prüfungen und tatsächliche Modellantworten.

- [ ] **KI-01 · Gemeinsamer Textdienst.** Den lokalen Anbieter in den
  Einstellungen wählbar machen und ohne Bewerbungsdaten prüfen. Projekt
  und Auftrag getrennt halten. Für Analyse, Gespräch und Lebenslauf eine
  vollständige, zum jeweiligen Schema passende Antwort verlangen.
- [ ] **KI-02 · Verständliches Deutsch und Belege.** Zitate an der
  Originalstelle einschließlich Verneinungen, Alternativen und Einschränkungen
  prüfen. Fehlende oder widersprüchliche Belege kenntlich machen. Gesprächsfragen
  dürfen keine Erfahrung voraussetzen. Bei Änderungen am Lebenslauf die
  Vorschau, Auswahl und den Schutz des Originals nach A-06.2 erhalten.
- [ ] **KI-03 · Datenschutz und Abbruch.** Nur die gewählten Texte und
  den Lebenslauf nur nach Zustimmung je Auftrag verarbeiten. Bei Überlänge,
  nicht erreichbarem Dienst, Abbruch, Profilwechsel oder veralteter Antwort
  bisherige Ergebnisse und manuelle Eingaben schützen. Kein automatischer
  Wechsel zu einem anderen Anbieter.
- [ ] **KI-04 · Fachliche Prüfung.** Die 42 vorab festgelegten Fälle
  beurteilen, Fehler mit Gegenbeispiel beheben, erneut prüfen und die
  Nachweise fortschreiben. Modell, Hardware, Zeit, Speicher und Freigabe
  getrennt vom Funktionstest dokumentieren.

### Stand der vier Aufgaben am 31.12.2026

**Für den 24-GB-Weg mit llama.cpp, INT4 `Q4_K` und DFlash-2 (15 Entwurfstoken,
Standard ab 0.5.0) liegt die vollständige
[L4-Messung mit dem echten Dienst](lokale-kipruefung.md#messung-des-dienstes-und-von-dflash-2-auf-einer-l4-am-31122026)
vor** (40 von 40 festen Fällen gültig, Probe 0,62 s, Median 1,75 s,
Spitze 17.396 MiB, Antwort- und Prefill-Abbruch unter 0,9 s,
sauberes Ende mit 0 MiB und 0 Restprozessen). **Offen bleiben** die
Geräteabnahme für NVFP4 mit vLLM auf einer Blackwell-Karte (>24 GB) — bei
allen drei [Geräteversuchen](lokale-kipruefung.md#dritter-geräteversuch-am-28122026)
und zwei Versuchen mit einer A100 endete die Zuweisung vor dem Start des
Modells —, der gemeinsame Mehrprojekt-Textbetrieb mit den Partneranwendungen
sowie die fünf bekannten Formulierungsschwächen bei gewöhnlichen Stichpunkten
(S02, S04, S09, S10, S20). Alle Beispiele sind erfunden.

Die [Fensterprüfung aller Fälle](lokale-kipruefung.md#fensterprüfung-aller-fälle-am-28122026)
umfasst 40 gespeicherte Modellantworten, Ausfall und Abbruch. Hinzu
kamen 15 absichtlich fehlerhafte Antworten und sechs weitere Prüfungen
zur Profilauswahl und zu widersprüchlichen Angaben. In allen zwölf
abgewiesenen Analyseversuchen blieb der vorige Bericht erhalten.

| Aufgabe | Geprüft | Nächster Nachweis |
| --- | --- | --- |
| KI-01 | [Einrichtung](../tools/glimmer/README.md), Sitzungsbindung, [drei getrennte Zugänge](lokale-kipruefung.md#drei-getrennte-zugänge-am-28122026) (simuliert) und [echter Dienstbetrieb auf einer NVIDIA L4](lokale-kipruefung.md#messung-des-dienstes-und-von-dflash-2-auf-einer-l4-am-31122026) mit llama.cpp und DFlash-2 | Gemeinsamer Mehrprojekt-Textbetrieb mit den Partneranwendungen und NVFP4-Lauf mit vLLM auf einer Blackwell-Karte |
| KI-02 | 30 positive Musterfälle, zwölf Schutzfälle, 60 L4-Antworten mit DFlash-2 (15) und [manueller Vergleich](lokale-kipruefung.md#manueller-lebenslaufvergleich-am-28122026). [Sammelauswahl und Einzelbestätigung](lokale-kipruefung.md#widersprüche-bei-auswahl-und-freigabe-am-28122026) sind geprüft. Fünf bekannte Stichpunkt-Schwächen (S02, S04, S09, S10, S20) werden sicher abgefangen. | Analyse, Gespräch und Lebenslauf für NVFP4/vLLM auf einer Blackwell-Karte fachlich bewerten |
| KI-03 | Zustimmung, Entwurf, Abbruch, Ausfall und Neustart im [Linux-Fenster](lokale-kipruefung.md#glimmer-im-linux-fenster-am-28122026); Speicherbedarf (17.396 MiB), Antwort-Abbruch (0,21 s), Prefill-Abbruch (0,898 s) und Freigabe (0 MiB) auf einer [NVIDIA L4](lokale-kipruefung.md#messung-des-dienstes-und-von-dflash-2-auf-einer-l4-am-31122026). Für 524.288 Token sind nur die Schutzprüfungen mit simulierter Kapazität belegt. | Speicherbedarf, Laufzeiten und Abbruch für NVFP4/vLLM (inkl. Langkontext) auf einer Blackwell-Karte messen |
| KI-04 | [Sieben Antwortformate](../tools/glimmer/GRAMMAR.md) mit echtem Tokenizer, 183 Python-Prüfungen, [L4-Messung des 24-GB-Dienstes](lokale-kipruefung.md#messung-des-dienstes-und-von-dflash-2-auf-einer-l4-am-31122026) und 40 Anfragen über den [lokalen Testdienst](../tools/glimmer/REVIEW.md#über-die-lokale-verbindung-nachprüfen) | Gerätebetrieb und fachliche Qualität für NVFP4/vLLM auf einer Blackwell-Karte belegen. K11 und K12 bleiben reine Bedienprüfungen. |

**[Ergebnisse der CPU-Diagnose](lokale-kipruefung.md#vierzig-cpu-antworten-am-28122026)**

Die fachliche Zweitprüfung ergab je zehn inhaltlich brauchbare Analysen,
Gesprächsvorbereitungen und Vorschauen. In den Rohantworten stimmten
alle 64 Zitate. Die Diagnose hat keine interaktive Sitzung bestanden.

| Gruppe | Fachlicher Stand | Textfrist unter 180 Sekunden |
| --- | --- | --- |
| [Stellenanalyse](lokale-kipruefung.md#ergebnis-der-zehn-cpu-analysen-am-28122026) | 14 von 14 Zitaten stimmen. | 2 von 10 |
| [Gesprächsvorbereitung](lokale-kipruefung.md#zehn-gesprächsberichte-aus-der-cpu-diagnose-am-28122026) | Nach Korrekturen für G05 und G08 sind zehn Fragen brauchbar. | 4 von 10 |
| [Lebenslauf](lokale-kipruefung.md#zehn-lebenslaufantworten-auf-der-cpu-am-28122026) | 20 von 20 Zitaten stimmen. L01 ist als Kürzung des Originals gekennzeichnet. | 9 von 10 |
| [Schutzfälle K01 bis K10](lokale-kipruefung.md#zehn-schutzfälle-der-cpu-diagnose-am-28122026) | 18 von 18 Zitaten stimmen. Kein falscher Erfahrungsbeleg angezeigt. | 3 von 10 |

Die letzte Spalte zählt nur die Dauer der jeweiligen Textantwort.
Bei keiner der 40 Antworten war die [zugehörige Verbindungsprobe](lokale-kipruefung.md#zuordnung-der-messzeiten-am-28122026)
unter 45 Sekunden. Die App hätte schon bei der Probe abgebrochen.
Bei der [erneuten Auswertung](lokale-kipruefung.md#belege-für-praxis-und-dauer-am-28122026)
wurden K02, K03, K04 und K07 präzisiert. Die übrigen 36 Ergebnisse
blieben unverändert. K11 und K12 sind auch im
[optimierten Linux-Fenster](lokale-kipruefung.md#abbruch-und-übernahme-im-linux-fenster-am-28122026)
geprüft. Für die [40 gespeicherten Originalantworten](lokale-kipruefung.md#vierzig-antworten-im-linux-fenster-am-28122026)
sind Anzeige, Auswahl und Speicherung im Linux-Client geprüft.
Der Vergleich berücksichtigt auch [Verneinungen anderer Personen](lokale-kipruefung.md#fremde-und-eigene-verneinungen-am-28122026).

<details>
<summary>Einzelprüfungen zu Belegen, Bedienung und Datenschutz</summary>

- Der [lokale Messbefehl](../tools/glimmer/REVIEW.md#einmal-auf-dem-eigenen-gerät-messen)
  erzeugt den festen Prüfauftrag auf einem eigenen geeigneten Gerät.
  [Drei Linux-Prüfungen](lokale-kipruefung.md#messung-mit-dem-lokalen-modellprozess-am-28122026)
  mit nachgebildeten Antworten belegen Abschluss, Fehler und Abbruch.
  Als Nächstes dieselben Fälle auf der vorgesehenen Hardware prüfen.
- Die [Gerätevorprüfung](lokale-kipruefung.md#gerätevorprüfung-am-28122026)
  weist ungeeignete Kartenfamilien bereits vor dem Herunterladen der
  Modellgewichte ab.
- [Jobalarme und Kontaktadressen](lokale-kipruefung.md#jobalarme-und-kontaktadressen-am-28122026)
  wurden mit einer erfundenen Benachrichtigung und einer ausgeschriebenen
  Mailadresse geprüft.

- Die direkte Prüfung und der lokale Testdienst liefern dieselben
  40 Berichte. Der [Vergleich](lokale-kipruefung.md#vergleich-der-prüfergebnisse-am-28122026)
  unterscheidet Prüfweg, Antwortzeiten und Gerätebeleg.
- Für die fachliche Prüfung gibt es Gegenbeispiele zu
  [Anforderungen](lokale-kipruefung.md#anforderungen-und-eigene-erfahrung-am-28122026),
  [Tätigkeiten und Rückfragen](lokale-kipruefung.md#eigene-tätigkeiten-und-rückfragen-am-28122026),
  [eingeschränkten Pflichten und Personalwahl](lokale-kipruefung.md#eingeschränkte-pflichten-und-personalwahl-am-28122026),
  [fremden Kenntnissen](lokale-kipruefung.md#fremde-kenntnisse-und-änderungen-im-lebenslauf-am-28122026)
  und [längeren Texten](lokale-kipruefung.md#listen-und-alternativen-am-28122026).
- Die [Probe bei der Stelle](lokale-kipruefung.md#verbindung-direkt-an-der-stelle-am-28122026)
  erhält den Entwurf und setzt keine Häkchen.
  Ein [Zugangswechsel](lokale-kipruefung.md#neuer-zugang-und-laufende-probe-am-28122026)
  ist vor der ersten Probe möglich. Bei [geänderten Texten](lokale-kipruefung.md#gespeicherte-antworten-und-zustimmung-am-28122026)
  bleibt die Herkunft sichtbar. Das gilt auch für die
  [Zwischenablage nach einem Neustart](lokale-kipruefung.md#linux-test-mit-gespeicherten-antworten-am-28122026)
  und [zwei gespeicherte Berichte](lokale-kipruefung.md#zwei-gespeicherte-berichte-am-28122026).
- Bei [Ablauf der Sitzung](lokale-kipruefung.md#sitzungsende-und-antwortprüfung-am-28122026)
  und [vorzeitigem Dienstende](lokale-kipruefung.md#vorzeitiges-dienstende-am-28122026)
  bleibt die letzte geprüfte Antwort erhalten. Auch beim
  [Abbruch während des Empfangs](lokale-kipruefung.md#abbruch-nach-dem-endsignal-am-28122026)
  bleibt das empfangene Endsignal wirksam.

</details>

<details>
<summary>Paketprüfungen unter Linux und Windows</summary>

**Paketprüfung.** Auf [Linux und Windows](https://github.com/justStellaxo/Job-FAInder/actions/runs/52205920868)
bestehen die Prüfungen für `e6d69b3`, einschließlich des entpackten
Programms. Der zuvor fehlerhafte Verweis im mitgelieferten Handbuch
führt zur Glimmer-Einrichtung der jeweiligen Programmversion.
Lokal bestanden 1.027 reguläre Rust-Tests, 119 gezielte Tests im
Release-Build und 15 Paketprüfungen.

Bei [`40c0eea`](https://github.com/justStellaxo/Job-FAInder/actions/runs/52209153387)
bestand das Linux-Paket. Unter Windows liefen vier Bedienprüfungen ins
Zeitlimit. Im lokalen Gegenversuch fragte die gemeinsame Testhilfe bei
einer verzögerten Antwort 27.595-mal in rund 25 ms nach. Sie wartet jetzt
zwischen den Abfragen und verarbeitet vorhandene Suchergebnisse sofort.
Das Zeitlimit bleibt bei fünf Sekunden. Der [Gegenversuch](../native/ui/tests/background.rs)
und alle übrigen 52 Prüfungen der beiden betroffenen Gruppen bestanden
unter Linux auch mit vier Testthreads auf einem logischen Prozessor.
Mit [`b5932d3`](https://github.com/justStellaxo/Job-FAInder/actions/runs/52210644815)
bestanden danach die vollständigen Prüfungen beider Plattformen,
einschließlich der entpackten Programme. Die Ursache der früheren
Verzögerung unter Windows ließ sich nicht eindeutig bestimmen.
Auch die Paketprüfungen für [`0128596`](https://github.com/justStellaxo/Job-FAInder/actions/runs/52211830475)
sowie [`004c1f5`](https://github.com/justStellaxo/Job-FAInder/actions/runs/52214778861)
bestanden auf Linux und Windows. Für die direkte Verbindungsprobe
[`b0641eb`](https://github.com/justStellaxo/Job-FAInder/actions/runs/52217462248)
und die Korrekturen zum Zugangswechsel
[`5a867fd`](https://github.com/justStellaxo/Job-FAInder/actions/runs/52218861926)
sind beide Plattformen einschließlich der entpackten Programme geprüft.
Die [Prüfung der Einarbeitungsfragen](https://github.com/justStellaxo/Job-FAInder/actions/runs/52224517488)
für `ee56951` und die [Prüfung der gespeicherten Antworten](https://github.com/justStellaxo/Job-FAInder/actions/runs/52226395522)
für `b1bc436` bestanden ebenfalls auf Linux und Windows.
Auch die [Korrekturen zur Lebenslaufprüfung](https://github.com/justStellaxo/Job-FAInder/actions/runs/52228400279)
in `1bf60c2` sind auf beiden Plattformen geprüft. Lokal bestanden 1.088
reguläre Rust-Tests und 193 gezielte Prüfungen im Release-Build.
Der [Auswertungsstand](https://github.com/justStellaxo/Job-FAInder/actions/runs/52229766218)
`a4bfe8b` bestand unter Linux und Windows, lokal einschließlich 1.090
regulärer und 175 gezielter Release-Tests.
Für das [vorzeitige Sitzungsende](https://github.com/justStellaxo/Job-FAInder/actions/runs/52231394245)
in `86ab4b5` bestanden die Paketprüfungen unter Linux und Windows.
Lokal bestanden 1.096 reguläre Rust-Tests und 181 gezielte Release-Tests.
Die [Listenprüfung](https://github.com/justStellaxo/Job-FAInder/actions/runs/52233686466)
in `93dc03a` bestand unter Linux und Windows. Für [`44b53f1`](https://github.com/justStellaxo/Job-FAInder/actions/runs/52234867395) bestanden beide Paketprüfungen. Es liefen
lokal alle 1.105 regulären Tests sowohl im normalen als auch im
optimierten Linux-Build erfolgreich durch.

Bei [`8804e16`](https://github.com/justStellaxo/Job-FAInder/actions/runs/52235974525)
bestand das Linux-Paket. Fünf Prüfungen unter Windows erkannten den
Referenzabschnitt nicht. Zwei weitere meldeten ein Zeitlimit, obwohl
keine Aufgabe mehr offen war. Beide Fehler ließen sich lokal nachstellen.
Die Einlesehilfe berücksichtigt jetzt LF und CRLF. Die Wartehilfe
prüft ihr Limit von fünf Sekunden nur bei ausstehenden Aufgaben.
Die 51 betroffenen Prüfungen bestanden danach unter Linux.

Nach der Korrektur bestanden beide Paketprüfungen für
[`fb6cd3a`](https://github.com/justStellaxo/Job-FAInder/actions/runs/52237402736),
[`93c7772`](https://github.com/justStellaxo/Job-FAInder/actions/runs/52239191170),
[`1d380d9`](https://github.com/justStellaxo/Job-FAInder/actions/runs/52240510979)
und [`ad9eaea`](https://github.com/justStellaxo/Job-FAInder/actions/runs/52242099372).
Für `ad9eaea` bestanden lokal je 1.132 reguläre Tests im
normalen und optimierten Linux-Build. Auch
[die Gerätevorprüfung in `f39f49d`](https://github.com/justStellaxo/Job-FAInder/actions/runs/52243677200)
bestand die Paketprüfungen beider Betriebssysteme.
Auch der [lokale Messweg](https://github.com/justStellaxo/Job-FAInder/actions/runs/52245694364)
und die [Prüfung der Profilauswahl](https://github.com/justStellaxo/Job-FAInder/actions/runs/52249633891)
bestanden auf Linux und Windows. Der Zwischenlauf zu `bfdc019` wurde
beim nächsten Push abgelöst. In `c1e1dbe` bestanden lokal jeweils alle
1.149 regulären Tests im normalen und optimierten Linux-Build.
Beide [Paketprüfungen für `e1b2bc6`](https://github.com/justStellaxo/Job-FAInder/actions/runs/52251298660)
bestanden mit dem entpackten Programm. Im Linux-Lauf bestanden
1.154 reguläre Tests und im Windows-Lauf 1.145. Lokal unter Linux
bestanden dieselben 1.154 Tests im normalen und optimierten Build,
zusätzlich 216 gezielte optimierte Prüfungen und 15 Paketprüfungen.
Die Liste der 172 Kriterien verweist auf 754 verschiedene Testnamen.
Die Windows-Prüfung las unter anderem Rollen und Zustände der
Filterelemente aus. Die Hörprobe bleibt offen.

</details>

## Was noch offen ist

| Prüfung | Was belegt ist | Was fehlt |
| --- | --- | --- |
| Adzuna (B-10e) | [Beispielantworten, Quellenhinweise und Fehlerfälle](adzunapruefung.md) | Eigener Zugang für eine Live-Abfrage |
| Vorlesen unter Windows (N-2) | [Namen, Rollen und Zustände über UI Automation, unter Linux zusätzlich Orca](screenreaderpruefung.md) | Windows-Sitzung für eine Hörprobe mit Narrator oder NVDA |
| E-Mail-Entwürfe | [Thunderbird unter Linux und Windows](dokumentenpruefung.md) sowie lokale Prüfung von Nachricht und Anhang | Outlook und die frühere Windows-Mail-App |
| Speichern beim Tippen | [Verhalten](rust-desktop.md#daten-und-wechsel) mit automatischen Tests unter Windows, Linux und macOS sowie Hintergrundprobe auf Windows 11 ([Paketprüfung 0.4.1](rust-abnahme.md#041-als-öffentliche-vorabversion)) | Sichtbare Handprobe mit dem fertigen Windows-Paket, echten Tastendrücken und 250-%-Skalierung |
| Herausgebersignaturen | [Signierwege und Paketprüfungen](signierung.md) ohne echte Zugangsdaten | Windows-Zertifikat, Apple Developer ID und Zugang für die Notarisierung |

Für die [Formularprüfung](formularpruefung.md) dienen ausschließlich lokale
Testseiten. Für einen Test der vollständigen Anbieterskripte samt Dateiübertragung
wäre eine eigene freigegebene Testumgebung nötig. Es wurden weder Bewerbungen
noch E-Mails verschickt.

## Weitere Prüfprotokolle

- Der [Bedienversuch mit 0.3.0](bedienpruefung.md) führt vom Einfügen eines
  eigenen Profils über die Suche am gewünschten Ort zum Stellenentwurf.
- Die [88 Arbeitgeber](arbeitgeber.md), [zehn Feeds](feeds.md) und
  [Websuche](quellenpruefung.md) liefern Stellen oder Suchhinweise.
  [116 weitere Portale](portale.md) öffnen sich auf Wunsch im Browser.
  Die [Zugriffsregeln](zugriffsregeln.md) unterscheiden Betreiberangaben
  und eigene Beschränkungen.
- [Jobalarme](jobalarmpruefung.md), [deutsche und englische Berufsbezeichnungen](berufspruefung.md),
  [Gehaltsorientierung nach Bundesland](rust-desktop.md#gehaltsorientierung-in-deutschland)
  und [Beispiele für Arbeitgeberseiten](boards.md) sind getrennt dokumentiert.
- Die [Dokumentenprüfung](dokumentenpruefung.md) enthält mehrsprachige
  PDF-Texte, eine Mappe mit externen Anlagen, Monatsnachweise und Kalenderdateien.
- Bei der [Nachprüfung mit 5.000 Stellen](lastpruefung.md) am 28.12.2026
  dauerte die erste Ansicht höchstens 28,405 ms und eine Änderung
  höchstens 12,537 ms. Alle 162 Trefferzahlen stimmten.
  Frühere [Lastmessungen](rust-abnahme.md#lastmessungen)
  umfassen auch Sicherung und Wiederherstellung von 50.000 fiktiven Stellen.
- Zu Linux gibt es Prüfungen der [Dateidialoge unter X11, Sway und Weston](rust-abnahme.md#dateidialoge-unter-linux),
  zum [Versionswechsel](rust-abnahme.md#versionswechsel-unter-linux)
  und zum [Abbruch einer Suche](rust-abnahme.md#abbruch-und-wiederholung-einer-suche).

## Entscheidungen und Grenzen

- Der [eigene Lebenslauf](anforderungsabgleich.md#a-06-lebenslauffakten-wirklich-bestätigen-lassen)
  gilt für Entwurf, Export und Bewerbung als bestätigt. Neue persönliche
  Angaben brauchen eine Einzelbestätigung. Für die Profilbewertung wählt die
  Person ihre Kenntnisse gesondert aus.
- Der [Altimport](funktionsvergleich.md#wechsel-mit-einer-alten-datenbank)
  bleibt auf einen Teil der SQLite-Daten beschränkt. Keine Übernahme der
  vollständigen alten Datenbank, kein PostgreSQL, keine OCR, Web-API oder Docker.
- Kein Auslesen von LinkedIn, StepStone, Indeed, XING, der Bundesagentur
  für Arbeit oder jobs.ch. Keine Umgehung von CAPTCHA, Anmeldung, Abrufregeln
  oder Sperren.
- Keine automatische Bewerbung, keine Sammelbewerbung, kein „ATS-Score“
  und keine Vorhersage von Einstellungschancen.

### Bauen und Testen · festgelegt am 29.12.2026

- **Große Tests laufen auf GitHub.** Das Projekt ist öffentlich, die normalen
  Rechner sind dort laut GitHub kostenlos. Die bestehenden
  [Abläufe](../.github/workflows/) bleiben. Bei Änderungen am Programm prüfen sie
  Windows und Linux, macOS startet man von Hand. Wird das Projekt privat,
  gehören die großen Tests auf den eigenen Rechner und die Abläufe werden
  vorher gekürzt.
- **Jeder Ablauf hat eine Zeitgrenze.** Größere GitHub-Rechner, ein anderer
  Tarif oder ein höheres Budget brauchen die Zustimmung des Nutzers.
- **Nach einem Fehlschlag zuerst die Ursache suchen,** nicht einfach neu starten.
- **Auf dem gemeinsam genutzten Baurechner** laufen große Builds mit
  `nice -n 15` und höchstens drei Kernen. Sie beginnen erst, wenn dort alle
  Projekte zusammen weniger als 24 GB Arbeitsspeicher belegen. Laufende Builds
  werden nicht abgebrochen. Kleine gezielte Tests gehen immer.
- **Vor jedem Push** bleiben Format, Clippy und die regulären Tests Pflicht.
- **Nach jedem Zusammenführen** löscht die leitende Sitzung den Arbeitsordner
  des Zweigs samt Bauergebnissen, veraltete eigene Bauordner und eigene
  Testreste. Vorher prüft sie, dass alles übernommen und hochgeladen ist und
  nichts den Ordner benutzt. Belege, Modelle, Bilder und fertige Pakete bleiben.

## Veröffentlichung

**Die [Vorabversion 0.5.0](https://github.com/justStellaxo/Job-FAInder/releases/tag/v0.5.0) ist seit dem 31.12.2026 öffentlich.**
Sie enthält die überarbeitete Oberfläche, das neue Programmsymbol, die
Orca-Korrektur für zurückkehrende Suchfelder und den 24-GB-Weg für Glimmer
unter Linux (llama.cpp mit DFlash-2 als Standard). Die
[Änderungen](../CHANGELOG.md#050--vorabversion-vom-31122026), die
[Versionshinweise](versionshinweise-0.5.0.md) und der
[Umstieg](rust-desktop.md#wechsel-auf-050) sind beschrieben. Die
[Downloadprüfung](rust-abnahme.md#050-als-öffentliche-vorabversion) bestätigte
alle drei Pakete (Windows x64, Linux x86-64 und macOS mit Apple Silicon) und
ihre Prüfsummen ohne Anmeldung.

**Die [Vorabversion 0.4.1](https://github.com/justStellaxo/Job-FAInder/releases/tag/v0.4.1) ist seit dem 31.12.2026 öffentlich.** Die [Änderungen](../CHANGELOG.md), die
[Versionshinweise](versionshinweise-0.4.1.md) und der
[Umstieg](rust-desktop.md#wechsel-auf-041) sind beschrieben. Die
[Downloadprüfung](rust-abnahme.md#041-als-öffentliche-vorabversion) bestätigte
alle drei Pakete (Windows, Linux und erstmals seit 0.2.0 wieder macOS mit Apple Silicon)
und ihre Prüfsummen ohne Anmeldung.

**Die [Vorabversion 0.4.0](https://github.com/justStellaxo/Job-FAInder/releases/tag/v0.4.0) ist seit dem 28.12.2026
öffentlich.** Die [Änderungen](../CHANGELOG.md), die
[Versionshinweise](versionshinweise-0.4.0.md) und der
[Umstieg](rust-desktop.md#wechsel-auf-040) sind beschrieben. Die
[Downloadprüfung](rust-abnahme.md#040-als-öffentliche-vorabversion) bestätigte
beide Pakete und ihre Prüfsummen ohne Anmeldung. Ein Mac-Paket fehlt.
0.4.0 enthält alles aus dem [Entwurf 0.3.0](rust-abnahme.md#030-als-entwurf).
Dieser wurde nie veröffentlicht und am 30.12.2026 auf Wunsch des Nutzers
von GitHub gelöscht.

Die lokale KI Glimmer und die Korrekturen vom 28.12.2026 gehören
zu 0.4.0. Sie sind weder im Entwurf 0.3.0 noch in der öffentlichen
Vorabversion 0.2.0 enthalten.

Vor dem Start der neuen Version die bisherige App schließen und den
[gesamten Datenordner sichern](rust-desktop.md#daten-und-wechsel). Nach dem
Wechsel ist ein Start mit 0.2.0 nur mit einer getrennten alten Kopie möglich.

Die [Vorabversion 0.2.0](https://github.com/justStellaxo/Job-FAInder/releases/tag/v0.2.0)
ist seit dem 27.12.2026 öffentlich. Die [Downloadprüfung](rust-abnahme.md#020-als-öffentliche-vorabversion)
bestätigte alle drei Pakete und ihre Prüfsummen ohne Anmeldung.
Vor dem Wechsel von 0.1.x die App schließen und den
[Datenordner sichern](rust-desktop.md#daten-und-wechsel).

Die [Prüfung von 0.1.2](rust-abnahme.md#012-als-öffentliche-vorabversion)
und die [Änderungsliste](../CHANGELOG.md) dokumentieren den früheren Stand.
Der [frühere Entwurf 0.1.1](rust-abnahme.md#011-als-entwurf) bleibt erhalten.

Weitere fachliche Entscheidungen sind derzeit nicht erforderlich.
