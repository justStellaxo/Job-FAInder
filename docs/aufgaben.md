# Aufgaben und noch offene Prüfungen

Stand 28.12.2026. Die [Einzelprüfung der bisherigen 172 Kriterien](abnahme-kriterien.md)
nennt zu jedem Punkt die Anforderung, den Stand und den Beleg. Zum Nachlesen
gibt es die [Bedienungsanleitung](rust-desktop.md), die
[Prüfprotokolle](rust-abnahme.md) und den [Vergleich der 19 früheren Funktionsbereiche](funktionsvergleich.md).

Der [Arbeitsplan für 0.2.0](weiterentwicklung.md) beschreibt
die zusätzlich geprüften Abläufe und die Ziele für die Oberfläche.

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

**Stand der vier Aufgaben am 28.12.2026**

| Aufgabe | Geprüft | Nächster Nachweis |
| --- | --- | --- |
| KI-01 | Die [Einrichtung](../tools/glimmer/README.md), die Sitzungsbindung und alle 40 Anfragen über den [lokalen Testdienst](../tools/glimmer/REVIEW.md#über-die-lokale-verbindung-nachprüfen). Die Berichte stimmen mit der direkten Prüfung überein. Nach [vorzeitigem Dienstende](lokale-kipruefung.md#vorzeitiges-dienstende-am-28122026) bleibt die letzte geprüfte Antwort erhalten und weitere Anfragen erfordern eine neue Probe. [Drei getrennte Zugänge](lokale-kipruefung.md#drei-getrennte-zugänge-am-28122026) wurden mit einer simulierten Modellinstanz geprüft. | Gemeinsamer Betrieb mit den vorgesehenen Gewichten und den Partneranwendungen. |
| KI-02 | Alle 30 Musterfälle und zwölf Schutzfälle. In [zehn CPU-Analysen](lokale-kipruefung.md#ergebnis-der-zehn-cpu-analysen-am-28122026) mit anderen Gewichten stimmen alle 14 Zitate. Zwei Analysen blieben innerhalb der Textfrist. Bei [zehn Gesprächsberichten](lokale-kipruefung.md#zehn-gesprächsberichte-aus-der-cpu-diagnose-am-28122026) waren nach den Korrekturen von G05 und G08 alle Fragen brauchbar, vier innerhalb der Textfrist. Bei [zehn Lebenslaufantworten](lokale-kipruefung.md#zehn-lebenslaufantworten-auf-der-cpu-am-28122026) stimmten 20 Zitate. Neun Antworten erreichten die Textfrist. Die [Prüfung längerer Texte](lokale-kipruefung.md#listen-und-alternativen-am-28122026) umfasst umgebrochene Listen, Tätigkeiten Dritter und Alternativen nach Absatzwechseln. Die [neuen Gegenproben zu fremden Kenntnissen](lokale-kipruefung.md#fremde-kenntnisse-und-änderungen-im-lebenslauf-am-28122026) betreffen auch neue Behauptungen im Entwurf. Geprüft sind auch [Anforderungen](lokale-kipruefung.md#anforderungen-und-eigene-erfahrung-am-28122026), [eigene Tätigkeiten und Rückfragen](lokale-kipruefung.md#eigene-tätigkeiten-und-rückfragen-am-28122026) sowie [Einschränkungen bei Pflichten und Personalwahl](lokale-kipruefung.md#eingeschränkte-pflichten-und-personalwahl-am-28122026). | Ergebnisse für Gespräch und Lebenslauf mit dem Zielmodell auswerten. |
| KI-03 | In der [Linux-Oberfläche](lokale-kipruefung.md#glimmer-im-linux-fenster-am-28122026) sind Auswahl, einmalige Zustimmung, gesonderter Entwurf, Abbruch, Dienstausfall und Neustart geprüft. Der [Ablauf der Sitzung](lokale-kipruefung.md#sitzungsende-und-antwortprüfung-am-28122026) sperrt neue Anfragen und erhält die Vorschau. Beim [Abbruch während des Empfangs](lokale-kipruefung.md#abbruch-nach-dem-endsignal-am-28122026) bleibt das empfangene Sitzungsende wirksam. Die [Probe direkt bei der Stelle](lokale-kipruefung.md#verbindung-direkt-an-der-stelle-am-28122026) erhält den Entwurf und setzt keine Häkchen. Der [Zugangswechsel](lokale-kipruefung.md#neuer-zugang-und-laufende-probe-am-28122026) ist vor der ersten Probe möglich. Beim [Wechsel von Zugang und Text](lokale-kipruefung.md#gespeicherte-antworten-und-zustimmung-am-28122026) gelten die Häkchen und der Herkunftshinweis jeweils für die betreffende Anfrage. Der [Linux-Test mit gespeicherten Antworten](lokale-kipruefung.md#linux-test-mit-gespeicherten-antworten-am-28122026) bestätigt Herkunft, Zwischenablage und das Erlöschen beider Zustimmungen. Für 524.288 Token sind nur die Schutzprüfungen mit simulierten Kapazitäten belegt. | Tatsächlichen Speicherbedarf, Laufzeiten und Abbruch auf dem Zielgerät prüfen. |
| KI-04 | [Sieben Antwortformate](../tools/glimmer/GRAMMAR.md) mit echtem Tokenizer, 108 Python-Prüfungen und 40 Anfragen mit vorgegebenen Antworten. Der [Vergleich der Prüfergebnisse](lokale-kipruefung.md#vergleich-der-prüfergebnisse-am-28122026) trennt Prüfweg, Antwortzeiten und Gerätebeleg. Die beiden [Geräteversuche](lokale-kipruefung.md#zweiter-geräteversuch-am-28122026) endeten vor dem Modellstart. | Alle Gruppen mit dem vorgesehenen Modell fachlich bewerten. Die Schutzfälle K11 und K12 bleiben reine Bedienprüfungen. |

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
in `93dc03a` bestand unter Linux und Windows. Für `44b53f1` liefen
lokal alle 1.105 regulären Tests sowohl im normalen als auch im
optimierten Linux-Build erfolgreich durch.

## Was noch offen ist

| Prüfung | Was belegt ist | Was fehlt |
| --- | --- | --- |
| Adzuna (B-10e) | [Beispielantworten, Quellenhinweise und Fehlerfälle](adzunapruefung.md) | Eigener Zugang für eine Live-Abfrage |
| Vorlesen unter Windows (N-2) | [Namen, Rollen und Zustände über UI Automation, unter Linux zusätzlich Orca](screenreaderpruefung.md) | Windows-Sitzung für eine Hörprobe mit Narrator oder NVDA |
| E-Mail-Entwürfe | [Thunderbird unter Linux und Windows](dokumentenpruefung.md) sowie lokale Prüfung von Nachricht und Anhang | Outlook und die frühere Windows-Mail-App |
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
- Die [Messung mit 5.000 Stellen](lastpruefung.md) ergab am 28.12.2026
  höchstens 54,547 ms für die erste Ansicht und 19,781 ms für Änderungen.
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

## Veröffentlichung

Der [Entwurf 0.3.0 für Linux und Windows](rust-abnahme.md#030-als-entwurf)
enthält die [Änderungen an Suche, Profil und Lebenslauf](../CHANGELOG.md).
Die Pakete und ihre Prüfsummen liegen auf GitHub. Eine öffentliche
Freigabe steht aus. Bei beiden Versuchen für macOS war kein Rechner frei.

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
