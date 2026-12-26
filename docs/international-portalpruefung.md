# Internationale und Remote-Stellenportale

Stand 26.12.2026. Bei 22 der 24 aktuellen Ziele war eine Stellenliste,
Suchmaske oder Navigation zur Suche sichtbar. Bei EURES und Google Jobs
blieb die konkrete Suchansicht offen. Geprüft wurden öffentliche Seiten ohne
eigene Suchbegriffe, Anmeldung, Zahlung oder Bewerbung. Die Übergabe von
Suchbegriffen wurde bei keinem Portal getestet.

JobFINDER öffnet diese [Portal-Links](../native/sources/portals.rs) nur auf
Klick im Browser. Die Angaben zu den Bedingungen beziehen sich auf die
manuelle Stellensuche. Eine sichtbare Liste allein belegt keine Erlaubnis
zum automatischen Abruf.

## International

| Portal | Status der manuellen Suche | Bedingungen und Grenzen |
| --- | --- | --- |
| [EURES](https://europa.eu/eures/portal/jv-se/search?lang=de) | Offen. Nur Ladeanzeige, auch `keywordsEverywhere` ungeprüft. | Die [Portalbedingungen](https://eures.europa.eu/data-protection-statements/data-protection-statement-and-specific-terms-and-conditions-use-eures-portal-services_en) beschreiben die Stellensuche und Protokollierung zur Erkennung von Crawlern. |
| [Google Jobs](https://www.google.com/search) | Offen. Ohne Eingabe erscheint Google. Der [Stellenfilter](https://support.google.com/websearch/answer/7498276?hl=de) ist dokumentiert, `udm=8` blieb unbestätigt. | Die [Nutzungsbedingungen](https://policies.google.com/terms?hl=de) untersagen automatisierte Zugriffe entgegen maschinenlesbaren Vorgaben. |
| [Startup Jobs](https://startup.jobs/) | Geeignet. Suche nach Beruf, Firma und Ort, Filter für Remote und Hybrid. | [Bedingungen](https://startup.jobs/terms) untersagen das Auslesen der Website. Für API und RSS gelten gesonderte Regeln. |
| [JobTeaser](https://www.jobteaser.com/de/job-offers) | Geeignet. Deutsche Suchmaske und Angebote nach Sprachweiterleitung. Parameter `query` ungeprüft. | Die [Nutzungsbedingungen, S. 1](https://www.jobteaser.com/de/about/terms-for-members) untersagen automatische Datenextraktion. |
| [Glassdoor](https://www.glassdoor.de/) | Geeignet über die Startseite. Unter `/Job/index.htm` waren Suchfelder sichtbar. Der frühere Pfad `/Job/jobs.htm` ließ sich nicht öffnen. | Nutzungsbedingungen unter `/about/terms`, Verbotsliste Nr. 16–17. Datenextraktion und direkte Unterseitenlinks erfordern grundsätzlich Zustimmung. |
| [Y Combinator](https://www.ycombinator.com/jobs) | Geeignet. Stellen bei Start-ups sichtbar. | [Nutzungsbedingungen](https://www.ycombinator.com/legal) untersagen Scraping ohne ausdrückliche Genehmigung. |
| [EURAXESS](https://euraxess.ec.europa.eu/jobs/search) | Geeignet. Filter für Land, Forschungsfeld und Angebotsart. Auch Förderangebote enthalten. | Der portalspezifische Rechtshinweis war nicht abrufbar. Die [EU-Kommission](https://commission.europa.eu/legal-notice_en) weist auf Rechte Dritter hin. |
| [EU Careers](https://eu-careers.europa.eu/jobs_en) | Geeignet. EU-Stellen mit Suchfeld und Filtern. | Der [EU-Rechtshinweis](https://european-union.europa.eu/legal-notice_en) nimmt fremde Inhalte von einer pauschalen Weiterverwendung aus. |
| [EuroBrussels](https://www.eurobrussels.com/) | Geeignet. Titel- und Ortssuche für EU-nahe Stellen. | [Anzeigenbedingungen](https://www.eurobrussels.com/job_ad_terms_and_conditions) betreffen Inserenten. Für Bewerber sind [Datenschutzhinweise](https://www.eurobrussels.com/privacy_policy) belegt. |

## Remote

| Portal | Status der manuellen Suche | Bedingungen und Grenzen |
| --- | --- | --- |
| [RemoteJobs.de](https://www.remotejobs.de/) | Geeignet. Stichwortsuche und Stellenliste. | Die [AGB](https://www.remotejobs.de/info/agb) regeln die Anzeigenbuchung. Eigene Bewerberbedingungen blieben offen. |
| [Remotely.de](https://www.remotely.de/) | Geeignet. Kostenlose Suche und Filter. | Die [Anbieterhilfe](https://www.remotely.de/antworten/wie-funktioniert-remotely-de) nennt ein optionales Premium-Abo. Eigene Bewerberbedingungen blieben offen. |
| [EU Remote Jobs](https://euremotejobs.com/) | Geeignet. Suche nach Stichwort, Standort und Technologien. | [Bedingungen, § 10](https://euremotejobs.com/tos/) erlauben die individuelle Stellensuche und untersagen auch das manuelle Extrahieren und Kopieren. |
| [Euro Remote](https://euroremotejobs.com/) | Geeignet. Auswahlliste für Märkte mit DACH-Angeboten. | [Datenschutzhinweise](https://euroremotejobs.com/privacy-policy/) im Suchindex belegt. Keine separaten Nutzungsbedingungen gefunden. |
| [Working Nomads](https://www.workingnomads.com/jobs) | Geeignet. Einstieg nach Ort, Tätigkeit und Erfahrungsstufe. | Die [Bedingungen](https://www.workingnomads.com/terms-and-conditions) unterscheiden Zugänge nach Abo und untersagen die Nutzung für Konkurrenzprodukte. |
| [NoDesk](https://nodesk.co/) | Geeignet über „Find a job“ auf der Startseite. | „Terms of Use“ im Seitenfuß, Abschnitte 4 und 11. Private Nutzung, Verlinkung nur auf die Startseite. |
| [Remote.co](https://remote.co/remote-jobs) | Geeignet. Titel- und Ortssuche sowie Berufsfelder. | [Bedingungen](https://remote.co/tos) nennen Abos und untersagen Scraping ohne Erlaubnis. |
| [Remote.io](https://remote.io/remote-jobs) | Geeignet. Suchfeld und Stellenliste, darunter auch Hybridstellen. | [Nutzungsbedingungen](https://remote.io/legal/terms) verlinkt, im Prüfwerkzeug ohne lesbaren Regeltext. |
| [Jobspresso](https://jobspresso.co/remote-work/) | Geeignet. Stichwortsuche und Kategorien. | Die [Bedingungen](https://jobspresso.co/terms-and-conditions/) beschränken die Ansicht auf vorübergehende persönliche, nicht gewerbliche Nutzung. |
| [Remote Rocketship](https://www.remoterocketship.com/) | Geeignet. Einstieg nach Stellenart, Umfang ohne Abo offen. | Die [Bedingungen](https://www.remoterocketship.com/terms/) untersagen Scraping und automatisierte Browsersitzungen. |
| [RemoteFront](https://www.remotefront.com/) | Geeignet. Suche nach Titel, Kenntnissen und Firma. | [Bedingungen](https://www.remotefront.com/terms-of-service) verlangen rechtmäßige Nutzung und vertrauliche Behandlung der Anmeldelinks. |
| [Real Work From Anywhere](https://www.realworkfromanywhere.com/) | Geeignet. Weltweite Angebote nach Berufsfeld. | [Datenschutzhinweise](https://www.realworkfromanywhere.com/privacy) belegt. Keine separaten Nutzungsbedingungen gefunden. |
| [Jobgether](https://jobgether.com/remote-jobs) | Geeignet. Suchfelder für Stichwort und Ort. | Die [Bedingungen, Abschnitt 2.1](https://jobgether.com/terms-of-use) verlangen für die Plattform ein kostenloses persönliches Konto. Premium ist gesondert geregelt. |
| [RemoteJobs.org](https://remotejobs.org/) | Geeignet. Filter für Beruf und Wohnort. | Die [Bedingungen](https://remotejobs.org/terms) verbieten das Umgehen von Zugangssperren und Abruflimits. Bei externen Bewerbungen gelten weitere Regeln. |
| [FlexJobs](https://www.flexjobs.com/remote-jobs) | Geeignet. Weiterleitung zur Kategorienseite mit Titel- und Ortssuche. Vollzugriff ungeprüft. | [Bedingungen](https://www.flexjobs.com/termsofuse.aspx) untersagen Scraping ohne Genehmigung. |

## Ersetzte Ziele

- [Remote.com](https://remote.com/jobs) hat die Stellenbörse laut
  [Betreiberhinweis](https://support.remote.com/platform/remote-recruit/recruit-and-remote-jobs-are-closing-what-you-need-to-know)
  geschlossen. Jobspresso ersetzt den Eintrag.
- Welcome to the Jungle zeigte eine funktionierende Suche. Abschnitt 20
  „Linking“ der Bedingungen unter `www.welcometothejungle.com/en/pages/terms`
  verlangt eine Genehmigung für die Verlinkung. Startup Jobs ersetzt den Eintrag.
