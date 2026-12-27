# Weitere Stellen in Nordrhein-Westfalen, Europa und im Homeoffice

Unter „Stellen suchen“ kannst du
[zehn öffentliche Stellenlisten](quellenpruefung.md#wiederholung-mit-020-am-27122026)
aktivieren. Sechs davon sind Arbeitnow, Jobicy, Remote OK, Remotive,
We Work Remotely und Himalayas. Die vier weiteren Listen sind unten
beschrieben.

Für diese vier Quellen ist kein Konto erforderlich. Die App ruft feste
öffentliche Listen ab. Titel, Ort und Lebenslauf aus dem Profil bleiben
bei diesen Abrufen lokal. Bei einem weiteren Suchlauf innerhalb einer
Stunde nutzt sie den lokalen Zwischenspeicher.

Die Einträge sind Suchhinweise. Ein Remote-Angebot kann an einen bestimmten
Wohnsitz oder an Präsenztage gebunden sein. Vor einer Bewerbung die verlinkte
Anzeige und die Angaben des Arbeitgebers prüfen. Verschiedene Feeds können
dieselbe Stelle enthalten.

## Öffentlicher Dienst in Nordrhein-Westfalen

[Karriere.NRW](https://developer.karriere.nrw/) bietet über Open.NRW eine
frei zugängliche Liste öffentlicher Stellen und Ausbildungsangebote. Die App
ruft höchstens einmal pro Stunde die [erste Seite der Liste](https://api.karriere.nrw/v1.0/opennrw/suche)
ohne Suchparameter ab. Der Link bei jeder Stelle führt zur vollständigen
Ausschreibung auf Karriere.NRW. Die App lädt keine Detailseiten nach.

Beim anonymen Abruf am 27.12.2026 lieferte die API mit HTTP 200 zehn verschiedene
Einträge, darunter vier Ausbildungsangebote. Alle zehn enthielten Titel,
Dienststelle, Ort, Veröffentlichungsdatum und Bewerbungsfrist. Die Antwort
meldete insgesamt 1.368 Angebote auf 137 Seiten. Die verlinkte
[API-Dokumentation von 2020](https://karriere.nrw/karriere.nrw-opendata-api.pdf)
beschreibt keinen Parameter für Folgeseiten. Im Suchbericht weist „gekürzt“
auf den Unterschied zwischen gelieferten Einträgen und Gesamtzahl hin.
Ist der Feed aktiv, führt **Alle Angebote bei Karriere.NRW öffnen** unter
**Stellen suchen** zur vollständigen Suche im [Landesportal](https://karriere.nrw/).

Die Daten stammen aus dem [Datensatz von Karriere.NRW bei Open.NRW](https://open.nrw/dataset/stellenangebote_des_stellenmarkt_nrw_1568013545)
des Landesamts für Finanzen NRW und des Ministeriums der Finanzen des Landes NRW.
Es gilt die Datenlizenz Deutschland – Namensnennung – Version 2.0
([dl-de/by-2-0](https://www.govdata.de/dl-de/by-2-0)).
Die App ändert die Daten durch Auswahl und Formatierung der Felder.

## Europa und Remote-Arbeit

- [Nomado24](https://www.nomado24.de/en/developers) erlaubt kostenfreie
  API-Abfragen mit Herkunftsangabe. Die App liest über die v1-API bis zu
  zehn Seiten mit jeweils 100 Stellen und behält die ursprüngliche Quelle
  sowie die Links zu Nomado24 bei. Die Antwort liefert Eckdaten und teilweise
  Schlagwörter. Rechte Dritter bleiben vorbehalten. Der Anbieter begrenzt
  den Zugriff auf 240 Anfragen pro IP-Adresse innerhalb von 15 Minuten.
- [Euro Remote Talent](https://www.euroremotetalent.com/remote-jobs-api)
  erlaubt eine Anfrage pro Stunde mit maximal 100 Stellen. Die Einträge
  erscheinen mit 24 Stunden Verzögerung. Die App zeigt den gelieferten Auszug
  und verweist direkt auf die jeweilige Stelle bei Euro Remote Talent.
  Eine Weitergabe an Google for Jobs ist ausgeschlossen.
- [Remote Backend Jobs](https://www.remotebackendjobs.com/developers) bietet
  eine gemeinsame API für mehrere Stellenbörsen. Die App ruft Angebote für
  Europa oder weltweit in bis zu fünf Seiten mit je 50 Einträgen ab.
  Der Anbieter begrenzt die Summe aus Startposition und Seitengröße auf 250
  und erlaubt bis zu 120 Listenanfragen je Minute und IP-Adresse. Gemäß den
  [Nutzungsbedingungen](https://www.remotebackendjobs.com/terms) verweist die
  App anhand der Kennung auf die Stellenansicht beim Anbieter. Angebote dürfen
  nicht als eigene Anzeigen auf anderen Portalen veröffentlicht werden.

### Anonyme Stichprobe am 26.12.2026

Alle drei öffentlichen JSON-Endpunkte antworteten mit HTTP 200. Die folgenden
Zahlen beziehen sich auf die Antworten vor lokaler Filterung und Gruppierung.
Es wurden keine Stellenbeschreibungen über Detailseiten nachgeladen.

| Quelle | Geprüfte Einträge | Beobachtung |
| --- | ---: | --- |
| Nomado24 | 2 × 100 | 200 verschiedene Kennungen. 150 Remote- und 50 Hybridstellen. 142 mit Schlagwörtern, keine mit Gehalt. |
| Euro Remote Talent | 50 | Standardgröße ohne Limitparameter. 50 verschiedene Kennungen mit Auszug und Link, keine Gehaltsangabe. Das dokumentierte Limit 100 wurde wegen der Stundenfrist nicht separat abgerufen. |
| Remote Backend Jobs | 2 × 50 | 100 verschiedene Kennungen mit Ortsangabe und Textauszug. 25 mit Gehaltsangabe. Einzelne Titel und Regionsangaben widersprachen sich. |

## Tests

Die regulären Tests verwenden künstliche Antworten. Sie prüfen unter anderem
Seitenwechsel, Links, Herkunftsangabe, fehlende Felder und die Trennung von
Remote- und Hybridarbeit. Echte Abrufe erst nach Ablauf der jeweiligen
Wartezeit wiederholen.

Mit `cargo test sources::tests::live_karriere_nrw -- --ignored --exact --nocapture`
lässt sich Karriere.NRW einzeln prüfen. Dieser Test nutzt für eine Stunde den
eigenen Zwischenspeicher in `build/acceptance-feeds`. Fehlt eine aktuelle Antwort,
ruft er die öffentliche Liste einmal ab.
