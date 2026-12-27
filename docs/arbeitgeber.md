# Arbeitgeber direkt auswählen

Unter **Suche → Arbeitgeber wählen** stehen in 0.2.0
88 Arbeitgeber. Die Suche nach Namen und Branchen funktioniert lokal. Mehrere
Wörter lassen sich kombinieren. „oebb bahn“ findet beispielsweise die ÖBB.
Erst ein Klick auf eine Firma fragt deren Stellenliste ab und fügt sie bei
Erfolg dem aktuellen Profil hinzu. Weitere Firmen lassen sich per Karriereadresse
ergänzen.

Fehlt der Firmenname in der Antwort, verwendet die App den Namen aus dem
Verzeichnis. Bei Lever, Lever EU, Ashby, Personio und Pinpoint kannst du
unter **Suche → Arbeitgeber wählen** einen eigenen Firmennamen ergänzen.
Er gilt für die nächste Suche.

Am 27.12.2026 zwischen 07:12 und 07:14 UTC lieferte der gezielte Test
`live_employer_choices` des Rust-Clients für **alle 88 Arbeitgeber** eine
nicht leere Antwort. Die Anbieter meldeten dabei zusammen **23.909 Stellen
weltweit**. Das ist eine Momentaufnahme vor Länder-, Profil- und
Dublettenfiltern. Der Test prüft die Verbindung und eine Beispielstelle
pro Anbieter. Er lädt keine persönlichen Suchbegriffe hoch.

## 38 weitere Arbeitgeber am 27.12.2026

Zwischen 07:08 und 07:10 UTC wurden die öffentlichen Stellenlisten von 45
zusätzlichen Firmen aus der Websuche geprüft. Davon lieferten 38 eine
nicht leere Liste. Sieben XML-Adressen lieferten HTTP 404. Sie sind im
Verzeichnis weggelassen. Für die Zählung wurde pro Anbieter und Firmenkennung
eine öffentliche Liste abgerufen, ohne Anmeldung, Stichwörter oder Profildaten.

Die 38 Listen meldeten **7.319 Einträge weltweit**. In der ersten Antwort
ließen sich jeweils Titel und eindeutige Kennungen für insgesamt **2.086
Einträge** prüfen. Suchfilter, doppelte Stellen, Einträge außerhalb des
Zielorts und zwischenzeitlich geschlossene Stellen können die Zahl
erheblich reduzieren. Bei der regulären Suche lädt die App für SmartRecruiters
höchstens 1.000 Einträge pro Arbeitgeber.

- Für 22 Firmen lieferte die [öffentliche Stellenliste von SmartRecruiters](https://developers.smartrecruiters.com/reference/v1listpostings)
  1.797 Einträge auf den ersten Seiten, davon 761 mit den Ländercodes DE, AT,
  CH oder LI. „Gesamt“ ist die Angabe des Anbieters, „Geprüft“ die Zahl der
  tatsächlich gelesenen Einträge der ersten Seite mit bis zu 100 Stellen.
- 16 Firmen stellten ihre [Personio-Stellenlisten als XML](https://support.personio.de/hc/de/articles/207576365-Einbindung-von-Stellen-in-Personio-in-Ihre-Webseite-via-XML)
  bereit. „Gesamt“ und „Geprüft“ zählen alle 289 Positionen in diesen Dateien.
  Freie Standortangaben wurden nicht in Ländercodes umgerechnet.

| Arbeitgeber und öffentliche Liste | Branche | Plattform | Gesamt | Geprüft |
| --- | --- | --- | ---: | ---: |
| [Alterszentrum Haus Tabea](https://haus-tabea.jobs.personio.de/xml) | Altenpflege | Personio | 17 | 17 |
| [Ardentis](https://api.smartrecruiters.com/v1/companies/Ardentis1/postings?limit=100) | Zahnmedizin | SmartRecruiters | 40 | 40 |
| [Arverio](https://arverio.jobs.personio.de/xml) | Schienenpersonennahverkehr | Personio | 38 | 38 |
| [ASB RV Bergisch Land e.V.](https://asb-rv-bergisch-land.jobs.personio.de/xml) | Pflege und Soziales | Personio | 19 | 19 |
| [A.T.U Auto-Teile-Unger](https://api.smartrecruiters.com/v1/companies/ATUAuto-Teile-Unger/postings?limit=100) | Kfz-Handwerk und Handel | SmartRecruiters | 533 | 100 |
| [Bäckerei Wiesender](https://wiesender.jobs.personio.de/xml) | Bäckerhandwerk und Einzelhandel | Personio | 16 | 16 |
| [Bremer Pflegekreis GmbH & Co. KG](https://bremer-pflegekreis.jobs.personio.de/xml) | Ambulante Pflege | Personio | 7 | 7 |
| [Celsion Bank AG](https://celsion.jobs.personio.de/xml) | Bankwesen | Personio | 5 | 5 |
| [Continental](https://api.smartrecruiters.com/v1/companies/Continental/postings?limit=100) | Automobiltechnik und Kfz-Ausbildung | SmartRecruiters | 539 | 100 |
| [Denzel Gruppe](https://denzel-gruppe.jobs.personio.de/xml) | Autohandel | Personio | 84 | 84 |
| [DRK im Kreis Gütersloh](https://drk.jobs.personio.de/xml) | Ambulante Pflege und Soziales | Personio | 25 | 25 |
| [everience Germany GmbH](https://everience.jobs.personio.de/xml) | IT-Dienstleistungen | Personio | 14 | 14 |
| [INFICON](https://api.smartrecruiters.com/v1/companies/INFICON2/postings?limit=100) | Vakuummesstechnik | SmartRecruiters | 73 | 73 |
| [Intuitive](https://api.smartrecruiters.com/v1/companies/Intuitive/postings?limit=100) | Medizintechnik und Lagerlogistik | SmartRecruiters | 842 | 100 |
| [Kanadevia Inova](https://api.smartrecruiters.com/v1/companies/KanadeviaInova/postings?limit=100) | Anlagenbau und Umwelttechnik | SmartRecruiters | 192 | 100 |
| [Konecranes](https://api.smartrecruiters.com/v1/companies/Konecranes/postings?limit=100) | Kran- und Hafentechnik | SmartRecruiters | 405 | 100 |
| [Kronospan](https://api.smartrecruiters.com/v1/companies/Kronospan/postings?limit=100) | Holzwerkstoffe und Betriebstechnik | SmartRecruiters | 386 | 100 |
| [Lebenszeit Pflege GmbH](https://lebenszeit-pflege.jobs.personio.de/xml) | Häusliche Intensivpflege | Personio | 25 | 25 |
| [montamo GmbH](https://api.smartrecruiters.com/v1/companies/MontamoGmbH/postings?limit=100) | Elektrohandwerk und Montage | SmartRecruiters | 19 | 19 |
| [NUSSLI Group](https://nussli.jobs.personio.de/xml) | Veranstaltungsbau | Personio | 20 | 20 |
| [ÖBB-Business Competence Center GmbH](https://api.smartrecruiters.com/v1/companies/OBB-BusinessCompetenceCenterGmbH/postings?limit=100) | Bahn und Mobilität | SmartRecruiters | 447 | 100 |
| [Oetiker](https://api.smartrecruiters.com/v1/companies/Oetiker/postings?limit=100) | Verbindungstechnik | SmartRecruiters | 27 | 27 |
| [O-I](https://api.smartrecruiters.com/v1/companies/O-I/postings?limit=100) | Glasindustrie und Betriebstechnik | SmartRecruiters | 148 | 100 |
| [OTTO FUCHS KG](https://api.smartrecruiters.com/v1/companies/OTTOFUCHSKG/postings?limit=100) | Metallverarbeitung und Betriebstechnik | SmartRecruiters | 44 | 44 |
| [Red Bull](https://api.smartrecruiters.com/v1/companies/redbull/postings?limit=100) | Getränke, Sport und Medien | SmartRecruiters | 1170 | 100 |
| [Rivella Group](https://rivella.jobs.personio.de/xml) | Getränke | Personio | 3 | 3 |
| [SBB Cargo Deutschland GmbH](https://api.smartrecruiters.com/v1/companies/SBBCargoDeutschlandGmbH/postings?limit=100) | Schienengüterverkehr und Logistik | SmartRecruiters | 23 | 23 |
| [SMCP](https://api.smartrecruiters.com/v1/companies/SMCP/postings?limit=100) | Mode und Einzelhandel | SmartRecruiters | 514 | 100 |
| [SOMFY Group](https://api.smartrecruiters.com/v1/companies/somfygroup/postings?limit=100) | Antriebstechnik und Lagerlogistik | SmartRecruiters | 168 | 100 |
| [Stiftung Alterswohnen Muttenz](https://alterswohnenmuttenz.jobs.personio.de/xml) | Altenpflege | Personio | 5 | 5 |
| [SWARCO](https://api.smartrecruiters.com/v1/companies/SWARCO/postings?limit=100) | Verkehrstechnik und Elektroausbildung | SmartRecruiters | 161 | 100 |
| [Syngenta Group](https://api.smartrecruiters.com/v1/companies/SyngentaGroup/postings?limit=100) | Pflanzenschutz | SmartRecruiters | 473 | 100 |
| [System Industrie Electronic GmbH](https://sie.jobs.personio.de/xml) | Elektronikentwicklung | Personio | 7 | 7 |
| [Thalia Bücher GmbH](https://api.smartrecruiters.com/v1/companies/ThaliaBcherGmbH1/postings?limit=100) | Buchhandel und Einzelhandel | SmartRecruiters | 389 | 100 |
| [The Prosperity Company AG](https://prosperity.jobs.personio.de/xml) | Versicherungen und Vorsorge | Personio | 2 | 2 |
| [TRI Train Rental GmbH](https://tri-train-rental-gmbh.jobs.personio.de/xml) | Schienenpersonennahverkehr | Personio | 2 | 2 |
| [Vattenfall](https://api.smartrecruiters.com/v1/companies/vattenfall/postings?limit=100) | Energie und Elektrohandwerk | SmartRecruiters | 366 | 100 |
| [Wiegel](https://api.smartrecruiters.com/v1/companies/Wiegel/postings?limit=100) | Metallverarbeitung und Transport | SmartRecruiters | 71 | 71 |

## Vorheriger Stand mit 50 Arbeitgebern

Am 27.12.2026 zwischen 01:07 und 01:09 UTC fand die Rust-App bei jedem der
50 Arbeitgeber mindestens eine verwertbare Stelle. Die Listen meldeten
**16.589 Einträge weltweit** vor Abrufgrenzen, Profilfiltern und Dublettenprüfung.
Die Zahl kann Initiativbewerbungen enthalten. Gegenüber den beiden früheren
Stichproben in den Tabellen meldete Bosch 3.999 statt 4.001 Einträge.

## 20 zusätzliche Arbeitgeber am 27.12.2026

Zwischen 00:50 und 00:51 UTC antworteten alle 20 verlinkten
[öffentlichen SmartRecruiters-Stellenlisten](https://developers.smartrecruiters.com/reference/v1listpostings)
mit HTTP 200. Pro Firma wurde einmal die erste Seite ohne Anmeldung, Suchbegriffe
oder Bewerberdaten geladen. Die Spalte „Weltweit“ enthält die gemeldete
Gesamtzahl (`totalFound`). Alle weiteren Spalten beziehen sich ausschließlich auf
die erste Seite (`content`, maximal 100 Einträge). Jede Anzeige dort hatte eine
innerhalb des Boards eindeutige ID, Titel, Firma und Ort.

Von **1.227 geprüften Einträgen** entfielen laut `location.country` **904 auf
Deutschland, Österreich oder die Schweiz**. Jedes Board enthielt mindestens ein
solches Angebot. Beispiele waren eine Ausbildung in der Industriemechanik in
Pforzheim, ein Arbeitsplatz im Packhaus in Hartl und eine Stelle im Handlöten in
Steinach. Weitere Seiten, Detailtexte und Bewerbungsformulare wurden für diese
Prüfung nicht aufgerufen.

| Arbeitgeber und öffentliche Quelle | Weltweit | Erste Seite | DE | AT | CH |
| --- | ---: | ---: | ---: | ---: | ---: |
| [Ace & Tate](https://api.smartrecruiters.com/v1/companies/AceTate/postings?limit=100) | 40 | 40 | 15 | 0 | 3 |
| [ALPADIA Language Schools](https://api.smartrecruiters.com/v1/companies/AlpadiaLanguageSchoolsSA/postings?limit=100) | 123 | 100 | 9 | 0 | 4 |
| [ATP architekten ingenieure](https://api.smartrecruiters.com/v1/companies/ATParchitekteningenieure/postings?limit=100) | 79 | 79 | 37 | 17 | 22 |
| [Austro Holding](https://api.smartrecruiters.com/v1/companies/AustroHolding/postings?limit=100) | 29 | 29 | 2 | 26 | 0 |
| [BayWa](https://api.smartrecruiters.com/v1/companies/BayWaAG/postings?limit=100) | 784 | 100 | 100 | 0 | 0 |
| [COMPO EXPERT](https://api.smartrecruiters.com/v1/companies/COMPOEXPERTGmbH/postings?limit=100) | 6 | 6 | 6 | 0 | 0 |
| [Deloitte Österreich](https://api.smartrecruiters.com/v1/companies/DeloitteAT/postings?limit=100) | 108 | 100 | 0 | 100 | 0 |
| [DO & CO](https://api.smartrecruiters.com/v1/companies/DOCO1/postings?limit=100) | 278 | 100 | 40 | 41 | 0 |
| [DOL Group](https://api.smartrecruiters.com/v1/companies/DOLGroupGmbH/postings?limit=100) | 9 | 9 | 0 | 9 | 0 |
| [ENERTRAG](https://api.smartrecruiters.com/v1/companies/ENERTRAG/postings?limit=100) | 105 | 100 | 92 | 0 | 0 |
| [G.RAU](https://api.smartrecruiters.com/v1/companies/GRAUGmbHCoKG/postings?limit=100) | 22 | 22 | 22 | 0 | 0 |
| [Gesellschaft für Gesundheit und Pädagogik](https://api.smartrecruiters.com/v1/companies/GesellschaftFrGesundheitUndPdagogikMbH/postings?limit=100) | 20 | 20 | 20 | 0 | 0 |
| [Greiner](https://api.smartrecruiters.com/v1/companies/GreinerAG/postings?limit=100) | 33 | 33 | 3 | 16 | 2 |
| [Krombacher](https://api.smartrecruiters.com/v1/companies/Krombacher/postings?limit=100) | 67 | 67 | 66 | 0 | 0 |
| [METRO/MAKRO](https://api.smartrecruiters.com/v1/companies/METROMAKRO/postings?limit=100) | 1470 | 100 | 17 | 2 | 0 |
| [Rhein Group](https://api.smartrecruiters.com/v1/companies/RheinGroup/postings?limit=100) | 131 | 100 | 100 | 0 | 0 |
| [Swissquote](https://api.smartrecruiters.com/v1/companies/Swissquote/postings?limit=100) | 48 | 48 | 0 | 0 | 39 |
| [Umdasch Group](https://api.smartrecruiters.com/v1/companies/UmdaschGroup/postings?limit=100) | 216 | 100 | 6 | 40 | 1 |
| [Variosystems](https://api.smartrecruiters.com/v1/companies/VariosystemsAG/postings?limit=100) | 48 | 48 | 2 | 0 | 19 |
| [Werner & Mertz](https://api.smartrecruiters.com/v1/companies/WernerMertzGmbH/postings?limit=100) | 26 | 26 | 18 | 8 | 0 |
| **Summe** | **3.642** | **1.227** | **555** | **259** | **90** |

Die Listen von SmartRecruiters enthalten keinen Volltext. Bei einer Suche lädt
die App höchstens zehn Seiten je Board. Von den 1.470 gemeldeten Einträgen bei
METRO/MAKRO wären somit höchstens 1.000 abrufbar. Die App zeigt die Kürzung im
Protokoll an. Die Verteilung der Länder kann auf weiteren Seiten abweichen.

## 30 bisherige Arbeitgeber am 26.12.2026

Die damalige Prüfung fand auf der ersten Seite jeder öffentlichen Schnittstelle
mindestens eine verwertbare Stelle. Die Tabelle nennt den gemeldeten Gesamtbestand
oder, ohne Gesamtangabe, die Anzahl geladener Einträge. Zusammen meldeten die Boards
**12.949 Einträge weltweit**, davon 3.576 bei den zehn in 0.1.1 ergänzten Anbietern.

| Arbeitgeber und öffentliche Quelle | Plattform | Gemeldete Stellen |
| --- | --- | ---: |
| [Artemed](https://api.smartrecruiters.com/v1/companies/ArtemedSE/postings?limit=100) | SmartRecruiters | 383 |
| [Bosch](https://api.smartrecruiters.com/v1/companies/BoschGroup/postings?limit=100) | SmartRecruiters | 4001 |
| [Breuninger](https://api.smartrecruiters.com/v1/companies/ebreuningergmbhco/postings?limit=100) | SmartRecruiters | 146 |
| [Contentful](https://boards-api.greenhouse.io/v1/boards/contentful/jobs?content=true) | Greenhouse | 12 |
| [Contilia](https://api.smartrecruiters.com/v1/companies/Contilia1/postings?limit=100) | SmartRecruiters | 251 |
| [Drees & Sommer](https://api.smartrecruiters.com/v1/companies/DreesSommerSE/postings?limit=100) | SmartRecruiters | 1360 |
| [European Homecare](https://api.smartrecruiters.com/v1/companies/EuropeanHomecareGmbH/postings?limit=100) | SmartRecruiters | 27 |
| [Flink](https://api.smartrecruiters.com/v1/companies/Flink3/postings?limit=100) | SmartRecruiters | 105 |
| [GetYourGuide](https://jobs.ashbyhq.com/GetYourGuide) | Ashby | 76 |
| [H&M Group](https://api.smartrecruiters.com/v1/companies/HMGroup/postings?limit=100) | SmartRecruiters | 1395 |
| [Hazelcast](https://hazelcast.pinpointhq.com/) | Pinpoint | 4 |
| [JYSK](https://api.smartrecruiters.com/v1/companies/JYSK/postings?limit=100) | SmartRecruiters | 2806 |
| [Lingoda](https://careersforyou.pinpointhq.com/) | Pinpoint | 19 |
| [McDonald’s Österreich](https://api.smartrecruiters.com/v1/companies/McDonaldsOesterreich/postings?limit=100) | SmartRecruiters | 338 |
| [Motel One](https://api.smartrecruiters.com/v1/companies/MotelOne/postings?limit=100) | SmartRecruiters | 104 |
| [Netlight](https://jobs.lever.co/netlight) | Lever | 42 |
| [Octopus Energy](https://jobs.lever.co/octoenergy) | Lever | 162 |
| [Personio](https://personio.jobs.personio.de/) | Personio | 68 |
| [REWE International](https://api.smartrecruiters.com/v1/companies/REWEInternationalDienstleistungsgesellschaftmbH/postings?limit=100) | SmartRecruiters | 145 |
| [Robert Bosch Krankenhaus](https://api.smartrecruiters.com/v1/companies/RobertBoschKrankenhausGmbH/postings?limit=100) | SmartRecruiters | 129 |
| [Schnellecke Logistics](https://api.smartrecruiters.com/v1/companies/SchnelleckeLogistics/postings?limit=100) | SmartRecruiters | 42 |
| [Sika](https://api.smartrecruiters.com/v1/companies/SikaAG/postings?limit=100) | SmartRecruiters | 678 |
| [softgarden](https://softgarden.career.softgarden.de/) | softgarden | 3 |
| [SR Technics](https://api.smartrecruiters.com/v1/companies/SRTechnicsSwitzerlandLtd/postings?limit=100) | SmartRecruiters | 16 |
| [Stäubli](https://api.smartrecruiters.com/v1/companies/StaubliGroup/postings?limit=100) | SmartRecruiters | 141 |
| [Swiss Medical Network](https://api.smartrecruiters.com/v1/companies/SwissMedicalNetwork1/postings?limit=100) | SmartRecruiters | 117 |
| [Unzer](https://jobs.eu.lever.co/unzer) | Lever EU | 11 |
| [Vitos](https://api.smartrecruiters.com/v1/companies/VitosgGmbH/postings?limit=100) | SmartRecruiters | 311 |
| [WAREMA](https://api.smartrecruiters.com/v1/companies/WAREMARenkhoffSE/postings?limit=100) | SmartRecruiters | 50 |
| [Xeneta](https://xeneta.pinpointhq.com/) | Pinpoint | 7 |

Die Links dienen der Kontrolle, einige liefern JSON oder XML. Bei [Pinpoint](boards.md)
meldete der abschließende Test des sprachunabhängigen Feeds ebenfalls 19 Stellen.
Die Regeln je Plattform stehen in der App unter **Regeln und Obergrenzen der Quellen**.
Die Vorschläge sind keine Empfehlung oder Kooperation mit einem Arbeitgeber.

## Prüfung wiederholen

Dieser Test ruft die erste Seite aller 88 Stellenlisten ab. Er übermittelt keine
Suchbegriffe oder Bewerberdaten.

```sh
cargo test --locked live_employer_choices -- --ignored --nocapture
```
