# Arbeitgeber über Pinpoint hinzufügen

Unter **Suche → Arbeitgeber hinzufügen** die Karriereadresse des gewünschten
Unternehmens einfügen. Die App erkennt Pinpoint und die Board-ID. Vor dem
Speichern die Beispielstelle prüfen und den Firmennamen eintragen. Fehlt
der Name im öffentlichen Pinpoint-Feed, zeigt die App ohne eigenen Eintrag
die Board-ID an. Eine einzelne Pinpoint-Stellenadresse genügt ebenfalls,
um das zugehörige Board zu erkennen.

## Geprüfte Beispiele

Anonyme GET-Anfragen am 26.12.2026 lieferten jeweils HTTP 200. Die Zahlen
beziehen sich auf die gelieferten Anzeigen vor der lokalen Filterung.

| Arbeitgeber und Karriereadresse | Board-ID | Stellen | Vor Ort | Hybrid | Remote | Mit Frist | Mit Gehalt |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: |
| [Lingoda](https://careersforyou.pinpointhq.com/) | `careersforyou` | 19 | 5 | 3 | 11 | 0 | 1 |
| [Xeneta](https://xeneta.pinpointhq.com/) | `xeneta` | 7 | 1 | 5 | 1 | 6 | 0 |
| [Hazelcast](https://hazelcast.pinpointhq.com/) | `hazelcast` | 4 | 2 | 0 | 2 | 0 | 2 |

Alle 30 Anzeigen hatten einen Titel, eine eigene ID, einen Ort, einen
Stellentext, eine Vertragsangabe und einen Link zur Ausschreibung. Ein
Veröffentlichungsdatum fehlte. Bei Lingoda kamen Berlin und Remote-Arbeit
in Deutschland vor, bei Xeneta unter anderem Hamburg. Die Anzeigen von
Hazelcast bezogen sich im Test auf Indien, Großbritannien und die USA.

## Abruf und Herkunft

Pinpoint dokumentiert den [öffentlichen JSON-Feed für einzelne Ausschreibungen](https://developers.pinpointhq.com/docs/jobs-json-endpoint)
und [Herkunftsangaben für Jobbörsen](https://developers.pinpointhq.com/docs/job-feeds-overview).
Die App liest pro Prüfung oder Suche nur das gewählte Board. Ein GET auf
`https://<ID>.pinpointhq.com/postings.json` liefert die vollständige Liste
einschließlich mehrerer Anzeigen zur selben Position. Einzelne Detailseiten
oder Bewerbungsformulare werden dabei nicht abgerufen. Für die Zuordnung
übermittelt die App die festen Parameter `utm_medium=job_board` und
`utm_source=Job-FAInder`. Die zurückgegebenen Anzeigenlinks enthalten diese
Kennzeichnung. Suchwörter, Profil und Lebenslauf bleiben beim Boardabruf lokal.

Die sprachneutrale Adresse funktioniert auch bei Unternehmen ohne deutsch
eingerichtetes Portal. Mit dem optionalen Präfix `/de/` lieferten Xeneta und
Hazelcast HTTP 404. Deshalb nutzt die App den Standardfeed. Anzeigen können
weiterhin auf Deutsch verfasst sein.

Der Import berücksichtigt die Beschreibung, Aufgaben, Voraussetzungen und
Leistungen. Er liest nur zur Anzeige freigegebene Gehaltsangaben. Fehlt ein
Datum, bleibt es leer. Die Tests prüfen außerdem abgelaufene Anzeigen,
unterschiedliche Veröffentlichungen derselben Position und fehlerhafte Antworten.

```sh
cargo test --locked pinpoint
cargo test --locked live_pinpoint_board -- --ignored --nocapture
```

Der zweite Befehl ruft das öffentliche Board von Lingoda einmal ab.

## Weitere geprüfte Anbindungen

Für die folgenden Anbieter wurde kein automatischer Boardabruf eingerichtet.
Die Entscheidung bezieht sich auf den dokumentierten Zugang für diese App,
Stand 26.12.2026.

- [JOIN](https://docs.join.com/reference/quickstart) verlangt einen Firmen-Token.
  Bei [Homerun](https://help.homerun.co/en/articles/16761415-what-can-you-do-with-the-homerun-public-api)
  setzt die öffentliche API ebenfalls einen Schlüssel mit passenden Rechten voraus.
- Für [BambooHR](https://documentation.bamboohr.com/reference/get-job-summaries)
  sind Zugriffsrechte auf die Recruiting-Einstellungen erforderlich.
  Für die [Breezy-Positionsliste](https://developer.breezy.hr/reference/listpositions)
  ließ sich kein dokumentierter anonymer Zugriff für diese Nutzung bestätigen.
- [JobScore](https://support.jobscore.com/hc/en-us/articles/202001320-Developers-Guide-to-Job-Feed-APIs)
  beschreibt seine Anbindung für die eigene Unternehmensseite mit bezahltem Tarif.
- [Dayforce](https://help.dayforce.com/r/documents/Dayforce-Web-Services-Introduction-Guide/RESTful-Get-Job-Feeds)
  beschreibt anonyme Stellenfeeds. Die [Nutzungsrichtlinien](https://help.dayforce.com/r/documents/Dayforce-Web-Services-Introduction-Guide/Acceptable-Use-of-Dayforce-Web-Services)
  empfehlen eine Anbindung zwischen Systemen und raten vom direkten Befüllen
  einer Benutzeroberfläche ab.

Die [Prüfung der bisherigen Boards](quellenpruefung.md) und die
[zusätzlichen Stellenfeeds](feeds.md) enthalten weitere Beispiele und Grenzen.

## Firmenname und Gehaltsangaben

Stand 27.12.2026. Bei unbekannten Boards von Lever, Lever EU, Ashby,
Personio und Pinpoint fragt die App nach dem Arbeitgeber. Der Name gehört
zum jeweiligen Profil. Bei alten Stellen, die nur eine Kennung enthalten,
bleibt diese als solche erkennbar. Im Anschreiben muss der fehlende
Firmenname ergänzt werden. Der Bewerbungsnachweis kennzeichnet die Lücke.

[Greenhouse](https://docs.greenhouse.io/job-board) beschreibt
`pay_input_ranges` für die Einzelanzeige mit der Option
`pay_transparency=true`. Der reguläre Suchlauf verwendet die Stellenliste.
Enthält die Antwort Spannen, übernimmt die App Beträge, Währung und
regionale Angaben. Sie startet dafür keine Serie zusätzlicher Einzelabrufe.
Fehlende Beträge und Zeiträume bleiben offen. Die Prüfung mit Beispieldaten
heißt `greenhouse_pay_ranges_keep_cents_currency_and_regional_notes`.
