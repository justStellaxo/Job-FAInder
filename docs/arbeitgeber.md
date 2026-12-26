# Arbeitgeber direkt auswählen

Unter **Stellen suchen → Arbeitgeber auswählen** stehen 30 Vorschläge aus Handel,
Industrie, Pflege, Gastronomie, Bildung, Logistik, Energie und IT. Die Liste
selbst ist lokal. Erst ein Klick prüft das gewählte Board und fügt es bei Erfolg
dem aktuellen Profil hinzu. Andere Firmen lassen sich weiterhin per Adresse ergänzen.

Am 26.12.2026 lieferte jede der folgenden öffentlichen Schnittstellen mindestens eine
verwertbare Stelle. Der Test ruft die erste Seite ab. Die Zahl ist der vom Board
gemeldete Gesamtbestand oder, ohne Gesamtangabe, die Anzahl geladener Einträge.
Zusammen meldeten die Boards 12.949 Stellen, davon 3.576 bei den zehn in 0.1.1
ergänzten Anbietern. Die Zahlen umfassen internationale Angebote. Die App begrenzt beispielsweise
[SmartRecruiters](https://developers.smartrecruiters.com/reference/v1listpostings)
auf 1.000 Stellen je Board und zeigt die Kürzung im Protokoll. Filter und
Dublettenprüfung können die Trefferzahl weiter reduzieren.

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

Einmalige Prüfung ohne Suchbegriffe oder Bewerberdaten mit
`cargo test --locked live_employer_choices -- --ignored --nocapture`.
