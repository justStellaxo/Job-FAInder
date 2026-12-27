# Externe Stellenportale

Stand 27.12.2026. Unter „Weitere Portale im Browser öffnen“ stehen 116 Portale
in sieben Gruppen. Ein Klick öffnet den gewählten Link im Browser. Die App ruft weder
Trefferlisten noch eingefügte Anzeigenlinks dieser Portale ab. Die Portale erhöhen
die Auswahl für die eigene Recherche. Für automatische Treffer sind die
[Suchquellen](quellenpruefung.md) zuständig.

- 20 Links können Suchbegriffe übergeben. Je nach Portal enthält die Adresse den
  gewählten Zieltitel und gegebenenfalls den gewählten Ort. Der Browser übermittelt diese
  Angaben beim Öffnen.
- 96 Links mit Stern führen zu einer festen Seite. Dort den Suchbegriff selbst
  eingeben. Bei Remote-Stellen auch den zulässigen Wohnort und die Zeitzone prüfen.

## Was die Webprüfung belegt

Die Prüfung stützt sich auf die Seiten der Betreiber und öffentliche Suchindexeinträge.
Ein Eintrag bestätigt die Zieladresse. Eine Anmeldung, ein Bezahlzugang oder die
tatsächliche Trefferzahl wurden nicht getestet. Die automatischen Tests prüfen die Adressen offline
auf HTTPS, eindeutige Namen, Gruppierung und Zuordnung zur externen Hostliste.

| Portal | Ergebnis |
| --- | --- |
| StepStone Deutschland | Suchpfade für [Software Engineer in Berlin](https://www.stepstone.de/jobs/software-engineer/in-berlin) und [Pflege in Köln](https://www.stepstone.de/jobs/pflege/in-k%C3%B6ln) bestätigt. Ohne Titel führt der Link zur [Stellenübersicht](https://www.stepstone.de/jobs). |
| StepStone Österreich | Neu mit Suche nach [Software Engineer in Wien](https://www.stepstone.at/jobs/software-engineer/in-wien), [Pflege in Graz](https://www.stepstone.at/jobs/pflege/in-graz) oder [nur nach Titel](https://www.stepstone.at/jobs/software-engineer). |
| English Jobs | [Beispiel mit Titel und Ort](https://www.englishjobs.de/search?q=Software+Engineer+in+Berlin) beibehalten. Die [Quellenprüfung](quellenpruefung.md) bestätigt eine Weiterleitung auf die passende Suchadresse. |
| [Startup Jobs](https://startup.jobs/) | Ersetzt Welcome to the Jungle, dessen Bedingungen eine Genehmigung für Links verlangen. [Startup Jobs](https://startup.jobs/terms) bleibt ein externer Link. |
| [meinestadt.de](https://jobs.meinestadt.de/) und [hokify](https://hokify.at/) | Beide Einstiege sind als Jobbörsen im Web auffindbar. Die Suchfelder werden dort von Hand ausgefüllt. |

### Prüfung aller Gruppen

- [Deutschland, Ausbildung und Fachportale](de-portalpruefung.md)
- [Österreich, Schweiz und Liechtenstein](dach-portalpruefung.md)
- [Internationale und Remote-Angebote](international-portalpruefung.md)

Seit 0.1.1 folgt Jobware dem Suchpfad für [Titel und Ort](https://www.jobware.de/jobs--fuer-software--in-berlin).
Randstad erhält [nur den Titel](https://www.randstad.de/jobs/q-software/).
NoDesk und Glassdoor öffnen die jeweilige Startseite. Die Stadt Wien, Job Watch
und Job4You führen direkt zur Suchmaske.

## Hinweise zur Nutzung

Eine öffentlich sichtbare Stelle ist kein Nachweis für eine Erlaubnis zum
automatisierten Abruf. In der [Quellenliste](../native/sources/policy.rs) sind
die Portale als „Nur extern“ eingetragen. Die folgenden Betreiberhinweise wurden
zusätzlich geprüft.

- [willhaben, Abschnitte 1 und 2](https://www.willhaben.at/iad/nutzungsbedingungen)
  verlangt Volljährigkeit und untersagt Kopien ohne Zustimmung, ausdrücklich auch per Crawler.
- [jobup.ch, Abschnitt 7](https://www.jobup.ch/en/terms/) schließt automatisches Auslesen aus.
  Dasselbe gilt für [jobs.ch](https://www.jobs.ch/en/terms/).
- [jobagent.ch, Abschnitt 8.5](https://www.jobagent.ch/ueber-jobagent/agb)
  verlangt zum Kopieren und Verbreiten der Inhalte die Zustimmung der Rechteinhaber.
- [Working Nomads](https://www.workingnomads.com/terms-and-conditions) führt
  exklusive Angebote für zahlende Stellensuchende auf.

- [Remote.com](https://remote.com/jobs) hat seine Stellenbörse eingestellt.
  Seit 0.1.1 führt der Eintrag stattdessen zu [Jobspresso](https://jobspresso.co/remote-work/).
  Die [Nutzungsbedingungen](https://jobspresso.co/terms-and-conditions/) beschränken
  die Ansicht auf vorübergehende persönliche, nicht gewerbliche Nutzung.

Die [ergänzende Prüfung](zugriffsregeln.md) dokumentiert die 94 bisher offenen
Zugriffsregeln. In 40 Fällen verlinkt die App direkt auf Hinweise des Anbieters.
Wo keine belastbare Freigabe erkennbar ist, verlinkt sie auf die eigene Regel
mit der jeweiligen Fundstelle. Alle 116 Angebote öffnen sich nur auf Klick.
Maßgeblich sind die Bedingungen des jeweiligen Anbieters.

## 84 neue Zielseiten für die manuelle Suche

Zusammen mit der Suche auf StepStone Österreich ergeben sich 85 neue Portal-Links.
Die folgenden Links führen jeweils direkt zum Anbieter.

### Deutschland

| Bereich | Zielseiten |
| --- | --- |
| Bund und öffentlicher Dienst | [Karriere Bund](https://karriere.bund.de/), [Jobs beim Staat](https://www.jobs-beim-staat.de/), [Karriereportal Berlin](https://www.berlin.de/karriereportal/) |
| Internationale Fachkräfte | [Make it in Germany](https://www.make-it-in-germany.com/de/arbeiten-in-deutschland/jobboerse), [Jobs in Berlin](https://jobsinberlin.eu/) |
| Weitere Stellenbörsen | [Karriere Südwestfalen](https://www.karriere-suedwestfalen.de/), [jobstimme](https://www.jobstimme.de/), [Jobbörse-direkt](https://www.jobboerse-direkt.de/) |

### Einstieg und Ausbildung

| Bereich | Zielseiten |
| --- | --- |
| Ausbildungsplätze | [Ausbildung.de](https://www.ausbildung.de/), [Azubiyo](https://www.azubiyo.de/), [AUBI-plus](https://www.aubi-plus.de/) |
| Praktika und Berufseinstieg | [Praktikum.info](https://www.praktikum.info/), [Absolventa](https://www.absolventa.de/jobs) |
| Studierende | [StudentJob DE](https://www.studentjob.de/), [jobmensa](https://www.jobmensa.de/), [stellenwerk](https://www.stellenwerk.de/) |

### Fachportale

| Bereich | Zielseiten |
| --- | --- |
| IT und Entwicklung | [GermanTechJobs](https://germantechjobs.de/), [DEVjobs.de](https://devjobs.de/jobs/search), [heise jobs](https://jobs.heise.de/), [Golem Jobs](https://jobs.golem.de/) |
| Technikeinstieg und Start-ups | [get in IT](https://www.get-in-it.de/), [get in Engineering](https://www.get-in-engineering.de/), [Berlin Startup Jobs](https://berlinstartupjobs.com/) |
| Medizin und Pflege | [Ärztestellen](https://aerztestellen.aerzteblatt.de/de/stellen), [praktischArzt](https://www.praktischarzt.de/), [Pflegia](https://www.pflegia.de/) |
| Handwerk, Gastronomie und Recht | [HandwerkerStellen](https://www.handwerkerstellen.de/), [HOGAPAGE](https://www.hogapage.de/jobs/), [TalentRocket](https://www.talentrocket.de/) |
| Umwelt und Soziales | [GoodJobs](https://goodjobs.eu/jobs), [NachhaltigeJobs](https://www.nachhaltigejobs.de/jobs), [JOBVERDE](https://www.jobverde.de/) |

### Österreich

| Bereich | Zielseiten |
| --- | --- |
| Öffentlicher Dienst | [Jobbörse Republik Österreich](https://www.jobboerse.gv.at/), [Stadt Wien](https://jobs.wien.gv.at/stellenangebote/) |
| Branchenübergreifend | [willhaben](https://www.willhaben.at/jobs/), [DER STANDARD Jobs](https://jobs.derstandard.at/), [METAJob](https://www.metajob.at/), [jobswype](https://www.jobswype.at/) |
| IT und englischsprachige Stellen | [DEVjobs.at](https://devjobs.at/jobs/search), [itstellen.at](https://www.itstellen.at/), [English Jobs AT](https://englishjobsearch.at/) |
| Lehre und Studium | [Lehrberuf.info](https://www.lehrberuf.info/), [Lehrlingsportal](https://www.lehrlingsportal.at/), [StudentJob AT](https://www.studentjob.at/), [Unijobs](https://www.unijobs.at/) |
| Regionale Angebote | [jobwald.at](https://www.jobwald.at/), [salzburgerjobs.at](https://www.salzburgerjobs.at/), [tirolerjobs.at](https://www.tirolerjobs.at/) |
| Regionale Angebote | [steirerjobs.at](https://www.steirerjobs.at/), [wienerjobs.at](https://www.wienerjobs.at/), [ländlejob.at](https://www.laendlejob.at/) |

### Schweiz und Liechtenstein

| Bereich | Zielseiten |
| --- | --- |
| Öffentlicher Dienst | [Stellenportal Bund CH](https://jobs.admin.ch/?lang=de), [publicjobs.ch](https://publicjobs.ch/) |
| Branchenübergreifend | [jobagent.ch](https://www.jobagent.ch/), [Jobwinner](https://www.jobwinner.ch/de/), [English Jobs CH](https://englishjobsearch.ch/) |
| Lehre und Studium | [Yousty](https://www.yousty.ch/de-CH/lehrstellen), [StudentJob CH](https://www.studentjob.ch/) |
| IT, Medizin, Gastronomie und Uhrenbranche | [SwissDevJobs](https://swissdevjobs.ch/), [medicjobs.ch](https://www.medicjobs.ch/), [Gastrojob](https://www.gastrojob.ch/), [Job Watch](https://www.jobwatch.ch/offres/recherche) |
| Regionale Angebote | [ostjob.ch](https://www.ostjob.ch/job/alle-jobs), [zentraljob.ch](https://www.zentraljob.ch/job/alle-jobs), [Liechtensteinjobs](https://www.liechtensteinjobs.li/job/alle-jobs), [Job4You](https://www.job4you.ch/jobsuche) |

### International

| Bereich | Zielseiten |
| --- | --- |
| Forschung und EU | [EURAXESS](https://euraxess.ec.europa.eu/jobs/search), [EU Careers](https://eu-careers.europa.eu/jobs_en), [EuroBrussels](https://www.eurobrussels.com/) |

### Remote

| Bereich | Zielseiten |
| --- | --- |
| Deutschsprachige Angebote | [RemoteJobs.de](https://www.remotejobs.de/), [Remotely.de](https://www.remotely.de/) |
| Europa und europäische Zeitzonen | [EU Remote Jobs](https://euremotejobs.com/), [Euro Remote](https://euroremotejobs.com/) |
| International | [Working Nomads](https://www.workingnomads.com/jobs), [NoDesk](https://nodesk.co/), [Remote.co](https://remote.co/remote-jobs), [Remote.io](https://remote.io/remote-jobs) |
| International | [Jobspresso](https://jobspresso.co/remote-work/), [Remote Rocketship](https://www.remoterocketship.com/), [RemoteFront](https://www.remotefront.com/), [Real Work From Anywhere](https://www.realworkfromanywhere.com/) |
| International | [Jobgether](https://jobgether.com/remote-jobs), [RemoteJobs.org](https://remotejobs.org/), [FlexJobs](https://www.flexjobs.com/remote-jobs) |
