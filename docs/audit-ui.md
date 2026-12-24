# Audit: UI, Workflows und Feature-Vollständigkeit

Geprüfter Stand: `0267f08` (HEAD, Python-API und Web-Dashboard), 24.12.2026. Die parallel
entstehende Rust-Version ist nicht Teil dieser Prüfung. Alle Codepfade beziehen sich auf
diesen Commit (`git show 0267f08:<pfad>`).

## Ergebnis

Die Grundverdrahtung funktioniert: Profil, Lebenslauf, Suche, Bewertung, Entwurf, Word-Export
und Status laufen mit Demo-Daten von Anfang bis Ende durch. Alle vorhandenen Tests sind grün.

Für die echte Jobsuche ist der Stand trotzdem nicht rund. Es hängt an vier Stellen:

1. **Die Suche sucht nicht.** Gespeicherte Boards werden komplett geladen. Titel und Ort
   verändern nur die Punktzahl. Eine Stelle in Sydney erreicht bei Wunschort Berlin
   "77 high" (U-02).
2. **Ohne KI erkennt die App nur zehn IT-Begriffe im Lebenslauf.** Fehlende Fähigkeiten lassen
   sich in der Faktenliste nicht ergänzen (U-03).
3. **Der Bewerbungsschritt hat Sackgassen.** Fehlt Chrome, ist die automatische Bewerbung für
   diese Stelle dauerhaft gesperrt. Bei PDF-Lebensläufen steht "Page 1" im versendeten
   Word-Dokument (U-01, U-04, U-08).
4. **Die Oberfläche verliert Zustand.** Ungespeicherte Texte verschwinden, und ein einziger
   Netzfehler beendet die Laufanzeige (U-05, U-06).

30 Befunde: 8 hoch, 15 mittel, 7 niedrig.

| Schweregrad | Bedeutung |
| --- | --- |
| Hoch | Kernablauf blockiert, Ergebnis irreführend oder Eingaben verloren |
| Mittel | Ablauf möglich, aber fehleranfällig, unvollständig oder missverständlich |
| Niedrig | Randfall, Aufräumen oder Komfort |

## Vorgehen und Grenzen

Geprüft wurde ein Export von HEAD in einem temporären Ordner, mit leerer SQLite-Datei,
erfundenen Lebensläufen und abgeschalteter KI. Die Board-Antworten waren simuliert,
ausgehende Verbindungen des Prüfservers gesperrt.

| Prüfung | Ergebnis |
| --- | --- |
| `pytest -q` | 164 bestanden, 3 übersprungen |
| `tests/smoke/browser_check.py` (Chrome, headless) | bestanden |
| `tests/smoke/application_check.py` (lokales Formular) | bestanden |
| `node --check` für die drei Skripte des Dashboards | ohne Fehler |
| Eigene Prüfläufe für Oberfläche, API und Formularsteuerung | Grundlage der Befunde |

Die Spalte "Beleg" in den Befunden unterscheidet:

- **Ausgeführt:** Verhalten im Prüflauf beobachtet.
- **Code:** aus dem Quelltext abgeleitet, nicht ausgeführt.

Nicht geprüft: echte Job-Boards, Portale und Arbeitgeberformulare, echte KI-Aufrufe,
das Qt-Fenster, das PyInstaller-Paket und Docker.

## Stand der Workflows

| Workflow | Stand | Wo es hängt |
| --- | --- | --- |
| Start und leerer Zustand | funktioniert | leere Lebenslaufauswahl ohne Profil (U-26) |
| Profil anlegen | funktioniert | Eingabeleiste ist vom aktiven Profil entkoppelt (U-09) |
| Lebenslauf hochladen, Fakten prüfen | teilweise | Erkennung ohne KI, keine Ergänzung (U-03, U-13, U-23) |
| Boards prüfen und speichern | funktioniert | Speichern setzt die Quellenauswahl zurück (U-10) |
| Suche starten, abbrechen, wiederholen | teilweise | Abfrageabbruch, alte Treffer, große Boards (U-06, U-07, U-10, U-11) |
| Treffer bewerten und filtern | teilweise | Relevanz, Arbeitsmodus (U-02, U-12) |
| Vorschläge und Entwurf | teilweise | Textverlust, stiller KI-Ausfall (U-05, U-21) |
| Trefferkarten und Bewerbung | teilweise | Sperre, Zeitlimit, keine Korrektur (U-01, U-08, U-17) |
| Bewerbungen verfolgen | nur Grundfunktion | kein Datum, keine Erinnerung, keine manuelle Stelle (U-16) |
| Externe Portale | nur Links | falsche Vorfilter, kein Rückweg in die App (U-15, U-16) |

## Hoch

### U-01 Fehlendes Chrome sperrt die Bewerbung dauerhaft

- **Code:** `src/jobfinder_api/applications.py:163-171` reserviert die Formularadresse und setzt
  `check_submission`, bevor Chrome startet. `src/jobfinder_worker/application_browser.py:261-262`
  meldet danach `unavailable`. `_worker` (`applications.py:113-126`) nimmt nichts zurück.
- **Repro:** Trefferkarte vorbereiten, Kontaktdaten ausfüllen, **Fill only** wählen, während
  Chrome nicht installiert ist.
- **Beobachtet:** Status `check_submission`, obwohl kein Formular geöffnet wurde. Auch nach
  manuellem Zurücksetzen auf `shortlisted` bleibt das Ziel leer. In der Oberfläche hebt nur
  das Löschen des Profils die Sperre auf (`profiles.py:57-59`).
- **Erwartet:** Reservierung und Status werden zurückgenommen, wenn der Browser nachweislich
  nicht gestartet ist. Danach ist ein neuer Versuch möglich.
- **Beleg:** Ausgeführt, mit simuliertem Browserergebnis. `docs/setup.md` beschreibt die
  Sperre für unterbrochene Versuche als Absicht. Für einen gescheiterten Start ist sie zu streng.

### U-02 Titel und Ort filtern die Suche nicht

- **Code:** `src/jobfinder_worker/search_runs.py:653-666` baut eine Suchanfrage, ruft
  gespeicherte Boards aber mit `fetch_board(name)` ohne diese Anfrage ab.
  `src/jobfinder_core/scoring.py:33-52` vergibt für einen unpassenden Ort nur weniger Punkte.
- **Repro:** Profil "Accountant, Berlin, Germany" mit Lebenslauf (Python, FastAPI) anlegen. Board mit
  Stellen in Sydney durchsuchen, deren Text beide Begriffe enthält.
- **Beobachtet:** 1.500 von 1.500 Stellen gespeichert. Accountant-Stellen in Sydney stehen mit
  "77 high" oben.
- **Erwartet:** Ort und Arbeitsmodus wirken als wählbarer Filter oder begrenzen die Einstufung.
  Die Oberfläche nennt die Zahl geladener und passender Stellen getrennt.
- **Ergänzung:** SmartRecruiters liefert hier nur Kurzfassungen. Ohne Beschreibung wird der Titel
  als Text verwendet (`public_boards.py:257-259`), Fähigkeiten werden daher kaum erkannt.
- **Beleg:** Ausgeführt, SmartRecruiters nur Code.

### U-03 Lokale Lebenslaufanalyse endet außerhalb weniger IT-Begriffe

- **Code:** Zehn feste Begriffe in `src/jobfinder_api/services/resumes.py:308-319`. Die
  Faktenbearbeitung ändert nur vorhandene Einträge (`library.py:25-43`,
  `apps/web/workspace.js:218-232`).
- **Repro:** KI aus, Lebenslauf mit "Java Spring AWS" hochladen, **Resumes** öffnen.
- **Beobachtet:** "No facts found. Check the text or try another model." Es gibt keine
  Schaltfläche zum Ergänzen. Ein Projektmanagement-Lebenslauf liefert ebenfalls null Fakten.
- **Folge:** Ohne Profilfähigkeiten sind höchstens 50 Punkte möglich, mit passendem Lebenslauf 60.
  "High" beginnt bei 75 (`scoring.py:68-76, 138-141`). Für viele Berufe bleibt der Filter
  **High fit** deshalb immer leer.
- **Erwartet:** Fakten lassen sich mit Textstelle selbst hinzufügen. Die Bewertung verteilt die
  Punkte neu, wenn keine Fähigkeiten angegeben sind.
- **Beleg:** Ausgeführt.

### U-04 Seitenmarken aus PDFs landen im versendeten Lebenslauf

- **Code:** `src/jobfinder_api/services/resume_documents.py:98` stellt jeder Seite `Page N` voran.
  `resume_enhancement.py:371-399` übernimmt den Text, `render_docx` (`:212-213`) schreibt ihn ins
  Word-Dokument.
- **Repro:** Text-PDF hochladen, Entwurf erstellen, **Word CV** herunterladen.
- **Beobachtet:** Die Absätze beginnen mit "Page 1". Dieselbe Datei wird an das
  Arbeitgeberformular angehängt.
- **Erwartet:** Seitenangaben bleiben getrennte Metadaten und fehlen im Export.
- **Beleg:** Ausgeführt in zwei Teilen: PDF-Textauszug mit simuliertem Leser, danach Word-Export.
- **Verwandt:** Überschriften, Tabellen und Layout gehen beim Neuaufbau verloren. Das ist
  dokumentiert, schwächt aber den Nutzen der automatischen Bewerbung. Der Versand der
  Originaldatei ist nicht möglich.

### U-05 Ungespeicherte Texte gehen ohne Warnung verloren

- **Code:** Jede Aktion baut den Detailbereich vollständig neu auf (`apps/web/app.js:942-945,
  965-1001, 1086-1099`). Das Filtern wechselt bei Bedarf automatisch zur nächsten Stelle
  (`workspace.js:36-43`).
- **Repro:** Entwurf öffnen, Abschnitt A und B sowie die Notiz ändern, nur A speichern.
- **Beobachtet:** A ist gespeichert, B und die Notiz sind auf dem alten Stand. Auch das Tippen
  in das Filterfeld verwirft einen geänderten Abschnitt.
- **Erwartet:** Nur der gespeicherte Abschnitt wird aktualisiert. Vor einem Stellenwechsel
  erscheint eine Warnung, oder Änderungen werden automatisch gesichert.
- **Beleg:** Ausgeführt.

### U-06 Ein einzelner Netzfehler beendet die Laufanzeige

- **Code:** Der Fehlerzweig in `apps/web/app.js:575-579` stellt die Abfrage ein. Es folgt kein
  weiterer Versuch.
- **Repro:** Suche starten und eine Statusabfrage abbrechen.
- **Beobachtet:** Meldung "Run status refresh failed". Der Lauf wird auf dem Server fertig, die
  Historie zeigt dauerhaft "running 0 jobs". **Run search** ist wieder aktiv und lädt zu einer
  doppelten Suche ein.
- **Gleiches Bild ohne Fehler:** Beim Wechsel zu einem anderen Lauf endet die Abfrage ebenfalls
  (`workspace.js:63-66`). Der Eintrag bleibt auf "running", bis die Historie neu geladen wird.
- **Erwartet:** Wiederholung mit wachsendem Abstand und Aktualisierung aller aktiven Läufe.
- **Beleg:** Ausgeführt.

### U-07 Große Boards blockieren die Bedienung

- **Code:** Ergebnisse werden in einer langen Schreibtransaktion gespeichert
  (`src/jobfinder_worker/search_runs.py:751-802`). `db.py:11-19` setzt weder WAL noch eine
  längere Wartezeit. Die Oberfläche lädt und zeichnet alle Zeilen mit vollem Text und lädt sie
  nach jeder Statusänderung erneut (`app.js:427-447, 762-771`).
- **Repro:** Simuliertes Board mit 1.500 Stellen und je rund 2,5 KB Text.
- **Beobachtet auf diesem Rechner:**
  - Suche etwa 32 Sekunden, obwohl der simulierte Abruf sofort antwortet.
  - Trefferliste 12,2 MB, Antwortzeit rund 6 Sekunden.
  - **Save** bei einer Stelle dauert rund 7 Sekunden.
  - Statusänderungen während des Speicherns: 2 von 44 enden mit HTTP 500 "database is locked".
  - Zwei parallele Läufe: einer endet mit "Search failed", Ursache ist dieselbe Sperre.
- **Erwartet:** Listenansicht ohne Volltexte, seitenweises Laden, Speichern in kleinen Paketen,
  nur ein Suchlauf zur selben Zeit oder eine Warteschlange.
- **Beleg:** Ausgeführt.

### U-08 "Fill only" meldet falsch und kann das Fenster beim Ausfüllen schließen

- **Code:** `src/jobfinder_worker/application_browser.py:166-184, 247`. Das Zeitlimit beträgt
  900 Sekunden. Eine erkannte Bestätigung liefert nach manuellem Absenden `verify`. Nach der
  Rückkehr von `drive` beendet `run_browser` (`:250-260`) Playwright und damit das Fenster.
- **Repro:** Lokales Formular mit **Fill only** öffnen. Fall A: selbst absenden, Bestätigung
  erscheint. Fall B: länger als das Zeitlimit ausfüllen.
- **Beobachtet:** Fall A endet mit `verify`. Die Oberfläche sagt dazu "No reliable receipt"
  (`apps/web/applications.js:189`), obwohl eine Bestätigung erkannt wurde. Fall B endet mit
  `stopped`, während das Formular noch bearbeitet wird.
- **Erwartet:** Eine erkannte Bestätigung wird als solche angezeigt und der Status zur Übernahme
  angeboten. In der manuellen Phase gibt es kein hartes Zeitlimit oder rechtzeitig eine
  Vorwarnung mit Verlängerung.
- **Beleg:** Rückgabewerte ausgeführt (Zeitlimit verkürzt), Schließen des Fensters aus dem Code.
  `docs/setup.md` nennt die 15 Minuten, die Oberfläche nicht.

## Mittel

### U-09 Eingabeleiste passt nicht zum aktiven Profil

- **Code:** Feste Vorgaben in `apps/web/index.html:174-182`. `runSearch` liest nur das gespeicherte
  Profil (`app.js:727-750`).
- **Repro:** Profil "Accountant" aktiv, Seite neu laden, in **Job title** "Data Engineer"
  eintragen, **Run search** wählen.
- **Beobachtet:** Die Leiste zeigt "Python Backend Developer". Gesucht wird nach "Accountant",
  die Eingabe wird ohne Hinweis ignoriert.
- **Erwartet:** Die Leiste zeigt das aktive Profil, oder sie ist klar als "Neues Profil"
  abgetrennt.
- **Beleg:** Ausgeführt.

### U-10 Wiederholen und Board-Pflege ändern die Quellenauswahl

- **Code:** `apps/web/workspace.js:109-116` markiert bei **Retry** nur die fehlerhaften Quellen und
  stellt die Auswahl nicht wieder her. `renderSources` (`app.js:338-358`) wählt nach dem Speichern
  oder Entfernen eines Boards wieder alle Live-Quellen aus.
- **Repro:** Zwei Boards durchsuchen, von denen eines ausfällt, dann **Retry**.
- **Beobachtet:** Die drei Treffer verschwinden aus der Ansicht, es steht "0 results". Angehakt
  ist nur noch das defekte Board, auch für die nächste normale Suche.
- **Erwartet:** Auswahl bleibt erhalten. Ergebnisse der Wiederholung ergänzen den Teillauf oder
  verweisen sichtbar darauf.
- **Beleg:** Ausgeführt. Dass **Retry** einen eigenen Lauf erzeugt, ist dokumentiert.

### U-11 Während eines Laufs stehen alte Treffer unter der neuen Suche

- **Code:** `showRunStatus` setzt sofort die neue Lauf-ID (`workspace.js:47-48`), die Tabelle wird
  erst am Ende ersetzt (`app.js:566-569`).
- **Repro:** Lauf mit Treffern öffnen, neue langsame Suche starten, währenddessen eine alte
  Stelle speichern oder die Trefferkarten öffnen.
- **Beobachtet:** Nach **Save** ist die Tabelle leer ("This run has no persisted results").
  Die Karten melden "Selection changed. Reload the search."
- **Erwartet:** Alte Treffer sind als solche gekennzeichnet und bleiben mit ihrem Lauf verbunden,
  oder die Tabelle zeigt den Fortschritt.
- **Beleg:** Ausgeführt.

### U-12 Arbeitsmodus wird falsch erkannt

- **Code:** `src/jobfinder_worker/fetchers.py:370-378` sucht Teilwörter. Greenhouse und Lever
  übergeben zusätzlich die gesamte Beschreibung (`:665, :700-706`).
- **Beobachtet:** "Homeoffice" ergibt `onsite`, "No remote work possible" ergibt `remote`,
  "Office Manager" ergibt `onsite`.
- **Folge:** Der Modusfilter und bis zu 20 Punkte der Bewertung sind für deutsche Anzeigen
  unzuverlässig.
- **Erwartet:** Strukturierte Felder der Quelle zuerst, danach Wortgrenzen, Verneinungen und
  deutsche Begriffe. Sonst "unknown".
- **Beleg:** Ausgeführt.

### U-13 Falsche Fähigkeiten in Anzeigen und Lebenslauf

- **Code:** `fetchers.py:79-105, 381-383` und `services/resumes.py:320-325`. Neue Fakten werden
  sofort als bestätigt gespeichert (`:284`).
- **Beobachtet:** "We go to market" verlangt `go`. Auch `spring` und `react` treffen auf normale
  englische Sätze zu. Ein Lebenslauf mit nur "PostgreSQL" erhält zusätzlich den bestätigten
  Fakt "SQL".
- **Folge:** Falsche Lücken in der Anzeige und nicht wörtlich belegte Angaben in Vorschlägen.
- **Erwartet:** Wortgrenzen auch im Lebenslauf, Kontextprüfung für mehrdeutige Begriffe. Neue
  Fakten gelten bis zur Prüfung als unbestätigt oder sind klar als automatisch markiert.
- **Beleg:** Ausgeführt.

### U-14 Neuer Lebenslauf ändert die Profilfähigkeiten nicht

- **Code:** Nur `from-resume` übernimmt Fähigkeiten (`src/jobfinder_api/profiles.py:108-130`).
  **Attach resume** verknüpft lediglich (`app.js:668-700`).
- **Repro:** Profil mit einem Lebenslauf ohne erkannte Fakten anlegen, dann einen
  Python-Lebenslauf anhängen und suchen.
- **Beobachtet:** Die Stelle zeigt "Matched: none", direkt darunter "Resume match score 67" mit
  Python als Treffer.
- **Erwartet:** Nach dem Anhängen bietet die App an, erkannte Fähigkeiten zu übernehmen. Beide
  Angaben sind eindeutig benannt.
- **Beleg:** Ausgeführt.

### U-15 Externe Links filtern falsch vor

- **Code:** `src/jobfinder_core/external_search.py:24, 149-160, 163-170`.
- **Beobachtet:** Die Standardauswahl "Homeoffice and local" setzt bei LinkedIn `f_WT=2`, also nur
  Remote-Stellen. Mehrere Titel werden zu einer Suchphrase verkettet ("Python Developer Data
  Engineer"). Vom Profil wird nur der erste Ort verwendet.
- **Erwartet:** Remote-Filter nur bei "Homeoffice only", ein Link je Titel oder eine Titelauswahl.
- **Beleg:** Erzeugte Adressen geprüft, Portale nicht aufgerufen.

### U-16 Bewerbungsübersicht ist eine Sackgasse

- **Code:** Trefferkarten verlangen einen geöffneten Lauf (`apps/web/applications.js:53-55`). Die
  Übersicht ist eine Statusliste (`src/jobfinder_api/jobs.py:29-47`).
- **Repro:** Stelle vormerken, **Applications** öffnen, **Find matches & swipe** wählen.
- **Beobachtet:** "Open a search run first." Die vorgemerkte Stelle lässt sich von dort nicht
  weiterbearbeiten.
- **Es fehlen:** Bewerbungsdatum, nächster Schritt, Erinnerung, Verlauf, Ansprechpartner und
  Export. Auf Portalen gefundene Stellen lassen sich nicht erfassen, denn es gibt weder Formular
  noch Endpunkt dafür.
- **Erwartet:** Aktion "Bewerbung vorbereiten" pro Stelle und "Stelle hinzufügen" per Link und Text.
- **Beleg:** Ausgeführt, fehlende Funktionen per Codesuche.

### U-17 Trefferkarten erlauben keine Korrektur

- **Code:** Nach **Approve checked highlights & prepare CV** werden Auswahl und Schaltfläche gesperrt
  (`applications.js:142-144`). `decide` geht nur vorwärts (`:150-155`).
- **Beobachtet:** Kein Zurück, keine geänderte Auswahl, kein bearbeitbarer Lebenslauf. Ein im
  Detailbereich bearbeiteter Entwurf kann nicht automatisch versendet werden, weil die Karte
  immer einen neuen Entwurf erstellt.
- **Weitere Lücken:** Kein Anschreiben. Kontaktdaten müssen nach jedem Schließen neu eingegeben
  werden, was als Datenschutzentscheidung dokumentiert ist.
- **Erwartet:** Auswahl bis zum Absenden änderbar, Text direkt bearbeitbar, Zurück-Schaltfläche.
- **Beleg:** Ausgeführt.

### U-18 "Save" stuft eine Bewerbung ohne Rückfrage zurück

- **Code:** Schnellaktionen erscheinen bei jedem Status (`app.js:973-975, 762-770`).
- **Repro:** Status `applied` setzen, dann **Save** wählen.
- **Beobachtet:** Der Status ist `saved`. Die Stelle erscheint dadurch wieder in den Trefferkarten.
- **Erwartet:** Ab `check_submission` keine Schnellaktionen oder eine Rückfrage mit
  "Rückgängig".
- **Beleg:** Ausgeführt.

### U-19 Fehler sind unsichtbar oder grün

- **Code:** Klicks auf Treffer und Läufe fangen Fehler nicht ab (`app.js:331-335, 449-455`). Das
  Meldungsfeld ist immer grün gestaltet (`app.js:185-187`, `styles.css:283-291`).
- **Beobachtet:** Bei HTTP 500 für eine Stelle bleibt die vorherige stehen, ohne Meldung.
  "Review update failed" erscheint im Meldungsfeld in derselben grünen Farbe wie ein Erfolg.
- **Erwartet:** Einheitliche Fehlerbehandlung mit eigener Farbe, `role="alert"` und Wiederholung.
- **Beleg:** Ausgeführt.

### U-20 Bestätigung und Weiterleitung werden zu eng erkannt

- **Code:** `application_browser.py:67-72` akzeptiert nur ganze, feste Sätze. `:185-187` wertet
  jede abweichende Adresse als Login oder CAPTCHA.
- **Beobachtet mit lokalen Testseiten:** "Thank you for applying to Example" und "Vielen Dank für
  deine Bewerbung bei Example GmbH!" werden nicht erkannt, das Ergebnis ist `verify`. Leitet die
  Formularadresse auf eine andere Adresse um, zeigt die App bis zum Zeitlimit "Complete login or
  CAPTCHA".
- **Erwartet:** Arbeitgebername im Satz zulassen, bekannte Weiterleitungen prüfen und sonst einen
  eigenen Hinweis "Formular wurde verschoben" zeigen.
- **Beleg:** Ausgeführt mit lokalen Seiten. Ob echte Anbieter so antworten, wurde nicht geprüft.

### U-21 KI-Ausfälle und Quellenfehler werden kaum erklärt

- **Code:** `resume_enhancement.py:301-306` verwirft den Fehler und liefert lokale Vorschläge.
  `resumes.py:375-380` merkt ihn sich, nach dem Hochladen erscheint er aber nicht.
  `workspace.js:50-56` zeigt bei Quellen nur "failed", obwohl `error_message` geliefert wird.
- **Beobachtet:** Bei simuliertem Ausfall lautet die Zusammenfassung "Local rule-based
  suggestions", ohne Hinweis auf den gescheiterten KI-Aufruf.
- **Erwartet:** "KI nicht erreichbar, lokale Regeln verwendet" mit Wiederholung. Pro Quelle Ursache
  und nächster Schritt.
- **Beleg:** API ausgeführt, Anzeige aus dem Code.

### U-22 Treffer liegen auf kleineren Bildschirmen weit unten

- **Code:** Bis 1280 Pixel stehen Filter, Quellen, Historie und Portale vor den Treffern
  (`styles.css:676-698`, `index.html:211-273`).
- **Beobachtet:** Beginn der Trefferliste bei Fensterbreite 1280 nach 1.257 Pixeln, bei 390 nach
  2.541 Pixeln. Ab 1366 Pixeln Breite beginnt sie bei 322 Pixeln.
- **Erwartet:** Treffer zuerst, Filter und Quellen einklappbar.
- **Beleg:** Ausgeführt.

### U-23 Lange KI-Fakten lassen sich nicht abwählen

- **Code:** Die KI darf Fakten mit bis zu 2.000 Zeichen liefern (`llm_contracts.py:136`). Das
  Bearbeiten erlaubt höchstens 255 (`library.py:20-22`).
- **Repro:** Fakt mit 400 Zeichen, Haken entfernen, speichern.
- **Beobachtet:** HTTP 422. Der Fakt bleibt bestätigt und fließt weiter in Vorschläge ein.
- **Erwartet:** Der Haken lässt sich unabhängig vom Text speichern.
- **Beleg:** API ausgeführt, mit eingefügtem Testfakt.

## Niedrig

| ID | Befund | Code | Erwartet | Beleg |
| --- | --- | --- | --- | --- |
| U-24 | Schneller Profilwechsel zeigt Portal-Links des vorherigen Profils, wenn dessen Antwort später kommt. | `app.js:511-528` | veraltete Antworten verwerfen | Ausgeführt |
| U-25 | Doppelklick auf **Create from setup** speichert den Lebenslauf zweimal. Gleiche Dateien werden auch sonst nicht erkannt. | `app.js:613-666`, `services/resumes.py:62-100` | Schaltfläche sperren, Prüfsumme nutzen | Ausgeführt |
| U-26 | Ohne Profil ist die Lebenslaufauswahl leer, aber bedienbar. | `app.js:241-247` | deaktivieren und erklären | Ausgeführt |
| U-27 | Die API nimmt eine unbekannte `active_resume_id` an. `salary_min` über gespeichertem `salary_max` löst eine unbehandelte Ausnahme aus. | `services/search_profiles.py:59-79` | 404 oder 422 | Ausgeführt |
| U-28 | Jedes Erstellen von Trefferkarten legt neue Vorschlagsläufe an und füllt die Historie der Stelle. | `services/matches.py:101-126` | vorhandene wiederverwenden | Ausgeführt |
| U-29 | Der Wischbereich ist fokussierbar, reagiert aber nicht auf Pfeiltasten. Zwei Filter haben keine Beschriftung. Die Oberfläche ist nur englisch. | `index.html:67, 221-238`, `applications.js:162-178` | Tastaturbedienung, Labels, deutsche Texte | Ausgeführt und Code |
| U-30 | Unbenutztes bleibt im Produkt: Entwurfsgalerie, `ApiClient`, `desktop_mode`, bevorzugte Firmen und Fähigkeiten ohne Wirkung. Ältere Pläne schließen Browserautomatik aus. | `app.py:134-141`, `desktop/api_client.py`, `config.py:17`, `docs/use-case-execution-plan.md:40-46` | entfernen oder anschließen | Code |

## Feature-Vollständigkeit

| Bereich | Vorhanden | Fehlt oder ist unvollständig |
| --- | --- | --- |
| Suche | 8 Arbeitgeberplattformen, 6 Feeds, Vorschau | gezielte Suche nach Titel und Ort, Seitenabruf, Suchplan, Benachrichtigung über neue Stellen |
| Trefferliste | Textfilter, Status, Sortierung | Veröffentlichungsdatum, Gehalt, Entfernung, Blättern, "neu seit letzter Suche" |
| Profil | Titel, Orte, Fähigkeiten, Sprachen, Mindestgehalt | Gehalt und Sprache wirken nur bei KI-Reihung (dokumentiert), Wunschfähigkeiten nicht bearbeitbar |
| Lebenslauf | TXT, MD, DOCX, PDF, Faktenprüfung | eigene Fakten, Sammelbestätigung, Erhalt des Layouts |
| Unterlagen | Word-Lebenslauf, Arbeitsnotizen | Anschreiben, PDF-Export, Versand der Originaldatei |
| Bewerbung | Greenhouse, Lever, Ashby mit Einzelfreigabe | Neuversuch nach Startfehler; Boards aus `.env` erhalten keine Formularhilfe (`application_browser.py:41-45`) |
| Verfolgung | neun Status, eine Notiz je Stelle | Termine, Erinnerungen, Verlauf, manuelle Stellen, Export |
| Datenschutz | nur lokal, Rückfrage vor Lebenslaufversand an die KI, Löschen des Lebenslaufs | Gesamtexport und Sicherung in der Oberfläche |

## Empfohlene Reihenfolge

1. **Falsche Ergebnisse und Datenverlust beheben:** U-04, U-05, U-01, U-06.
2. **Suche verlässlich machen:** U-02, U-12, U-13, U-03, danach U-07.
3. **Bewerbungsablauf schließen:** U-08, U-16, U-17, U-20, U-18.
4. **Bedienung klären:** U-09, U-10, U-11, U-19, U-22, U-21.
5. **Rest und Feature-Lücken** nach Bedarf.

Für die Rust-Version sind U-01 bis U-08 zugleich sinnvolle Abnahmekriterien. Ob sie dort
bereits gelöst sind, wurde hier nicht geprüft.

## Sichere Regressionstests

Die Tests beschreiben das erwartete Verhalten und nutzen weder Netz noch echte Daten. Auf HEAD
schlagen alle neun Testfälle fehl. Zum Ausführen als `tests/unit/test_audit_ui.py` speichern und
`python -m pytest -q tests/unit/test_audit_ui.py` starten.

```python
import pytest

from jobfinder_api.services import resume_documents, resumes
from jobfinder_core import CandidateProfile, JobPosting, score_job
from jobfinder_core.external_search import build_external_search_links
from jobfinder_worker import fetchers
from jobfinder_worker.application_browser import SUCCESS


def _job(**values):
    base = dict(
        source_name="x", external_job_id="1", canonical_url="https://example.invalid/1",
        company_name="Example", title="Accountant", location_raw="Sydney",
        description_text="d", required_skills=["python", "fastapi"],
    )
    return JobPosting(**{**base, **values})


def test_u02_other_continent_is_not_high_fit():
    profile = CandidateProfile(
        full_name="P", target_titles=["Accountant"], preferred_locations=["Berlin", "Germany"],
        remote_preferences=["remote", "hybrid", "onsite"], must_have_skills=["python", "fastapi"],
        resume_facts=[
            {"id": s, "fact_type": "skill", "fact_value": s, "normalized_value": s}
            for s in ("python", "fastapi")
        ],
    )
    assert score_job(_job(), profile).fit_band != "high"


def test_u03_perfect_match_without_it_skills_can_be_high():
    profile = CandidateProfile(
        full_name="P", target_titles=["Accountant"], preferred_locations=["Berlin"],
        remote_preferences=["onsite"],
    )
    job = _job(location_raw="Berlin", remote_type="onsite", required_skills=[])
    assert score_job(job, profile).fit_band == "high"


def test_u03_local_parser_finds_common_skills():
    assert resumes._extract_facts("Java, Spring, AWS, React")


def test_u04_pdf_page_marker_stays_out_of_cv(monkeypatch):
    class Page:
        def extract_text(self, **_):
            return "Max Test"

    class Reader:
        is_encrypted, pages = False, [Page()]

        def __init__(self, *_, **__):
            pass

    monkeypatch.setattr(resume_documents, "PdfReader", Reader)
    text = resume_documents.extract_text_from_pdf(b"x").raw_text
    assert "Page 1" not in text


@pytest.mark.parametrize(
    ("text", "forbidden"), [("Homeoffice", "onsite"), ("No remote work possible", "remote")]
)
def test_u12_work_mode(text, forbidden):
    assert fetchers._infer_remote_type(text) != forbidden


def test_u13_skill_false_positives():
    assert "go" not in fetchers._extract_skills("We go to market fast.")
    assert "SQL" not in [f["fact_value"] for f in resumes._extract_facts("PostgreSQL")]


def test_u15_linkedin_does_not_force_remote():
    links = build_external_search_links(
        target_titles=["Developer"], preferred_locations=["Berlin"],
        remote_preferences=["remote", "hybrid", "onsite"],
    )
    assert "f_WT=2" not in links[0].url


def test_u20_receipt_with_employer_name():
    assert SUCCESS.match("Thank you for applying to Example")
```

Weitere sinnvolle Fälle, jeweils ohne externe Aktion:

| Befund | Aufbau | Erwartung |
| --- | --- | --- |
| U-01 | `tests/integration/test_applications.py` mit `run_browser`, das `unavailable` liefert | Status unverändert, Ziel erneut verfügbar |
| U-05 | Browsertest: zwei Abschnitte ändern, einen speichern | der andere Text bleibt stehen |
| U-06 | Browsertest: zweite Statusabfrage per `page.route` abbrechen | Anzeige erreicht "completed" |
| U-07 | Simuliertes Board mit 1.500 Stellen, parallel Status ändern | kein HTTP 500 |
| U-08 | `drive` mit `send=False` und lokalem Formular, Absenden im Test | eigener Zustand für erkannte Bestätigung |
| U-10 | Ein Board nach dem Speichern ausfallen lassen, **Retry** | ursprüngliche Auswahl bleibt |
