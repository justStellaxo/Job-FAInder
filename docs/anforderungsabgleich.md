# Anforderungsabgleich mit vergleichbaren Jobfindern

Stand: 24.12.2026. Verglichen wird mit der früheren Python-Version, Commit `0267f08`. **„HEAD“ meint
in diesem Text immer diesen alten Stand**, nicht die Rust-App. Deren Stand steht in
der [Einzelprüfung aller Kriterien](abnahme-kriterien.md),
den [Prüfprotokollen](rust-abnahme.md) und der [Aufgabenliste](aufgaben.md).

## Ergebnis

JobFINDER ist bei belegten Lebenslaufvorschlägen, erklärter Bewertung, lokalem Betrieb
und Einzelfreigabe von Bewerbungen gut aufgestellt. Hinter den verglichenen Diensten
liegt HEAD vor allem bei den Grundlagen der Stellensuche:

1. **Stellendaten sind zu dünn.** Veröffentlichungsdatum, Ablaufdatum, Gehalt,
   Beschäftigungsart und Sprache fehlen im Datenmodell. Filter, Sortierung nach
   Aktualität und „neu seit dem letzten Lauf“ sind deshalb nicht möglich.
2. **Deutsche Anzeigen werden falsch gelesen.** „Homeoffice möglich“ gilt in HEAD
   als Präsenzarbeit. Fähigkeiten außerhalb der IT werden ohne KI nicht erkannt.
3. **Die Websuche braucht Ersatz.** Googles Schnittstelle, einer von drei Anbietern
   in HEAD, endet am 1.1.2027.
4. **Es fehlt der laufende Betrieb.** Geplante Suchen, Hinweise auf neue Stellen,
   Umkreis, Termine, Wiedervorlagen und Datenexport sind nicht vorhanden.

Daraus folgen 9 Anforderungen mit P0, 12 mit P1 und 6 mit P2.

## Methode und Abgrenzung

- **Marktvergleich:** überwiegend Hilfeseiten, Produktseiten, Nutzungsbedingungen und
  Schnittstellendokumentation der Anbieter. Die Dienste wurden nicht mit eigenem Konto
  getestet. Funktionen können je nach Land, Tarif und Gerät abweichen.
- **Code:** aus `git show HEAD:…` gelesen. Mit „ausgeführt“ markierte Befunde wurden
  zusätzlich mit einer entpackten Kopie von HEAD und erfundenen Beispieldaten geprüft.
  Es gab keine Live-Abfragen über JobFINDER und keinen Test der Bewerbungsfunktion.
- **Rust-Migration:** Die native Oberfläche und die SearXNG-Anbindung entstehen parallel
  und sind **nicht bewertet**. Alle Anforderungen gelten für das Ergebnis, unabhängig
  von der Technik. Jede ist dort neu nachzuweisen.
- **Recht:** Hinweise zu Bedingungen und Gesetzen dienen der Planung und sind keine
  Rechtsberatung.

Prioritäten wie im [Umbauplan](archiv/restrukturierungsplan.md):

| Stufe | Bedeutung |
| --- | --- |
| P0 | Ohne diese Punkte sind Ergebnisse falsch, irreführend oder rechtlich riskant |
| P1 | Nötig für die regelmäßige Nutzung und in vergleichbaren Diensten üblich |
| P2 | Nützliche Ergänzung nach stabilem Kern |

## Marktvergleich

### DACH und Europa

| Dienst | Relevante Funktionen | Folgerung |
| --- | --- | --- |
| Bundesagentur für Arbeit | [Filter für Zeitraum, Arbeitszeit, Homeoffice, Zeitarbeit und Umkreis, gespeicherte Suchen, Benachrichtigung](https://www.arbeitsagentur.de/arbeitslos-arbeit-finden/bewerbungstraining/job-finden); [App mit Status, Notizen und Karte](https://play.google.com/store/apps/details?hl=de&id=de.arbeitsagentur.jobboerse) | Maßstab für Filter in Deutschland |
| StepStone | [Job Agent](https://www.stepstone.de/e-recruiting/hr-wissen/recruiting/bewerbung-leicht-gemacht), [Gehaltsplaner](https://www.stepstone.de/gehaltsplaner) | Benachrichtigung und Gehalt sind üblich |
| XING | [KI-Suche, Gehaltsprognose, Wunschgehalt, Suchaufträge](https://help.xing.com/hc/de/articles/31499161470237-Finde-Deinen-neuen-Job-mit-XING), [Umkreissuche](https://help.xing.com/hc/de/articles/31499225329949-Stellenanzeigen-durchsuchen) | Prognose und Arbeitgeberangabe trennen |
| karriere.at | [Job- und Firmen-Alarm](https://www.karriere.at/lp/faqs), [Umkreis, Gehaltsfilter, Merkliste mit Notizen](https://play.google.com/store/apps/details?hl=de_AT&id=at.karriere) | Auch einzelne Firmen beobachten |
| hokify | [Swipe mit Zurückholen, Chatbewerbung ohne Anschreiben](https://hokify.at/karriere/die-funktionen-von-hokify) | Swipe braucht Rückgängig |
| AMS „alle jobs“ | [Mehrere Quellen, Umkreis, Karte, Jobalarm, Barrierefreiheit](https://www.ams.at/jobapp) | Bündelung und Zugänglichkeit |
| jobs.ch | [Bewerbungsstatus](https://www.jobs.ch/de/job-coach/neu-behalte-deine-bewerbungen-auf-jobs-ch-im-blick), [Merkliste behält abgelaufene Inserate](https://www.jobs.ch/de/job-coach/faqs) | Gespeicherte Anzeigen dauerhaft bewahren |
| Job-Room (Schweiz) | [Job-Alert, Merkliste, fünf Arbeitstage Vorsprung für beim RAV Registrierte](https://www.arbeit.swiss/de/stellensuchende/anmeldung-und-registrierung) | Als externes Portal gut sichtbar anbieten |
| EURES | [Rund 2,58 Mio. Stellen](https://europa.eu/eures/portal), [neues Feld für Telearbeit, Konten für Arbeitssuchende entfernt](https://eures.europa.eu/whats-new-eures-portal_en) | Externe Suche ohne Konto |

### International und Bewerbungsverwaltung

| Dienst | Relevante Funktionen | Folgerung |
| --- | --- | --- |
| LinkedIn | [Bis zu 20 Benachrichtigungen, täglich oder wöchentlich](https://www.linkedin.com/help/linkedin/answer/a511279), [Filter nach Datum, Level und Art](https://www.linkedin.com/help/linkedin/answer/a507441/filter-and-sort-job-search-results) | Datum und Beschäftigungsart sind Grundfilter |
| Indeed | [Benachrichtigungen](https://support.indeed.com/hc/en-us/articles/204488890-Starting-Stopping-and-Managing-Job-Alerts), [Gespeichert, Beworben, Interviews, Archiv](https://www.indeed.com/help/job-seekers/articles/205332490-what-is-my-jobs) | Archiv getrennt vom Ergebnis führen |
| Welcome to the Jungle | [Erst Ausschlusskriterien, dann Rangfolge nach Titel und Erfahrung](https://help.welcometothejungle.com/en/what-is-job-matching-) | Muss-Kriterien getrennt vom Score behandeln |
| Teal | [Tracker mit Nachfassdatum, Kontakten und Lebenslauf je Bewerbung](https://help.tealhq.com/en/articles/14435727-how-to-track-your-job-applications), [Abgleich mit der Anzeige](https://www.tealhq.com/tool/resume-job-description-match) | Verschickte Fassung zuordnen |
| Huntr | [Kanban, Kontakte, Interviews, Karte](https://huntr.co/product/job-tracker), [Autofill und Auswertung](https://help.huntr.co/en/articles/10477521-what-is-huntr) | Termine gehören zur Bewerbung |
| Simplify | [Ausfüllhilfe, Absenden standardmäßig durch die Person](https://help.simplify.jobs/help/articles/2415391-use-copilot-to-autofill-applications), [CSV-Import; „ausgefüllt“ ist keine Bestätigung](https://help.simplify.jobs/articles/2140179-use-the-job-tracker) | Bestätigt das Vorgehen mit „Check submission“ |
| Jobscan | [Trefferquote, fehlende Fähigkeiten](https://www.jobscan.co/jobscan-tutorial), [Lebenslauf je Stelle](https://www.jobscan.co/job-tracker) | Lücken zeigen, nicht erfinden |
| JobSync (Open Source, selbst betrieben) | [Tracker und Lebenslaufprüfung](https://github.com/Gsync/jobsync), [geplante Suche über Greenhouse, Lever und Ashby mit Schwellenwert](https://github.com/Gsync/jobsync/wiki/Automations) | Ähnlichster Ansatz; geplante Läufe sind auch lokal machbar |
| JobCopilot, LoopCV, LazyApply | [20 bis 50 automatische Bewerbungen pro Tag](https://jobcopilot.com/automate-job-applications), [Auto-Apply](https://www.loopcv.pro/autoapply/), [Massenbewerbung](https://lazyapply.com/) | Bewusst kein Vorbild |

## Funktionsabgleich mit HEAD

Die letzte Spalte ergänzt den historischen Vergleich am 27.12.2026. Der [Funktionsvergleich](funktionsvergleich.md) zeigt für jeden Bereich den Bedienweg, die Unterschiede und die Grenzen der Datenübernahme.

| Bereich | HEAD | Einordnung | Anforderung | Ergebnis in der Desktop-App |
| --- | --- | --- | --- | --- |
| Mehrere Profile und Lebensläufe | TXT, MD, DOCX, PDF, OCR optional | vorhanden | A-09 | Ersetzt durch einen aktiven Lebenslauf je Profil. OCR bewusst entfallen. |
| Quellen | 8 Arbeitgeberplattformen, 6 Feeds, 28 externe Portale | vorhanden, teils unvollständig | B-10 | Übernommen und erweitert |
| Websuche | Brave, Google Custom Search, SerpApi | muss ersetzt werden | A-04, A-05 | Ersetzt durch SearXNG |
| Filter | Text, Ort, Fit, Status, Arbeitsmodus | teilweise | A-02, A-03 | Übernommen und erweitert |
| Sortierung | Fit, Titel, Firma | teilweise | A-03 | Übernommen, ergänzt um Veröffentlichung |
| Umkreis | nur Textvergleich des Ortsnamens | fehlt | B-01 | Ersetzt durch Ortswahl mit optionalem Radius |
| Homeoffice | nur englische Begriffe und „hybrid“ | fehlerhaft | A-01 | Ersetzt durch Auswertung auf Deutsch und Englisch |
| Bewertung | Regeln mit Begründung, KI-Rangfolge optional | teilweise | A-07, B-09 | Übernommen. KI-Rangfolge durch getrennte Einschätzung ersetzt. |
| Dubletten | gleiche Firma, Titel und Ort plus ähnlicher Text | teilweise | B-02 | Übernommen, ergänzt um Trennen und gemeinsame Nachverfolgung |
| Suchauftrag und Benachrichtigung | – | fehlt | B-03 | Neu im geöffneten Programm |
| Ablaufprüfung | Ablaufdatum nur beim Einlesen einzelner Feeds beachtet | weitgehend fehlend | B-04 | Ersetzt durch Fristen, Status und Prüfung vor dem Öffnen |
| Tracker | Status von gespeichert bis Angebot oder Absage, Notiz | teilweise | B-05 | Übernommen mit gemeinsamer Merkliste und Verlauf |
| Eigene Stellen erfassen | – | fehlt | B-06 | Neu mit und ohne Link |
| Import, Export, Sicherung | Entwürfe als DOCX, MD, TXT; Sicherung nur manuell laut `docs/operations.md` | teilweise | B-07, B-08 | Übernommen und erweitert. Altimport bewusst begrenzt. |
| Swipe-Karten | vorhanden, kein Rückgängig | teilweise | B-11 | Ersetzt durch Trefferliste mit Wischen, Tasten und Rückgängig |
| Lebenslaufvorschläge | Belegverweis, Freigabe, Sperre für unbelegte Angaben | vorhanden, Prüfung lückenhaft | A-06 | Ersetzt durch belegte Passagen und editierbare Entwürfe |
| Bewerben | Einzelfreigabe, Doppelschutz, „Check submission“ | vorhanden, im Vergleich vorsichtig | A-08 | Übernommen mit Prüfung und erneuter Einzelentscheidung |
| Firmenrecherche | Belege, Quellen, Standorte | vorhanden | A-09 | Ersetzt durch Recherche auf Einzelanfrage mit Quellen |
| Lokale Datenhaltung | SQLite, ohne Konto | vorhanden | A-09 | Übernommen. PostgreSQL, Web-API und Docker bewusst entfallen. |

### Wichtige Befunde im Code

| Nr. | Befund | Beleg |
| --- | --- | --- |
| 1 | „Homeoffice möglich“ und „100 % Home Office“ werden `onsite`, weil nach „office“ gesucht wird. „Mobiles Arbeiten“ und „Vor Ort“ werden `unknown`. | ausgeführt; `_infer_remote_type` in `src/jobfinder_worker/fetchers.py:370` |
| 2 | Die Skill-Erkennung kennt 25 IT-Begriffe. Für Buchhaltung, SAP, Staplerschein oder Pflege liefert sie nichts. | ausgeführt; `SKILL_TERMS` in `fetchers.py:79` |
| 3 | Ohne Muss-Skills sind höchstens 70 von 100 Punkten erreichbar, „high“ beginnt bei 75. Mit Muss-Skills, die nicht erkannt werden, fallen bis zu 35 Punkte weg. | 70 Punkte und „medium“ im Bestfall ausgeführt; `src/jobfinder_core/scoring.py` |
| 4 | Gehalt, Sprachen, bevorzugte Firmen und `priority_skills` ändern den Regelscore nicht. | ausgeführt; 50,0 Punkte mit und ohne diese Angaben |
| 5 | „Buchhalter“ und „Buchhalter (m/w/d)“ sowie „Muster“ und „Muster GmbH“ gelten als verschieden. | ausgeführt; `src/jobfinder_core/dedupe.py` |
| 6 | Status und Notiz gelten nur für dieselbe Quelle und Stellen-ID. Über eine andere Quelle erscheint die Stelle erneut als ungeprüft. | `src/jobfinder_api/services/review.py` |
| 7 | Neue Fakten aus dem Lebenslauf werden sofort als vom Nutzer bestätigt gespeichert. | `src/jobfinder_api/services/resumes.py:284` |
| 8 | KI-Vorschläge erhalten pauschal `supported`. Die Freigabe prüft den Bezug zum Fakt, nicht den vorgeschlagenen Wortlaut. | `services/matches.py`; `_supported` in `services/resume_enhancement.py:137` |
| 9 | Die Websuche fragt gezielt LinkedIn, XING, StepStone und Indeed ab und speichert Trefferauszüge als Stellen, etwa mit Firma „LinkedIn result“. | `_build_web_search_query`, `_company_from_host` in `fetchers.py` |
| 10 | Bei Greenhouse und Lever steht die Board-Kennung als Firmenname. | `_greenhouse_posting`, `_lever_posting` in `fetchers.py` |
| 11 | SmartRecruiters liest nur 100 Einträge, Arbeitnow nur die erste Seite. Der Zwischenspeicher der Feeds geht beim Neustart verloren. | `src/jobfinder_worker/public_boards.py` |

### Widersprüche in den Dokumenten

- `search-first-scope.md`, `alpha-plan.md` und `use-case-execution-plan.md` schließen
  Browser-Bewerbungen aus. HEAD, `current-state.md` und der Umbauplan erlauben sie mit
  Einzelfreigabe. **Maßgeblich sollte die Einzelfreigabe sein** (A-08).
- `product-build-plan.md` nennt sich „active product plan“, `current-state.md` nennt
  frühere Produktpläne historisch.
- Der Produktplan sieht Datum, Gehalt, Seniorität und eine Bestätigung der CV-Fakten vor.
  Davon fehlen in HEAD Datum und Gehalt als Felder sowie die echte Bestätigung.
- Der Umbauplan spricht von sechs vorhandenen Migrationen, HEAD enthält acht. Der Plan
  beschreibt 0007 und 0008 selbst, nur der Zielabsatz ist veraltet.
- `missing-files-checklist.md` passt nicht mehr zum Codebestand.

## Anforderungen P0

### A-01 Arbeitsmodus auf Deutsch und Englisch richtig erkennen

**Grund:** Befund 1. Wer nach Homeoffice sucht, verliert passende Stellen.
Strukturierte Angaben wie [`jobLocationType=TELECOMMUTE`](https://developers.google.com/search/docs/appearance/structured-data/job-posting?hl=en) gehen vor Texterkennung.

**Abnahme**
- „Homeoffice“, „Home Office“, „Home-Office“ und „mobiles Arbeiten“ werden nie `onsite`.
- „Vor Ort“ und „Präsenz“ ergeben Präsenz, „2 Tage Homeoffice“ ergibt hybrid,
  „kein Homeoffice“ ergibt nicht remote.
- „Office Manager“ und „MS Office“ allein legen keinen Arbeitsmodus fest.
- Ein Testsatz mit mindestens 30 deutschen und englischen Formulierungen besteht.
- Unklare Fälle bleiben „unbekannt“ und werden im Homeoffice-Filter nicht still entfernt.

### A-02 Stellendaten vollständig speichern

**Grund:** Die Quellen liefern Angaben, die HEAD verwirft:
[Greenhouse](https://docs.greenhouse.io/job-board.html) Veröffentlichung, Bewerbungsschluss, Firma, Sprache und optional Gehalt;
[Ashby](https://developers.ashbyhq.com/docs/public-job-posting-api) Datum, Beschäftigungsart und optional Vergütung;
[Personio](https://developer.personio.de/docs/retrieving-open-job-positions) Datum, Vertrag, Arbeitszeit und Erfahrung;
[Remotive](https://github.com/remotive-com/remote-jobs-api) Datum, Art und teils Gehalt.

**Felder:** veröffentlicht, aktualisiert, gültig bis, zuerst gesehen, zuletzt gesehen,
Vertragsart, Arbeitszeit, Erfahrungsstufe, Anzeigensprache, Gehalt von/bis mit Währung,
Zeitraum und Herkunft.

**Abnahme**
- Für jede genannte Quelle belegt ein Test mit gespeicherter Beispielantwort die Übernahme.
- Fehlende Werte erscheinen als „keine Angabe“, nie als 0 oder heutiges Datum.
- Gehalt ist als Arbeitgeberangabe, aus dem Text erkannt oder Schätzung gekennzeichnet.
- Stunden-, Monats- und Jahreswerte werden nicht ohne Hinweis miteinander verglichen.
- Greenhouse- und Lever-Stellen zeigen den Firmennamen statt der Board-Kennung.

### A-03 Nach Alter, Gehalt, Vertrag und Sprache filtern

**Grund:** Datum, Arbeitszeit und Umkreis sind bei BA und LinkedIn Grundfilter.
Gehalt fehlt oft: Die [EU-Richtlinie 2023/970](https://eur-lex.europa.eu/eli/dir/2023/970/oj/deu)
war bis 7.6.2026 umzusetzen, laut [IHK](https://www.ihk.de/regensburg/fachthemen/recht/arbeitsrecht/verguetung-und-tarife/equal-pay-und-transparenz-die-entgelttransparenzrichtlinie-7046492)
lag in Deutschland am 21.12.2026 noch kein Gesetzentwurf vor.

**Abnahme**
- Filter: Veröffentlichungszeitraum, Arbeitszeit, Vertragsart, Sprache, Mindestgehalt, Quelle.
- Sortierung nach Neuheit; Stellen ohne Datum stehen erkennbar am Ende.
- Beim Gehaltsfilter lässt sich „ohne Angabe“ ein- und ausschließen, Standard ist einschließen.
- Aktive Filter und Trefferzahl sind sichtbar und einzeln entfernbar.
- Filter überstehen einen Neustart.

### A-04 Google-Websuche durch SearXNG ersetzen

**Grund:** Die [Custom Search JSON API](https://developers.google.com/custom-search/v1/overview)
nimmt keine Neukunden an und endet für Bestandskunden am 1.1.2027.
[SearXNG](https://docs.searxng.org/dev/search_api.html) antwortet mit 403, wenn JSON in
[`search.formats`](https://docs.searxng.org/admin/settings/settings_search.html) nicht aktiv ist.
Ein Zeitraumfilter wirkt nur bei Suchmaschinen, die ihn unterstützen.

**Abnahme**
- Die Instanz-Adresse ist einstellbar. Es ist keine fremde öffentliche Instanz voreingestellt.
- Der Verbindungstest unterscheidet: nicht erreichbar, JSON gesperrt, zu viele Anfragen, keine Treffer.
- Ausgefallene Suchmaschinen aus der Antwort werden angezeigt; Teilergebnisse bleiben erhalten.
- Eine Websuche ohne Titel im Profil startet nicht mit einem erfundenen Suchbegriff
  (HEAD nutzt dann „software engineer“).
- Ein Trefferauszug ist als „Suchhinweis“ gekennzeichnet. Zur Stelle wird er erst, wenn
  Titel, Firma und Link aus einer erlaubten Originalquelle bestätigt sind.
- `google_custom_search` ist nicht mehr auswählbar; bestehende Einstellungen erhalten einen klaren Hinweis.
- Ohne SearXNG funktionieren Arbeitgeberboards, Feeds und externe Links weiter.

### A-05 Regeln je Quelle technisch durchsetzen

**Grund:** Mehrere Portale untersagen automatisierte Zugriffe:

| Quelle | Regel | Umgang |
| --- | --- | --- |
| [BA, § 2a](https://www.arbeitsagentur.de/nutzungsbedingungen) | keine Robots, Webspider oder nicht autorisierte Schnittstellen zum Auslesen | nur extern öffnen; [bund.dev ist laut BA kein eigenes Angebot](https://fragdenstaat.de/anfrage/logische-jobsuche-auf-der-seite-bundesagentur-fuer-arbeit-und-ueber-die-schnittstelle-bund-dev) |
| [LinkedIn](https://www.linkedin.com/help/linkedin/answer/a1341387/prohibited-software-and-extensions?lang=en) | keine unautorisierten Bots, Erweiterungen oder KI-Agenten | nur extern öffnen |
| [StepStone](https://www.stepstone.de/ueber-stepstone/nutzungsbedingungen-2022-03) | kein Scraping zur anderweitigen Nutzung (Fassung ab 27.4.2022) | nur extern öffnen |
| [Indeed](https://www.indeed.com/legal) | keine automatisierte Nutzung von Indeed Apply außerhalb eigener Werkzeuge | nur extern öffnen, nie automatisch bewerben |
| [Remotive](https://github.com/remotive-com/remote-jobs-api) | Rücklink und Nennung, empfohlen höchstens 4 Abrufe am Tag | Feed mit dauerhaftem Zwischenspeicher |
| [Remote OK](https://remoteok.com/api) | Rücklink und Nennung | Feed mit Quellenlink |

**Abnahme**
- Jede Quelle hat eine Einstufung: Schnittstelle, Feed, nur extern oder gesperrt,
  jeweils mit Link zur Regel und Prüfdatum.
- Für „nur extern“ ruft die App keine Detailseiten ab, auch nicht über Suchtreffer.
- Quelle und Originallink stehen an jeder Stelle und in jedem Export.
- Abruflimits gelten auch nach einem Neustart.
- Die App umgeht weder CAPTCHA noch Login oder Sperre.

### A-06 Lebenslauffakten wirklich bestätigen lassen

**Grund:** Befunde 7 und 8. Der Produktplan verlangt eine Bestätigung durch die Person.

**Abnahme**
- Für die Passung zum Profil sind neu erkannte Kenntnisse mit Fundstelle sichtbar und einzeln oder gesammelt bestätigbar.
- **A-06.2, Nutzerentscheidung vom 26.12.2026** Der Text des eigenen Lebenslaufs gilt automatisch als bestätigt, auch für Vorschläge, Entwurf, Export und Bewerbung. Nur zusätzliche persönliche Angaben ohne Beleg im eigenen Lebenslauf müssen vor der allgemeinen Freigabe einzeln bestätigt werden. Die Stellenanzeige belegt ausschließlich Firma, Titel und Ansprechperson.
- Enthält ein Vorschlag eine Zahl, ein Datum, eine Firma, einen Abschluss oder ein
  Werkzeug, das nicht im Beleg steht, ist er „zu prüfen“ und nicht direkt freigebbar.
- Ein Test mit erfundener Kennzahl und erfundenem Abschluss weist beide Vorschläge ab.
- Vor der Übermittlung an eine KI sind Empfänger und Umfang sichtbar; Ablehnen führt zum lokalen Ablauf.

### A-07 Alle Berufe und die deutsche Sprache unterstützen

**Grund:** Befunde 2 und 3. Die verglichenen DACH-Dienste richten sich nicht nur an IT-Berufe.

**Abnahme**
- Selbst eingegebene Fähigkeiten werden ohne KI im Anzeigentext gefunden, auch mit
  Umlauten und einfachen Schreibvarianten.
- Testprofile aus Pflege, Handwerk, Verwaltung, Handel und IT liefern nachvollziehbare Treffer.
- Ohne Muss-Skills entfällt dieser Teil der Wertung und die übrigen Punkte werden
  neu gewichtet; „high“ bleibt erreichbar.
- „Nicht in der Anzeige gefunden“ wird nicht als fehlende Fähigkeit der Person dargestellt.
- Die Oberfläche ist vollständig auf Deutsch verfügbar. Die Sprache im Profil wird
  nicht ungefragt auf Englisch gesetzt.

### A-08 Jede Bewerbung einzeln freigeben

**Grund:** Vorhandene Stärke, die bei der Migration erhalten bleiben muss. Auch
[Simplify](https://help.simplify.jobs/help/articles/2415391-use-copilot-to-autofill-applications)
überlässt das Absenden standardmäßig der Person.

**Abnahme**
- Vor dem Absenden sind Firma, Stelle, Zieladresse, Dokument und Antworten sichtbar.
- Eine Freigabe gilt für genau eine Bewerbung und verfällt, wenn sich Dokument, Ziel oder Antworten ändern.
- Eine Swipe-Geste allein sendet nie ohne vorherige Freigabe dieser Karte.
- Login, CAPTCHA und unbekannte Fragen übernimmt die Person.
- Ohne eindeutige Bestätigung lautet der Status „Versand prüfen“; ein zweiter Versand ist gesperrt.
- Es gibt keine Sammelfreigabe und keinen unbeaufsichtigten Versand.

### A-09 Bestand ohne Verlust in die Rust-Version übernehmen

**Aktueller Umfang** Der Nutzer hat den Altimport bewusst auf die im [Importbericht](funktionsvergleich.md#wechsel-mit-einer-alten-datenbank) genannten Daten begrenzt. Die ursprüngliche Forderung nach gleichen Gesamtzahlen wird in A-09.2 als bewusst entfallen geführt.

**Grund:** Die Migration ersetzt Oberfläche. und Teile der Suche. HEAD hat acht
Datenbankmigrationen und Originaldateien der Lebensläufe außerhalb der Datenbank.

**Abnahme**
- Eine Kopie einer HEAD-Datenbank wird übernommen; das Original bleibt unverändert.
- Anzahl der Profile, Lebensläufe, Fakten, Stellen, Notizen, Entwürfe und
  Bewerbungsversuche stimmt vor und nach der Übernahme überein.
- Sperren gegen Doppelbewerbungen bleiben wirksam.
- Fehler brechen die Übernahme ab, ohne halbe Daten zu hinterlassen; ein erneuter Versuch ist möglich.
- Eine Liste nennt jede HEAD-Funktion als übernommen, ersetzt oder bewusst entfallen.
- Starten, Suchen, Speichern, Neustart und Wiederfinden gelingt ohne KI-Schlüssel und ohne Docker.

## Anforderungen P1

### B-01 Umkreissuche

**Grund:** Standard bei BA, XING, karriere.at und AMS. HEAD vergleicht nur Ortsnamen;
Leverkusen passt daher nicht zum Wunschort Köln.

**Abnahme**
- Ort oder Postleitzahl für DE, AT und CH plus Radius sind einstellbar.
- Köln mit 25 km findet Leverkusen, nicht aber Berlin.
- Mehrdeutige Orte wie Frankfurt oder Neustadt werden nachgefragt.
- Mehrere Standorte einer Stelle werden einzeln geprüft.
- Die Ortsdaten liegen lokal vor; Wohnort und Suchort gehen an keinen Kartendienst.

### B-02 Dieselbe Stelle über Quellen hinweg erkennen

**Grund:** Befunde 5 und 6.

**Abnahme**
- Zusätze wie „(m/w/d)“, Rechtsformen und Groß-/Kleinschreibung verhindern keine Zusammenführung.
- Gleicher Titel an zwei Standorten oder mit deutlich anderem Text bleibt getrennt.
- Eine Stelle zeigt alle Fundorte; der Arbeitgeberlink steht zuerst.
- Status und Notiz gelten für die gesamte Gruppe, auch in späteren Läufen.
- Eine falsche Zusammenführung lässt sich dauerhaft trennen.

### B-03 Gespeicherte Suche mit Hinweis auf Neues

**Grund:** Bei fast allen verglichenen Jobbörsen vorhanden. JobSync zeigt, dass dies
auch selbst betrieben geht.

**Abnahme**
- Pro Profil sind Zeitplan, Quellen und Mindestbewertung einstellbar, Standard ist aus.
- Die App sagt klar, dass geplante Läufe nur bei laufender App oder eingerichtetem Hintergrundstart möglich sind.
- Verpasste Läufe werden höchstens einmal nachgeholt.
- „Neu“ bezeichnet erstmals gesehene Stellen; ein zweiter Lauf ohne Änderung meldet null.
- Geänderte Stellen sind getrennt gekennzeichnet.
- Ein geplanter Lauf bewirbt sich nie und hält Kostenlimits für KI ein.

### B-04 Abgelaufene Stellen erkennen

**Abnahme**
- „Gültig bis“ in der Vergangenheit ergibt „abgelaufen“.
- Fehlt eine Stelle in einem vollständigen Abruf, heißt sie „nicht mehr gefunden“.
  Bei Fehlern oder unvollständigem Abruf ändert sich nichts.
- Gespeicherte Stellen behalten Text, Datum und Quelle, auch wenn die Anzeige verschwindet.
- Vor dem Öffnen einer Bewerbung prüft die App erneut, soweit die Quelle dies erlaubt.

### B-05 Bewerbungen vollständig nachverfolgen

**Grund:** Teal und Huntr führen Termine, Kontakte und Unterlagen je Bewerbung.

**Abnahme**
- Je Bewerbung: Datum, Weg, Kontakt, nächste Aufgabe, Termine und Notizen mit Verlauf.
- Die verschickte Fassung von Lebenslauf und Antworten bleibt unverändert abrufbar.
- „Zurückgezogen“ und „Keine Antwort“ sind zusätzliche Status.
- Fällige Wiedervorlagen erscheinen beim Start.
- Termine lassen sich als ICS-Datei exportieren.

### B-06 Stelle selbst erfassen

**Grund:** Stellen von „nur extern“-Portalen, aus E-Mails oder Aushängen fehlen sonst.

**Abnahme**
- Titel, Firma, Link und eingefügter Text genügen.
- Bei erlaubten Arbeitgeberseiten werden Daten aus `JobPosting` übernommen und zur Prüfung gezeigt.
- Bei „nur extern“-Portalen speichert die App den Link und selbst eingefügten Text, ohne die Seite abzurufen.
- Erfasste Stellen nutzen Bewertung, Dublettenprüfung und Tracker wie alle anderen.

### B-07 Export, Import und Sicherung

**Abnahme**
- CSV-Export von Stellen und Bewerbungen öffnet in Excel mit korrekten Umlauten;
  Zellen mit `=`, `+`, `-` oder `@` am Anfang werden nicht als Formel ausgeführt.
- CSV-Import zeigt Zuordnung, Vorschau und Fehler je Zeile.
- Eine Sicherung enthält Datenbank und Originaldateien, aber keine Schlüssel.
- Wiederherstellung auf einem leeren Rechner ergibt dieselben Datensätze.
- Vor einem Datenbank-Update entsteht automatisch eine Sicherung.

### B-08 Nachweis der Bewerbungsbemühungen

**Grund:** Das [Formular der BA](https://www.arbeitsagentur.de/vor-ort/datei/nachweisvoneigenbemuehungen_ba255218.pdf)
fragt Monat, Arbeitgeber und Tätigkeit ab. In der Schweiz werden laut
[Kanton Schaffhausen](https://services.sh.ch/de/services/einreichen-von-arbeitsbemuhungen)
Datum, Unternehmen, Stelle, Art und Ergebnis erfasst, einzureichen bis zum 5. des Folgemonats.

**Abnahme**
- Für einen Monat entsteht eine Liste mit Datum, Arbeitgeber, Stelle, Weg, Fundort und Ergebnis.
- Nur tatsächlich versandte Bewerbungen zählen; ungeklärte sind markiert.
- Fehlende Pflichtangaben werden vor dem Export genannt.
- Die App sendet nichts an Behörden und verspricht keine Anerkennung.

### B-09 Profilangaben in der Bewertung nutzen

**Grund:** Befund 4. Eingaben ohne Wirkung täuschen die Person.

**Abnahme**
- Jede Profilangabe wirkt sichtbar auf Filter oder Bewertung oder wird entfernt.
- Muss-Kriterien und Wünsche sind getrennt; ein Ausschluss nennt seinen Grund.
- Die Begründung zeigt Punkte je Bereich, fehlende Angaben und Unsicherheit.
- Regelbewertung und KI-Einschätzung sind getrennt sichtbar.
- Der Wert heißt „Passung zum Profil“ und nicht Einstellungschance.

### B-10 Quellen vollständig und nachvollziehbar abrufen

**Grund:** Befund 11.

**Abnahme**
- Mehrseitige Quellen werden bis zu einer sichtbaren Obergrenze gelesen.
- Anzeige je Quelle: gefunden, übernommen, gefiltert, verworfen, Dauer, letzter Erfolg.
- Wird gekürzt, steht dies am Lauf.
- Abbruch und Wiederholung einzelner Quellen bleiben erhalten.
- Weitere Quelle zur Prüfung: [Adzuna](https://developer.adzuna.com/docs/terms_of_service)
  erlaubt die persönliche Jobsuche. Zugang, Limits und DACH-Abdeckung sind vorher zu klären.

### B-11 Entscheidungen rückgängig machen

**Grund:** hokify bietet das Zurückholen verworfener Stellen an.

**Abnahme**
- Die letzte Entscheidung ist per Schaltfläche und Tastatur rücknehmbar, Status und Notiz eingeschlossen.
- Verworfene Stellen sind auffindbar und wiederherstellbar.
- Eine versandte Bewerbung kann nicht scheinbar rückgängig gemacht werden.

### B-12 Hinweise auf unseriöse Anzeigen

**Grund:** Die [Verbraucherzentrale](https://www.verbraucherzentrale.de/wissen/digitale-welt/datenschutz/gefaelschte-stellenanzeigen-was-ist-jobscamming-28475)
warnt vor Ausweiskopien, Kontodaten und Video-Ident im Bewerbungsprozess.

**Abnahme**
- Hinweise nennen das konkrete Merkmal und die Textstelle, etwa Vorkasse oder Video-Ident.
- Die App bezeichnet keine Firma als Betrüger und blendet nichts still aus.
- Ausweis- und Kontodaten werden nie automatisch in Formulare eingetragen.

## Anforderungen P2

| ID | Anforderung | Abnahme |
| --- | --- | --- |
| C-01 | Anschreiben als Entwurf | nur bestätigte Fakten, jede Aussage mit Beleg, Export als DOCX, Freigabe nötig |
| C-02 | Lebenslauf als PDF | Text auswählbar, Umlaute korrekt, Lesereihenfolge per Textauszug geprüft |
| C-03 | Firmen beobachten | Firma zu einem Board zuordnen; neue Stellen erscheinen wie in B-03 |
| C-04 | Auswertung | Bewerbungen, Antworten und Gespräche je Monat und Quelle; kleine Zahlen ohne Prozentangabe |
| C-05 | Gehaltsorientierung | Quelle, Stand und Region sichtbar, stets getrennt von der Arbeitgeberangabe |
| C-06 | Gesprächsvorbereitung | nutzt Anzeige, bestätigte Fakten und Firmenbelege; Unsicheres ist gekennzeichnet |

## Anforderungen an die native Oberfläche

Diese Kriterien gelten quer zu allen Paketen:

- Alle Hauptabläufe funktionieren nur mit Tastatur. Der Fokus ist sichtbar.
- Bedienelemente haben für Windows-Bildschirmleser Namen, Rolle und Zustand.
- Kontrast und Vergrößerung orientieren sich an [WCAG 2.2 AA](https://www.w3.org/TR/WCAG22/);
  200 % Skalierung schneidet nichts ab.
- Swipe hat immer eine gleichwertige Schaltfläche.
- Suche, Import und KI blockieren die Oberfläche nicht und sind abbrechbar.
- Bei 5.000 gespeicherten Stellen gilt bis auf Weiteres ein Zielwert von höchstens
  100 ms für das erste Bild der Trefferliste und für jede einzelne Filteränderung
  einschließlich Zurücksetzen und Seitenwechsel. Maßgeblich ist der optimierte
  Build auf dem Referenzrechner ohne gleichzeitigen Build. Am 27.12.2026
  war das ein AMD EPYC-Milan mit sechs virtuellen Prozessoren, 24 GB RAM
  und Ubuntu 26.04.1 LTS. [Messverfahren und Einzelwerte](lastpruefung.md).
- Fehlertexte nennen Ursache und nächsten Schritt, ohne Schlüssel oder Lebenslaufinhalte.

## Bewusst ausgeschlossen

- Massenbewerbungen und unbeaufsichtigter Versand
- Umgehen von CAPTCHA, Login, Abruflimits oder Portalregeln
- Auslesen von LinkedIn, StepStone, Indeed oder der BA-Jobsuche
- Erfundene Fähigkeiten, verstecktes Keyword-Stuffing oder versprochene Einstellungschancen
- Mehrbenutzerbetrieb im Netz vor Anmeldung, Mandantentrennung und Zugriffsschutz
- Bewertung von Bewerbenden für Arbeitgeber. Der [AI Act, Anhang III Nr. 4](https://ai-act-service-desk.ec.europa.eu/en/ai-act/annex-3)
  nennt Systeme zur Rekrutierung und Bewerberauswahl. JobFINDER soll ein Werkzeug für
  Arbeitssuchende bleiben; bei anderer Nutzung ist die Einordnung neu zu prüfen.

## Reihenfolge

1. **Fundament:** A-09 und A-02, weil Übernahme und Datenmodell alle weiteren Punkte tragen.
2. **Richtige Treffer:** A-01, A-07, A-03.
3. **Quellen:** A-05 vor A-04, damit SearXNG von Beginn an die Regeln einhält.
   Wegen des Termins 1.1.2027 vorab `google_custom_search` als auslaufend kennzeichnen.
4. **Vertrauen:** A-06 und A-08, vor der ersten Bewerbung über die neue Oberfläche.
5. **Regelbetrieb:** B-02 und B-04 vor B-03, sonst meldet die App Dubletten als neu.
   Danach B-01, B-09, B-10 und die Tracker-Pakete B-05 bis B-08, B-11, B-12.
6. **Ergänzungen:** P2 nach Nutzungserfahrung.

P0 gilt als erfüllt, wenn jedes Abnahmekriterium durch einen automatischen Test oder ein
datiertes Prüfprotokoll in der Rust-Version belegt ist. Ein bestandener Test in HEAD
reicht dafür nicht.

## Offene Entscheidungen

| Frage | Vorschlag |
| --- | --- |
| Wer betreibt SearXNG? | Eigene Instanz, Adresse einstellbar; die Suche ohne SearXNG bleibt nutzbar |
| Bleiben Brave und SerpApi? | Nur behalten, wenn sie A-04 und A-05 ebenfalls erfüllen |
| Welche Ortsdaten für den Umkreis? | Lokaler Datensatz für DE, AT und CH; Lizenz und Größe vor der Auswahl prüfen |
| Wie werden HEAD-Fakten mit `user_confirmed=True` übernommen? | Als „übernommen, bitte prüfen“, da HEAD keine echte Bestätigung belegt |
| Was wird aus Installationen mit PostgreSQL? | Vor der Migration festlegen: übernehmen oder Export über SQLite |
| Welche Dokumente gelten? | Umbauplan und diese Datei; ältere Pläne als historisch markieren |

## Grenzen dieser Analyse

- Die Bedingungen von XING, karriere.at, hokify, jobs.ch und AMS wurden nicht einzeln
  geprüft. Bis dahin gelten sie als „nur extern“.
- Die StepStone-Fassung stammt von 2022. Ob sie noch aktuell ist, wurde nicht geklärt.
- Glassdoor war nicht abrufbar und fehlt deshalb im Vergleich.
- Einige verlinkte Seiten von XING, Teal, Jobscan, jobs.ch, hokify, Indeed und StepStone
  ließen sich beim abschließenden Linktest nicht direkt abrufen (Zugriff verweigert oder
  Zeitüberschreitung). Ihre Angaben stammen aus den Seitenauszügen der Websuche und
  sind vor einer Entscheidung im Browser zu bestätigen.
- Preise und Trefferqualität der Dienste wurden nicht verglichen.
- Bedingungen und Schnittstellen vor jeder Veröffentlichung erneut prüfen.
