# Weitere Stellen für Europa und Remote-Arbeit

Unter „Stellen suchen“ die gewünschten Feeds aktivieren. Für die drei Quellen
ist kein Konto erforderlich. Die App ruft feste öffentliche Listen ab. Titel,
Ort und Lebenslauf aus dem Profil bleiben bei diesen Abrufen lokal. Bei einem
weiteren Suchlauf innerhalb einer Stunde nutzt sie den lokalen Zwischenspeicher.

Die Einträge sind Suchhinweise. Ein Remote-Angebot kann an einen bestimmten
Wohnsitz oder an Präsenztage gebunden sein. Vor einer Bewerbung die verlinkte
Anzeige und die Angaben des Arbeitgebers prüfen. Verschiedene Feeds können
dieselbe Stelle enthalten.

## Quellen und Nutzung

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

## Anonyme Stichprobe am 26.12.2026

Alle drei öffentlichen JSON-Endpunkte antworteten mit HTTP 200. Die folgenden
Zahlen beziehen sich auf die Antworten vor lokaler Filterung und Gruppierung.
Es wurden keine Stellenbeschreibungen über Detailseiten nachgeladen.

| Quelle | Geprüfte Einträge | Beobachtung |
| --- | ---: | --- |
| Nomado24 | 2 × 100 | 200 verschiedene Kennungen. 150 Remote- und 50 Hybridstellen. 142 mit Schlagwörtern, keine mit Gehalt. |
| Euro Remote Talent | 50 | Standardgröße ohne Limitparameter. 50 verschiedene Kennungen mit Auszug und Link, keine Gehaltsangabe. Das dokumentierte Limit 100 wurde wegen der Stundenfrist nicht separat abgerufen. |
| Remote Backend Jobs | 2 × 50 | 100 verschiedene Kennungen mit Ortsangabe und Textauszug. 25 mit Gehaltsangabe. Einzelne Titel und Regionsangaben widersprachen sich. |

Die automatischen Tests verwenden künstliche Antworten. Sie prüfen unter anderem
Seitenwechsel, Links, Herkunftsangabe, fehlende Felder und die Trennung von
Remote- und Hybridarbeit. Echte Abrufe erst nach Ablauf der jeweiligen
Wartezeit wiederholen.
