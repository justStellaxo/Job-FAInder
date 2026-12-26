# Übergabe vom 26.12.2026

Technischer Stand zum Fortsetzen. Was fachlich offen ist, steht in der [Aufgabenliste](aufgaben.md).

## Zweige

Alle Arbeitszweige beginnen bei `e22a672` auf `rust/standalone-rework` und sind sauber committet.
Sie liegen **nur lokal**, nichts ist gepusht oder zusammengeführt.

| Zweig | Commit | Inhalt | Letzter Prüfstand |
| --- | --- | --- | --- |
| `rust/standalone-rework` | `e22a672` | Fundament: neue Bibliotheksversionen, Tabelle `files` (Schema 2), Datenfelder, Ortsdaten, Symbol, aufgeteilte Oberfläche | 110 Tests bestanden, 6 ignoriert |
| `work/betrieb` | `c66245e` | Speichern, getrennte Abläufe, geplante Suche, Verlauf, Paket, CI | 122 bestanden, 6 ignoriert; Clippy sauber mit `-A dead_code`. Ob beide Läufe den letzten Commit enthielten, ist unsicher. |
| `work/bewerten` | `f15a82c` | Passung, Umkreis, Berufe, Filter, Dubletten | **nie kompiliert** |
| `work/finden` | `27631bd` | Quellen, Portale, Übernahme per Link, Adzuna, Jobalarm-Mails | **nie kompiliert** |
| `work/unterlagen` | `ece9724` | Lebenslauf, Anschreiben, PDF, Mappe, E-Mail-Entwurf | 75 bestanden, 3 fehlgeschlagen; danach geändert und nicht erneut kompiliert |
| `work/verfolgen` | `89152eb` | Browserassistenz, Bewerbungsverfolgung, Nachweis, CSV, Sicherung | Teillauf `ui store browser`: 51 bestanden, ein Test ohne Ergebnis; Clippy und übrige Module nicht gelaufen |

Nirgends gelaufen: die ignorierten Browser-, Live- und Lasttests, ein Release-Build und der Paketbau.

## Fortsetzen

1. Arbeitsordner anlegen, zum Beispiel `git worktree add ../jobfinder-bewerten work/bewerten`.
2. Ressourcenschonend bauen (eine Aufgabe zugleich, Leerlauf-Priorität, zwei Jobs):

   ```powershell
   powershell -ExecutionPolicy Bypass -File packaging\windows\quiet.ps1 `
     -Dir ..\jobfinder-bewerten -Command "cargo check --tests"
   ```

3. Je Zweig zuerst Compilerfehler beheben, dann `cargo test`, dann
   `cargo clippy --all-targets -- -D warnings`.
4. In dieser Reihenfolge in `rust/standalone-rework` zusammenführen und nach jedem Schritt alle
   Tests laufen lassen: **betrieb, bewerten, finden, unterlagen, verfolgen.**
5. Danach `cargo test browser:: -- --ignored`, die Live-Tests, Lasttest, Paketbau und Fenstertest.
6. Dokumentation nachziehen (Sätze unten), pushen, CI abwarten. `master` erst nach Freigabe.

## Bekannte Fehler und Risiken

- **unterlagen, `tab_reaches_every_control_and_keeps_it_in_view`:** scheitert bei 425×295, ein
  fokussiertes Element wird nicht ins Bild gescrollt. Auf dem Fundament besteht der Test, die
  Ursache liegt also in den neuen Abschnitten. In `verfolgen` hat derselbe Test noch kein Ergebnis.
- **unterlagen, `unsupported_claims_are_listed_once` und `letter_bundle_and_mail_draft`:** Korrekturen
  geschrieben, nicht erneut gelaufen. Der hintere Teil des zweiten Tests lief noch nie.
- **verfolgen, `native/browser/form.rs`:** Das Formularskript ist weitgehend neu und nur auf Syntax
  geprüft. Vor jeder Nutzung muss `offline_chrome` bestehen. Die Adressform des
  Greenhouse-Direktlinks ist nicht geprüft.
- **finden, Adzuna:** Die Bedingungen verlangen an jeder Anzeige ein verlinktes Adzuna-Zeichen
  (mindestens 116×23 px), bei Schätzgehältern ein eigenes Symbol. In der Trefferliste fehlt das.
  Bis dahin nicht ausliefern. Die Grenzen 25/Minute und 250/Tag sind auf der Anbieterseite nicht belegt.
- **finden, Portale:** Die Suchadressen von StepStone, Welcome to the Jungle und englishjobs.de sind
  abgeleitet, die Startseiten von meinestadt und hokify nicht aufgerufen. Der Regeltext von StepStone
  war nicht lesbar. Greenhouse-EU-Boards laufen ungeprüft über die normale API.
- **bewerten:** `Metadata::salary_or` ist ungenutzt, der Re-Export `Facts` ergibt vermutlich eine
  Warnung. Dublettengruppen erkennen geänderte Texte nur an der Länge. Die Neubewertung von
  10.000 Stellen ist nicht gemessen.
- **betrieb:** `quick-xml 0.30` (RUSTSEC-2026-0194, -0195) kommt nur unter Linux über egui herein und
  ist in `.cargo/audit.toml` begründet ausgenommen. Die erste Neubewertung läuft im Oberflächenthread.

## Zusammenführen

Gleiche Dateien wurden mehrfach geändert (geprüft mit `git merge-tree`):

| Paar | Konflikte |
| --- | --- |
| betrieb + bewerten | `model.rs`, `store.rs`, `ui.rs`, `ui/details.rs`, `ui/results.rs` |
| betrieb + finden | `sources.rs`, `ui/search_page.rs` |
| betrieb + unterlagen | `store.rs`, `ui.rs`, `ui/tests.rs`, `ui/tests/shell.rs` |
| betrieb + verfolgen | `ui.rs`, `ui/assist.rs`, `ui/settings.rs` |
| bewerten + finden | `sources/listings.rs` |
| bewerten + unterlagen | `cv.rs`, `store.rs` |
| finden + verfolgen | `ui/details.rs`, `ui/search_page.rs` |
| unterlagen + verfolgen | `ui/apply.rs`, `ui/details.rs`, `ui/resume.rs` |

Auch ohne Textkonflikt sind diese Stellen von Hand zu verbinden:

- **`Store::save_entries`** gibt es dreimal. Die Fassung aus betrieb behalten
  (`keys: impl IntoIterator<Item = &String>`).
- **Bewertung:** In `Workspace::add` (betrieb) `Profile::judge` aus bewerten verwenden und den Grund in
  `Run.excluded` schreiben. `App::update_scores` (betrieb), `App::rate_again` (bewerten) und
  `App::rescore` (unterlagen) zu einer Funktion über `Workspace::rerank` vereinen. Neue Profilfelder,
  die die Bewertung beeinflussen (etwa `radius`), in `rules()` in `ui.rs` aufnehmen.
- **Umkreis:** `ui::filter::radius` zusätzlich auf der Suchseite einbauen.
- **Dubletten:** In `App::look_up` (verfolgen) `duplicates()` durch `Workspace::group(key)` ersetzen.
  „Gehört nicht zusammen“ schreibt in `Entry.separate`.
- **Lebenslauf löschen:** `Store::clear_cv` (verfolgen) muss auch `Entry.interview` (unterlagen) leeren.
  KI-Antworten können Zitate aus dem Lebenslauf enthalten.
- **Browserassistenz:** `assist` darf nur einmal aufgerufen werden, in verfolgen aus `details()`.
  `task_free()` und `launch_firm` aus betrieb erhalten.
- **Eigene Stellen:** Die Übernahme per Link (finden) über `App::capture` (verfolgen) speichern.
- **Vollständige Anzeigen** in `Workspace::add` auch vor Ausschnitten aus „Adzuna“ und „Jobalarm“
  schützen, bisher nur vor SearXNG.
- **Nachweis:** Die Seite aus betrieb ruft `App::report` aus verfolgen auf. PDF-Ausgabe über
  `cv::export` ergänzen, Termine neben den Wiedervorlagen zeigen.
- **Sperren während einer Suche:** `import_file` und `restore_backup` mit `self.settled()?` beginnen.
- `App.pending` und `App.cancel` heißen in betrieb anders (`App.live` für die Suche). Hintergrundarbeit
  merkt sich ihren Schlüssel selbst und verwendet nicht `app.selected`.

## Geändertes Verhalten

- Stellen mit fehlendem oder unbekanntem Ort werden trotz „Zielregion erforderlich“ nicht mehr
  ausgeschlossen, sondern neutral bewertet und gekennzeichnet.
- Der Firmenname zählt nicht mehr für Suchbegriffe und Kenntnisse.
- „Nur ausfüllen“ endet nicht mehr bei CAPTCHA, Zusatzfragen oder abweichendem Titel. Die Assistenz
  meldet diese Punkte, fasst CAPTCHA aber nie an. Automatisches Absenden bleibt so streng wie bisher.
- Der Original-Lebenslauf geht mit seinem eigenen Dateinamen an das Formular.
- `jobs.eu.lever.co` ist eine eigene Quelle „Lever EU“.

## Sätze für die Anleitung

Erst übernehmen, wenn die zugehörigen Tests nach dem Zusammenführen bestehen.

**Suche:** Eine eingefügte Karriere- oder Stellenadresse genügt, die App erkennt das Board und prüft es
mit einem Abruf. Die Websuche fragt je Zieltitel einmal, höchstens dreimal pro Lauf; Treffer sind
Suchhinweise mit Textausschnitt. „Stelle aus dem Link lesen“ ruft `robots.txt` und die Seite ab, gesperrte
Portale und private Adressen nie. Aus Jobalarm-Mails werden nur Titel, Link, Absender-Domain und Datum
übernommen, Links werden nicht geöffnet. Der Adzuna-Schlüssel liegt nur in der
Windows-Anmeldeinformationsverwaltung; Adzuna erhält Titel, Ort und Zugangsdaten.

**Bewertung:** Der Umkreis ist die Luftlinie zwischen Ortsmittelpunkten, Ortsdaten von GeoNames
(CC BY 4.0), ohne Netzabfrage. Volle Punkte für Kenntnisse gibt es ab fünf gefundenen Einträgen, bei
kürzeren Listen ab allen. Verneinte Erwähnungen zählen nicht. Angaben „Aus Text erkannt“ stammen aus
einfachen Regeln und können falsch sein. Dieselbe Stelle aus mehreren Quellen erscheint einmal.

**Unterlagen:** Lebensläufe als PDF oder DOCX bis 10 MB bleiben unverändert gespeichert. Anlagen müssen PDFs
sein; verschlüsselte werden abgelehnt, digitale Signaturen gelten in der Mappe nicht mehr. PDFs nutzen
Helvetica mit westeuropäischen Zeichen, andere Zeichen werden vor dem Export genannt. Der E-Mail-Entwurf
ist eine lokale `.eml`-Datei, die App verschickt nichts. Die Prüfung auf unbelegte Angaben kann unnötig
warnen und Fehler übersehen.

**Bewerben:** Automatisch abgesendet wird nur nach ausdrücklichem Klick und nur bei Formularen ohne weitere
Fragen. „Beworben“ setzt die App nur nach angezeigter Bestätigung oder deiner Angabe. Eine zu Unrecht
aufgehobene Sperre kann zu einer doppelten Bewerbung führen. Hinweise auf auffällige Textstellen sind kein
Urteil; ohne Hinweis ist eine Anzeige nicht geprüft. Ob eine Behörde den Nachweis anerkennt, bitte dort
erfragen.

**Betrieb:** Treffer werden nach jeder Quelle gespeichert. Die geplante Suche ist standardmäßig aus, läuft
alle 6, 12 oder 24 Stunden bei geöffneter App, holt höchstens eine verpasste Suche nach und bewirbt nie.
„Nicht mehr gefunden“ gilt nur nach vollständigem Abruf eines Arbeitgeberboards. `Strg+1` bis `Strg+7`
öffnen die Seiten. Die Versionssuche fragt nur auf Klick bei GitHub nach und lädt nichts herunter.

In [rust-browser.md](rust-browser.md) sind die Dateinamen (`resume.pdf`), `supported` und das Ende der
Automatik bei Zusatzfragen anzupassen. In [rust-abnahme.md](rust-abnahme.md) gilt dann, dass macOS in der
CI nur noch auf manuellen Start gebaut wird.
