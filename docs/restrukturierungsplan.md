# JobFINDER – Umbauplan, 23.12.2026

## Ziel und Reihenfolge

Eine Person soll auf einem frischen Windows-Rechner die App starten, ein Profil mit
oder ohne Lebenslauf anlegen, echte Stellen von Beispielen unterscheiden, Treffer
prüfen, speichern und einen belegbaren Lebenslaufentwurf exportieren können.
Jede Bewerbung wird einzeln freigegeben. Die Weboberfläche unter `/app` ist der erste
unterstützte Einstieg. Das bestehende Datenmodell und die sechs Migrationen bleiben
erhalten. Dieser Plan ersetzt die alten Prioritäten in den Alpha- und Modellplänen.

## Umsetzungsstand

Der Einzelplatzbetrieb verwendet die Weboberfläche oder dasselbe Dashboard in
Qt WebEngine. Die optionale Desktop-App startet eine eigene API. Eine Sperre
verhindert, dass beide lokalen Starter gleichzeitig dieselbe SQLite-Datei öffnen.
Migration 0007 ergänzt gespeicherte Boards und einen Index für wiederkehrende
Stellen. Die Zuordnung erfolgt pro Profil über Quelle und externe Stellen-ID.
Ereignisse enthalten die Entscheidungen, Ergebnisse die jeweiligen Stellenstände.
Migration 0008 reserviert den Formularlink vor dem Öffnen. Nach Freigabe pro
Karte kann ein sichtbares Chrome-Fenster kompatible Formulare ausfüllen und
einmal absenden. Login, CAPTCHA und individuelle Fragen übernimmt der Nutzer.
Bei unklarer Bestätigung bleibt der Status „Check submission“.

Unter **Live boards** lassen sich acht Arbeitgeberplattformen und sechs
öffentliche Stellenfeeds prüfen und speichern. 28 Portale öffnen extern.
Eine Teilwiederholung erzeugt einen eigenen Lauf für die fehlenden Quellen.
Suchmaschinenbelege einer Firma werden je Suchanfrage innerhalb eines Laufs
wiederverwendet. Die KI prüft die jeweilige Ausschreibung separat. Eine dauerhafte
Kopie kompletter Webseiten wird nicht angelegt.

**Resumes** zeigt Originaltext und Fundstellen. Die erneute Analyse ergänzt
Fakten; Korrekturen bleiben erhalten. Der Word-Export baut den Text neu auf.
Die Arbeitsblätter in Markdown und Text enthalten zusätzliche Prüfhinweise.
**Applications** fasst gespeicherte Stellen und Bewerbungsstände pro Profil zusammen.
Die Freigabe eines extern erreichbaren Mehrbenutzerdiensts bleibt außerhalb dieses
lokalen Betriebs. Siehe [Einrichtung](setup.md) und [Betrieb](operations.md).

## Befund vor dem Umbau

| Bereich | Beobachtung im Bestand | Auswirkung |
| --- | --- | --- |
| Start | `config.py` erwartet PostgreSQL, `alembic.ini` enthält eine feste SQLite-URL, das README startet nur Uvicorn. `.env` wird lokal nicht eingelesen. | Die erste Profilabfrage kann gegen eine leere oder unerreichbare Datenbank laufen. |
| Paketierung | `apps/api/Dockerfile` kopiert weder `apps/web` noch `tests/fixtures/mock_sites`. Beide Pfade werden relativ zum Python-Modul aufgelöst. | `/app` fehlt im Image; auch die Standardsuche benötigt die HTML-Dateien. |
| Ausführung | `app.py` startet nach `/execute` einen Hintergrundtask. `worker/main.py` liest gleichzeitig `pending` und `queued`. | Suche kann vor Freigabe oder doppelt laufen; mit Cloud-KI entstehen doppelte Kosten. |
| KI | `ollama_agent.py` vereint HTTP, Modellwahl, Prompts, Korrektur und Validierung. Bootstrap, Cookbook, Desktop, Compose und Tests setzen lokale Modelle voraus. | Der Start hängt von Downloads ab. Ein Tausch der URL reicht für die OpenAI Responses API nicht. |
| Lebenslauf | `services/resumes.py` extrahiert vor der Cacheprüfung. `resume_enhancement.py` fällt bei jedem KI-Fehler still auf Regeln zurück. | Wiederholte Anfragen können Geld kosten. Nutzer können die Herkunft von Ergebnissen schwer beurteilen. |
| Suche | `fetchers.py` ersetzt nur konfigurierte Beispielquellen durch Live-Connectoren. Greenhouse und Lever liefern komplette Firmenboards. `search_runs.py` verarbeitet je Treffer die Anzeige und das Unternehmen. | Ohne Konfiguration bleiben es Beispiele. Große Boards erzeugen lange Laufzeiten, hohe Kosten und lange Schreibtransaktionen. |
| Bedienung | Das Web-Dashboard hat Upload, Ergebnisse, Review, Entwürfe und Export. PySide6 setzt ein vorhandenes Profil voraus. Die Dokumentation bezeichnet bereits vorhandene Funktionen und CI als offen. | Zwei unterschiedliche Einstiege und widersprüchliche Anleitungen erschweren die erste Nutzung. |
| Datenschutz | Die API hat keine Benutzerkonten. Rohantworten und Fehlermeldungen können in Datenbank und API gelangen. | Nur lokal bereitstellen. Externe Verarbeitung von Lebensläufen sichtbar machen, Schlüssel und Inhalte aus Diagnosen heraushalten. |

## Umsetzungspakete

### P0 – Ein verlässlicher Einstieg

1. Einen Startbefehl für den Checkout anbieten: Konfiguration laden, Datenordner
   anlegen, Alembic auf genau dieselbe URL wie die API anwenden, anschließend an
   `127.0.0.1` lauschen. SQLite als Standard, bestehende explizite URLs respektieren.
2. Weboberfläche und Beispielquellen auch im Container bereitstellen. Compose auf
   API und PostgreSQL als Grundbetrieb begrenzen. Genau ein Ausführungsweg pro
   Installation; ein separater Worker braucht später eine atomare Reservierung.
3. Abnahme: leeres Verzeichnis → Start → Profil erstellen → Suche → sortierte
   Ergebnisse → speichern → Neustart → gespeicherten Treffer wiederfinden.
   Der Ablauf muss ohne Key, GPU, Redis, n8n oder Docker möglich sein.

### P0 – OpenAI und Kostenkontrolle

1. Einen gemeinsamen Adapter für `POST /v1/responses` bauen. Standardmodell
   `gpt-6.2-sol`. Modell, Basis-URL, Zeitlimit und Aktivierung konfigurierbar
   machen. Bestehende Pydantic-Verträge, Belegprüfung und Regelbewertung behalten.
2. Nur explizit eingerichtete Zugangsdaten verwenden. Den lokalen OpenCode-Key
   einmalig für diese Installation einrichten, keine automatische Suche in fremden
   Credential-Stores im ausgelieferten Code. Schlüssel nur serverseitig halten;
   bei abweichendem Ziel einen dafür konfigurierten Schlüssel verlangen.
3. Stellenextraktion, Firmenzusammenfassung, CV-Analyse, Verbesserungsvorschläge
   und Modell-Evaluation umstellen. Lokale Modellverwaltung, Downloads und
   zugehörige Endpunkte entfernen. KI-Status und Verbindungstest im Dashboard.
4. Keine Modellantworten oder CV-Texte in Fehlerdetails. `store: false` setzen,
   Anzahl KI-bearbeiteter Treffer pro Lauf begrenzen und bereits analysierte
   Lebensläufe vor dem API-Aufruf erkennen. Beim Ausfall bleiben lokale Regeln.
5. Abnahme: simulierte erfolgreiche, ungültige und abgelehnte Antworten,
   Zeitüberschreitung, fehlender Key und deaktivierte KI. Separater Live-Test
   nur mit synthetischen Daten. Modelleintrag im Katalog und API-Berechtigung
   getrennt prüfen.

### P1 – Tatsächliche Stellensuche und nachvollziehbare Ergebnisse

1. Standardmäßig nur konfigurierte Live-Quellen auswählen, andernfalls den
   Demo-Modus klar kennzeichnen. Jobportale mit externen Suchlinks separat zeigen.
   Danach geführte Einrichtung von Board-IDs mit Vorschau, letzter erfolgreicher
   Abfrage und verständlichen Hinweisen zu leeren Ergebnissen.
2. Vor der KI-Anfrage nach Titel, Ort und Arbeitsmodus priorisieren, Dubletten
   zusammenführen und das Budget auf relevante Stellen verteilen. Firmenrecherche
   je Firma und Belegstand zwischenspeichern. Quellenfehler einzeln protokollieren,
   Teilergebnisse bewahren und Wiederholen/Abbrechen im Dashboard anbieten.
3. Abnahme: ein konfiguriertes Board mit echten Links, eine ausgefallene Quelle,
   keine heimlich beigemischten Beispiele, ein zweiter Lauf ohne doppelte
   Review-Arbeit. Externe Websites nur im Rahmen ihrer Nutzungsbedingungen abrufen.

### P1 – Lebenslauf und Vertrauen

1. Vor Übermittlung Empfänger und Datenumfang anzeigen. Eigene Freigabe für
   CV-Daten, klarer lokaler Modus, Datenlöschung einschließlich Originaldateien.
2. Parsergebnis mit Textstellen, editierbaren Fähigkeiten und Bestätigung anzeigen.
   Parse-Cache nach Inhalt, Parser, Modell und Prompt versionieren. Bei einem
   Modellwechsel erneute Analyse explizit anbieten.
3. Vorschläge mit Beleg, Lücken und Herkunft anzeigen. Nur belegte und freigegebene
   Änderungen exportieren. Abnahme: TXT/PDF/DOCX → Profil → Treffer → Vorschläge
   → Freigabe → bearbeiteter Export. Unbelegte Aussagen dürfen nie übernommen werden.

### P2 – Wartbarkeit und Betrieb

1. `app.py` schrittweise in Router für Profile, Läufe, Jobs, Firmen, Lebensläufe
   und Einstellungen teilen. Gemeinsame Anwendungsdienste für API und Worker.
   HTTP-Aufrufe außerhalb von DB-Schreibtransaktionen durchführen. Bei mehr als
   einem Prozess Zustandswechsel atomar durchführen, verwaiste Läufe wiederherstellen.
2. Erst bei Bedarf stabile Stellenidentität über Läufe hinweg, Snapshots und
   Review-Historie einführen. Migration additiv, vorhandene Ergebnisse rückfüllen,
   Anzahl und Fremdschlüssel gegen eine Kopie prüfen, dann Leseweg wechseln.
3. Browser-Smoke-Test in CI, Windows- und Linux-Matrix, PostgreSQL-Integration,
   Container-Starttest. Desktop erst nach Profilanlage, Quellenwahl und identischem
   Ende-zu-Ende-Test als gleichwertigen Einstieg ausliefern.
4. Vor Netzwerkfreigabe Authentifizierung, Mandantentrennung, Quoten,
   Zugriffsschutz und Backup-Wiederherstellung testen. Bis dahin Einzelplatzbetrieb.

## Einführung und Rückweg

Vor einem Wechsel vorhandene Datenbank und Lebenslaufverzeichnis zusammen sichern.
Bei bestehenden Installationen die bisherige Datenbank-URL und den Speicherpfad
ausdrücklich setzen. Einen leeren SQLite-Start nicht als Datenmigration behandeln.
P0 benötigt keine Löschung historischer Modellmetadaten. Bei Providerproblemen KI
abschalten und mit lokalen Regeln weiterarbeiten. Für ein Rollback Programmversion
und Konfiguration gemeinsam zurücksetzen; vorhandene Docker-Volumes erhalten.
