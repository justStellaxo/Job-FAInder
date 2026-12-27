# Arbeitgeber direkt auswählen

Unter **Stellen suchen → Arbeitgeber auswählen** stehen 50 Arbeitgeber zur Auswahl.
Der Filter sucht lokal nach Teilen des Namens oder der Branche, etwa „Krombacher“,
„Augenoptik“ oder „Bau“. Erst ein Klick auf einen Arbeitgeber prüft dessen
Stellenliste und fügt sie bei Erfolg dem aktuellen Profil hinzu. Weitere Firmen
lassen sich weiterhin per Karriereadresse ergänzen.

Am 27.12.2026 zwischen 01:07 und 01:09 UTC fand die Rust-App bei jedem der
50 Arbeitgeber mindestens eine verwertbare Stelle. Die Listen meldeten
**16.589 Einträge weltweit** vor Abrufgrenzen, Profilfiltern und Dublettenprüfung.
Die Zahl kann Initiativbewerbungen enthalten. Gegenüber den beiden früheren
Stichproben in den Tabellen meldete Bosch 3.999 statt 4.001 Einträge.

Fehlt der Firmenname in der Antwort, verwendet die App bei diesen 50 Vorschlägen
den Namen aus der Liste. Für weitere Boards ohne Firmenangabe lässt sich unter
**Stellen suchen** ein eigener Name ergänzen. Er gilt für die nächste Suche.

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

Dieser Test ruft die erste Seite aller 50 Boards ab. Er übermittelt keine
Suchbegriffe oder Bewerberdaten.

```sh
cargo test --locked live_employer_choices -- --ignored --nocapture
```
