# Prüfung öffentlicher Stellenquellen

Der erste Durchlauf unter Linux am 26.12.2026 umfasste zehn Board-Zugänge und sechs Feeds.
Von 1.472 geladenen Einträgen blieben 1.460 nach dem Zusammenfassen wiederholter IDs
innerhalb der jeweiligen Quelle. Arbeitnow lieferte elf Wiederholungen, We Work Remotely
eine. Keine Antwort scheiterte beim Abruf oder beim Einlesen der Listen.

Seitdem kamen [Pinpoint](boards.md) und [vier weitere Feeds](feeds.md) hinzu.
Am 27.12.2026 lieferte die Prüfung der 50 damals auswählbaren Arbeitgeber
bei jeder Firma mindestens eine verwertbare Stelle. Das erweiterte
[Verzeichnis mit 88 Arbeitgebern](arbeitgeber.md) wurde anschließend
ebenfalls vollständig abgefragt. Die Ergebnisse überschneiden
sich mit den hier dokumentierten Listen. Die erste Seite von Karriere.NRW
lieferte zehn Angebote. Unter Linux waren alle zehn nach einem Neustart der
App weiterhin im Testprofil vorhanden.

Die Rust-Tests prüfen die öffentliche Schnittstelle, die Zuordnung der Adresse zum
Board und die Zusammenfassung vor dem Speichern. Sie verwenden höchstens zwei Seiten
pro Quelle, ohne Profilfilter, Bewerberdaten, Login oder Formularversand.
Die Zahlen sind eine Momentaufnahme. Das gleiche Stellenangebot kann auf mehreren
Plattformen erscheinen.

## Wiederholung mit 0.2.0 am 27.12.2026

Zwischen 11:25:14 und 11:25:23 UTC bestand der optimierte Linux-Test
`live_sources` des [Quellstands `bcf23d3`](https://github.com/justStellaxo/Job-FAInder/commit/bcf23d3).
Er las jeweils ein Beispiel für elf Arbeitgeber-Schnittstellen und alle
zehn öffentlichen Feeds. Die Abfragen enthielten weder Profilangaben
noch Suchbegriffe.

Aus 1.901 Einträgen übernahm der Test **1.900**. Eine Kennung bei We Work
Remotely kam doppelt vor. Auf die elf Arbeitgeber entfielen 440, auf die
zehn Feeds 1.460 übernommene Einträge. Gleiche Stellen aus verschiedenen
Quellen können enthalten sein. Die 88 Arbeitgeber aus dem Verzeichnis
überschneiden sich mit diesen Beispielen. Die Zahlen lassen sich daher
nicht zu einem Gesamtbestand addieren.

| Stichprobe | Geladen | Übernommen |
| --- | ---: | ---: |
| Greenhouse | 12 | 12 |
| Lever | 42 | 42 |
| Ashby | 57 | 57 |
| SmartRecruiters | 200 | 200 |
| Personio | 68 | 68 |
| Recruitee | 8 | 8 |
| Workable | 7 | 7 |
| Teamtailor | 13 | 13 |
| Lever EU | 11 | 11 |
| softgarden | 3 | 3 |
| Pinpoint | 19 | 19 |
| Arbeitnow | 600 | 600 |
| Jobicy | 200 | 200 |
| Remote OK | 100 | 100 |
| Remotive | 11 | 11 |
| We Work Remotely | 100 | 99 |
| Himalayas | 40 | 40 |
| Nomado24 | 200 | 200 |
| Euro Remote Talent | 100 | 100 |
| Remote Backend Jobs | 100 | 100 |
| Karriere.NRW | 10 | 10 |

Bei SmartRecruiters, Arbeitnow, Jobicy, Himalayas, Nomado24 und Remote
Backend Jobs endete die Stichprobe nach zwei Seiten. Bei Karriere.NRW
enthielt die erste Seite zehn von 1.368 gemeldeten Stellen. Der Test
kennzeichnete diese sieben Antworten als gekürzt. Diese Begrenzung ist
im [Prüfprogramm](../native/sources/tests.rs) und in der
[Einzelprüfung der neueren Feeds](feeds.md) erläutert.

## Treffer und Feldabdeckung

Jede Zahl gibt an, bei wie vielen übernommenen Stellen das Feld gefüllt war.
Alle hatten Titel, Link und Veröffentlichungsdatum. Bei Lever und Ashby diente
die Board-ID als Firmenname. „Text“ zählt Beschreibungen, die über den Titel
hinausgehen. „E-Mail“ umfasst auch aus dem Anzeigentext erkannte Adressen.
„Geändert“ bezieht sich auf das Änderungsdatum laut Quelle.

| Quelle und Board-ID | Treffer | Ort | Text | Frist | Vertrag | Sprache | Gehalt | Geändert | Stufe | E-Mail |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Greenhouse · contentful | 12 | 12 | 12 | 0 | 0 | 12 | 0 | 12 | 0 | 0 |
| [Lever · netlight](https://jobs.lever.co/netlight/) | 42 | 42 | 42 | 0 | 42 | 0 | 0 | 0 | 0 | 0 |
| Ashby · ashby | 57 | 57 | 57 | 0 | 57 | 0 | 57 | 0 | 0 | 0 |
| SmartRecruiters · BoschGroup | 200 | 200 | 0 | 0 | 200 | 200 | 0 | 0 | 193 | 0 |
| [Personio · personio](https://personio.jobs.personio.de/xml) | 68 | 68 | 0 | 0 | 68 | 0 | 0 | 0 | 68 | 0 |
| Recruitee · channable | 8 | 8 | 8 | 0 | 8 | 0 | 4 | 8 | 8 | 8 |
| Workable · huggingface | 7 | 5 | 7 | 0 | 7 | 0 | 0 | 0 | 4 | 0 |
| [Teamtailor · career](https://career.teamtailor.com/jobs.rss) | 13 | 13 | 13 | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| [Lever EU · unzer](https://jobs.eu.lever.co/unzer/) | 11 | 11 | 11 | 0 | 11 | 0 | 1 | 0 | 0 | 0 |
| [softgarden · softgarden](https://softgarden.career.softgarden.de/jobs.feed.json) | 3 | 3 | 3 | 3 | 3 | 0 | 0 | 3 | 0 | 0 |
| Arbeitnow | 589 | 568 | 589 | 0 | 471 | 0 | 0 | 0 | 0 | 0 |
| Jobicy | 200 | 200 | 200 | 200 | 200 | 0 | 86 | 0 | 157 | 12 |
| Remote OK | 100 | 97 | 100 | 0 | 0 | 0 | 18 | 0 | 0 | 14 |
| Remotive | 11 | 11 | 11 | 0 | 11 | 0 | 9 | 0 | 0 | 3 |
| We Work Remotely | 99 | 99 | 99 | 99 | 99 | 0 | 0 | 0 | 0 | 9 |
| Himalayas | 40 | 35 | 40 | 40 | 40 | 0 | 16 | 0 | 40 | 0 |

- Bei SmartRecruiters meldete der Anbieter 4.001 Stellen, bei Himalayas 125.824.
  Arbeitnow und Jobicy boten ebenfalls weitere Seiten an. Für diese vier Quellen
  brach der Test planmäßig nach Seite zwei ab. Die App kennzeichnet solche
  Ergebnisse als gekürzt. Remote OK und We Work Remotely liefern die neuesten Stellen.
- Die SmartRecruiters-Liste enthielt nur Eckdaten. Beim getesteten Personio-Board
  waren alle 68 XML-Elemente `jobDescriptions` leer. Das Suchprotokoll weist jetzt
  aus, wie viele Board-Treffer keinen eigenen Stellentext haben.
- Die Board-Erkennung akzeptiert die von [Teamtailor dokumentierte eigene Karriereadresse](https://support.teamtailor.com/en/articles/11171756-rss-feed-how-to-guide).
  Bei softgarden liest die App das Änderungsdatum auch vom umschließenden
  `DataFeedItem` und vergleicht die Anzahl mit `numberOfItems`. Unvollständige
  Antworten dürfen gespeicherte Anzeigen nicht als verschwunden markieren.

## Einzelanzeige und Verfügbarkeit

| Quelle | Anzeige | Vorschau und erneuter Abruf |
| --- | --- | --- |
| softgarden | [Senior Key Account Manager](https://softgarden.career.softgarden.de/jobs/63710444/Senior-Key-Account-Manager-m-w-d---Media-Job-Ad-Sales/) | Beim ersten Versuch fehlte der Firmenname. Nach der Korrektur stimmten Titel und Firma mit dem Board überein, der Stellentext war vorhanden. Dieselbe ID war beim zweiten vollständigen Abruf unter drei Stellen gelistet. |
| Lever EU | [Enterprise Risk Manager](https://jobs.eu.lever.co/unzer/5f5eea30-bf44-4225-9cb6-56fd3397e1c8) | Titel und Firma stimmten bis auf Groß- und Kleinschreibung überein, der Stellentext war vorhanden. Dieselbe ID war beim zweiten vollständigen Abruf unter elf Stellen gelistet. |

Bei softgarden nennt `hiringOrganization` die Organisation über eine `@id` im
JSON-LD derselben Seite. Die Vorschau löst den Verweis lokal auf.
Bei [Lever EU](https://jobs.eu.lever.co/robots.txt) wartete die Vorschau nach dem
Abruf von `robots.txt` eine Sekunde vor dem Seitenabruf. Bei HTTP 403 oder 429
für `robots.txt` unterbleibt der Seitenabruf. Diese Fehlerfälle sowie eine
fehlende Stelle bei unvollständiger Liste werden mit Testdaten geprüft.

Geprüft wurde die Datenverarbeitung der App. Die Fensterbedienung und das
Verschwinden einer echten Anzeige zwischen zwei Abrufen waren kein Teil dieses Tests.

## Erweiterter Stellenpool im Linux-Paket

Am 27.12.2026 zwischen 02:04 und 02:05 UTC lief im entpackten
[Linux-Paket zu `a3b6192`](https://github.com/justStellaxo/Job-FAInder/actions/runs/52040028411)
eine geplante Suche mit den vier [zusätzlichen Feeds](feeds.md). Das Testprofil
enthielt „Software“ und „Deutschland“ zur lokalen Bewertung. Drei Feeds wurden
live abgerufen. Für Karriere.NRW lag die Antwort von 01:51 UTC im Cache.

| Quelle | Seiten | Geladen | Gespeichert | Mit Gehaltsangabe |
| --- | ---: | ---: | ---: | ---: |
| [Nomado24](https://www.nomado24.de/en/developers) | 10 | 1.000 | 1.000 | 0 |
| [Euro Remote Talent](https://www.euroremotetalent.com/remote-jobs-api) | 1 | 100 | 100 | 0 |
| [Remote Backend Jobs](https://www.remotebackendjobs.com/developers) | 5 | 250 | 248 | 69 |
| [Karriere.NRW](https://developer.karriere.nrw/) | 1 | 10 | 10 | 0 |
| **Gesamt** | **17** | **1.360** | **1.358** | **69** |

Bei Remote Backend Jobs kamen zwei Kennungen jeweils zweimal vor. Alle
1.358 gespeicherten Einträge hatten unterschiedliche Quelllinks, einen Titel,
eine Firma oder Dienststelle, einen Ort und ein Veröffentlichungsdatum.
Eine Stelle kann bei mehreren Anbietern unter verschiedenen Links erscheinen.
Die Zahlen gelten vor der Gruppierung und sagen nichts über die Passung zum
Profil aus. Nomado24 und Remote Backend Jobs erreichten die Seitenobergrenze.
Karriere.NRW lieferte zehn von 1.368 Angeboten.

Für den zweiten Durchlauf wurde nur der Zeitpunkt der geplanten Suche
im Testprofil vorverlegt. Ohne Netzwerk las die App alle vier Quellen aus
dem unveränderten Cache. Die 1.358 Kennungen stimmten mit dem ersten Lauf
überein. Keine Stelle wurde erneut als neu gemeldet. Nach jedem Lauf blieben
beim Neustart die Stellen und die erwartete Anzahl der Suchläufe erhalten.
Beide SQLite-Integritätsprüfungen bestanden.

Das [aktualisierte Linux-Paket zu `4dafe85`](https://github.com/justStellaxo/Job-FAInder/actions/runs/52042807614)
las dieselben 17 Seiten in einem leeren Testprofil zweimal ohne Netzwerk.
Beim ersten Lauf waren 1.358 Einträge neu, bei der Wiederholung keiner.
Die vier Dateien im Zwischenspeicher blieben bytegleich.

### Frühere Stichprobe mit 0.1.0

Mit dem Archiv von `e430454` startete unter Ubuntu 26.04 ein separates Testprofil.
Die bereits abgerufenen anonymen Antworten lagen im Testcache. Eine leere
Abschlussseite begrenzte die beiden mehrseitigen Stichproben. So wurden keine
zusätzlichen Anbieteranfragen benötigt. Die App speicherte alle 350 Datensätze
aus der [Stichprobe](feeds.md), davon 200 von Nomado24, 100 von Remote Backend Jobs
und 50 von Euro Remote Talent. Die Zahl beschreibt Einträge vor der Gruppierung
ähnlicher Anzeigen, keine Garantie für die Zahl verschiedener Stellen.

## Suche im Web und Versionsabfrage

Eine Abfrage mit „Rust“ und „Berlin“ über den mitgelieferten Linux-Suchdienst
lieferte zehn verwertbare Suchhinweise. Brave begrenzte den Zugriff, DuckDuckGo
verlangte ein CAPTCHA. Diese Antworten wurden als Ausfälle erfasst. Die App
umgeht solche Sperren nicht. Die Verteilung mehrerer Zieltitel auf einzelne
Anfragen wird offline geprüft. Der unabhängige lokale Pakettest verwendet eine
Rechenaufgabe mit Ergebnis 42 und benötigt keine antwortende Websuchmaschine.

Am 27.12. ergab ein weiterer Suchlauf mit „Pflegefachkraft“ und „Köln“ zehn
unterschiedliche Links. Unter den ersten Treffern waren ein Wikipedia-Artikel
und Ratgeber zur Berufswahl. Die App bezeichnete sie in der Benachrichtigung
als neue Stellen. In 0.2.0 begann der Suchtext daraufhin mit „Stellenangebote“. Die App
erkennt einige Infoseiten an Adresse und Titel. Das ist eine Heuristik.
Eine erfolgreiche Websuche belegt keine offene Stelle.

Zur Gegenprobe im entpackten Linux-Paket antwortete ein lokaler Testserver
ohne Internetzugang. Die Anfrage enthielt „Stellenangebote Pflegefachkraft Köln“
und die Sprache `de`. Von sieben nachgebildeten Ergebnissen wurden vier
Infoseiten und ein doppelter Link gezählt und ausgelassen. Der Suchverlauf
nannte außerdem eine ausgefallene Suchmaschine. Die Benachrichtigung lautete
„2 neue Suchhinweise“. Nach Klick auf die Meldung erschienen die simulierte
Pflegestelle und der Ausbildungsplatz, beide auch nach einem Neustart in der
Datenbank. Bei einer Mischung aus Hinweisen und Stellen erscheint „Treffer“.

### Einzelanzeigen in der Websuche am 27.12.2026

Die [Suchschnittstelle von SearXNG](https://docs.searxng.org/dev/search_api.html)
reicht den Suchtext an Suchmaschinen weiter. Diese können Zusätze unterschiedlich
auswerten. JobFINDER sucht nach „Stellenausschreibung“, Rolle, Orten und
Hinweisen wie „jetzt bewerben“. Es schließt Indeed in der Anfrage aus und prüft
die zurückgegebenen Links und Ausschnitte lokal. Die App ruft keine Zielseiten
ab. Eine [Einzelanzeige](https://developers.google.com/search/docs/appearance/structured-data/job-posting)
beschreibt eine bestimmte Stelle. Joblisten, Suchseiten und erkennbare
Berufsratgeber zählen daher gesondert. Die Erkennung kann Anzeigen übersehen.

Im Linux-Test mit „Rust“ und „Berlin“ lieferte die erste Seite zehn Ergebnisse.
Neun schieden bei der Prüfung der Einzelanzeigen aus. Ein Suchhinweis blieb.
Brave meldete ein Anfragelimit und DuckDuckGo ein CAPTCHA. Der Abruf endete
mit einem Hinweis auf die unvollständigen Ergebnisse. Kein weiterer Abruf.
Im reproduzierbaren Test mit acht lokalen Treffern entfielen zwei Indeed-Links,
eine Sammelseite und ein doppelter Link. Unter den vier verbliebenen Hinweisen
blieb der Arbeitsort bei einem unbekannt. Das Wort „Kunden“ mit dem Ortsnamen
im Text reicht als Beleg nicht aus.

### Linux-Paket 0.3.0

Am 27.12.2026 wurde im [entpackten Linux-Programm](https://github.com/justStellaxo/Job-FAInder/actions/runs/52174632261/job/161338671918)
ein früheres Suchprofil mit „Rust Developer, Python“ und „Berlin“
geöffnet. Unter **Einstellungen** war eine lokale Testadresse für
SearXNG eingetragen. Das Fenster lief in einer eigenen Umgebung ohne
Internetzugang. Der erste Klick auf **Live suchen** machte Rolle und
Region verbindlich. Beide Angaben waren nach dem Neustart noch aktiv.
Die Adresse der Gegenstelle blieb auf die Sitzung beschränkt.

Der lokale Server erhielt zwei Anfragen mit je einer Rolle, „Berlin“,
dem Hinweis auf Einzelanzeigen und den Ausschlüssen für Indeed. Der
Lebenslauftext wurde nicht übertragen. Der Verlauf meldete zwölf
geladene Hinweise auf zwei Seiten, je eine Seite pro Rolle.

| Prüfung | Zahl | Beispiele |
| --- | ---: | --- |
| Ohne passende Einzelanzeige | 5 | Zwei direkte Indeed-Links, ein verpackter Indeed-Link und zwei Ergebnislisten |
| Doppelt | 1 | Zwei Ausschnitte mit derselben Adresse für „Rust Developer“ |
| Arbeitsort außerhalb der Zielregion | 2 | München mit Berliner Kunden und Hamburg mit Remote-Möglichkeit |
| Ungeklärter Ort | 1 | Nur Kunden in Berlin genannt |
| Andere Rolle | 1 | Java Developer in Berlin |
| Übernommen | 2 | Rust Developer in Berlin und Python Engineer mit dem Ortsfeld „Arbeitsort: Berlin“ |

Beide Suchhinweise waren nach dem Neustart mit dem Arbeitsort Berlin
gespeichert. Die Datenbankprüfung bestand und es gab keinen
Bewerbungsversuch. Dies war eine Gegenprobe mit erfundenen Daten.
Die Stichprobe mit öffentlichen Suchmaschinen steht darüber.

### Frühere Versionsabfragen

Der Versionsvergleich gegen die öffentliche GitHub-API meldete korrekt,
dass noch keine veröffentlichte Version vorhanden war. Nach der Freigabe
von v0.1.0 erkannte derselbe Test die Version als aktuell.
Am 27.12.2026 bestätigte `live_version_check` nach der
[Freigabe von v0.1.2](rust-abnahme.md#012-als-öffentliche-vorabversion)
„Version 0.1.2 ist aktuell.“ Der Entwurf v0.1.1 erschien in der öffentlichen
Liste nicht.

### Versionsvergleich im Entwicklungsstand vom 27.12.2026

Die Versionssuche startet erst auf Klick. Sie liest anonym die
[öffentlichen Veröffentlichungen bei GitHub](https://docs.github.com/en/rest/releases/releases#list-releases).
Die App prüft die [Hinweise auf weitere Seiten](https://docs.github.com/en/rest/using-the-rest-api/using-pagination-in-the-rest-api)
und fragt ausschließlich dieses Projekt ab. Pro Klick gelten insgesamt
20 Sekunden, 5 MB und höchstens drei Seiten mit je 20 Einträgen.
Ist die Liste unvollständig oder ein Eintrag unverständlich, weist die App
darauf hin. Eine automatische Installation findet nicht statt.

Bei gleicher Versionsnummer hat die reguläre Ausgabe Vorrang vor einer
Vorabversion. Der Vergleich folgt der
[semantischen Versionierung](https://semver.org/lang/de/). Eine von GitHub
als Vorabversion gekennzeichnete Ausgabe bleibt auch ohne Namenszusatz als
solche erkennbar. Ist gleichzeitig eine neuere reguläre Ausgabe verfügbar,
nennt die App beide.

Die Tests `semantic_order_treats_a_final_release_as_newer_than_its_previews`,
`github_flags_and_semver_preview_tags_keep_the_stable_choice_visible`,
`page_cap_and_missing_pagination_cannot_hide_a_later_release` und
`about_panel_shows_the_installed_version_and_never_checks_on_render` prüfen
Reihenfolge, Seitenbegrenzung und den Start per Klick. Der erneute
Live-Test am 27.12.2026 um 08:26 UTC meldete beim Vergleich mit dem
lokalen Stand 0.1.2 „Version 0.1.2 ist aktuell.“

Nach dem Anlegen des [Entwurfs 0.2.0](rust-abnahme.md#020-als-entwurf)
ergab die öffentliche Abfrage um 12:56 UTC weiterhin nur 0.1.2 und 0.1.0.
Der optimierte Test `live_version_check` aus dem Paketstand meldete
„Version 0.2.0 ist aktuell.“ Damit bot die App für die lokal installierte
neuere Fassung keinen Wechsel zur älteren öffentlichen Version an.

Nach der [Freigabe von 0.2.0](rust-abnahme.md#020-als-öffentliche-vorabversion)
am selben Tag um 18:51 UTC enthielt die öffentliche Liste 0.2.0, 0.1.2
und 0.1.0 mit jeweils sechs Dateien. Der Entwurf 0.1.1 blieb verborgen.
Der erneute Test aus 0.2.0 meldete „Version 0.2.0 ist aktuell.“

## Externe Links für Deutschland, Österreich und die Schweiz

Die automatischen Tests prüfen alle [116 Portale](portale.md) auf HTTPS, Zuordnung zur Hostliste
und Ausschluss vom automatischen Abruf der App. Für die fünf damals offenen Adressen
aus dem [Arbeitsplan](aufgaben.md) wurden die erzeugten Links mit öffentlichen
Suchindex-Einträgen oder dem HTTP-Status einer HEAD-Anfrage verglichen.
Die Suchbegriffe waren „Software Engineer“ und „Berlin“. Es wurden keine
Portal-Stellenlisten automatisiert eingelesen.

| Portal | Ergebnis |
| --- | --- |
| [StepStone](https://www.stepstone.de/jobs/software-engineer/in-berlin) | Die erzeugte Adresse entspricht dem öffentlichen Indexeintrag. Auch das Format für [Köln](https://www.stepstone.de/jobs/koch/in-k%C3%B6ln) stimmt. Kein Abruf der Portalseite. |
| [English Jobs](https://www.englishjobs.de/search?q=Software+Engineer+in+Berlin) | HTTP 302 zum [Suchziel](https://www.englishjobs.de/in/berlin/Software_Engineer), dort HTTP 200. Ort und Titel blieben erhalten. |
| [hokify](https://hokify.at/) | Startseite mit HTTP 200 erreichbar. Suche von Hand. |
| [meinestadt.de](https://jobs.meinestadt.de/) | Startseite im öffentlichen Suchindex. HEAD mit HTTP 403 abgelehnt. Aufruf im normalen Browser bleibt zu prüfen. |
| Welcome to the Jungle | HEAD mit HTTP 403 abgelehnt. Seit 0.1.1 aus der Auswahl entfernt. |

Ein HTTP-Status bestätigt keine sichtbaren Suchergebnisse. Nach einer Ablehnung
erfolgte kein weiterer automatischer Abruf des Portals.

## Wiederholung

Die Live-Tests sind im normalen Testlauf deaktiviert. Der Quellentest greift
direkt auf die Schnittstellen zu. Wegen des Abrufabstands von Remotive vor
einer Wiederholung des gesamten Quellentests mindestens sechs Stunden warten.

```sh
cargo test --locked sources::
cargo test --locked live_sources -- --ignored --nocapture
cargo test --locked live_job_page -- --ignored --nocapture
cargo test --locked live_lever_eu_page -- --ignored --nocapture
```
