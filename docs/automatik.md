# Automatik für die tägliche Stellensuche

[Rundgang mit Beispieldaten](automatik-rundgang.md) · [Einrichtung](rust-desktop.md#automatik-im-entwicklungsstand-nach-050)

Arbeitsplan und Abnahme vom 02.01.2027. Ausgangspunkt ist 078206e.
Ziel ist eine kurze Tagesübersicht mit begründeten Empfehlungen, neuen Nachrichten und Fristen.
Alle Freigaben sind freiwillig. Bewerbungen, externe Formulare, Links und Versand bleiben in der Hand der Person am Rechner.

## Vorbereitung und Reihenfolge

1. Einen leeren temporären Arbeitsbereich mit zwei fiktiven Profilen, unterschiedlichen Suchbegriffen, örtlichen Testdaten und festen Zeitpunkten anlegen. Keine echten Konten, Adressen oder Bewerbungen verwenden.
2. Zuerst Hintergrundbetrieb und Suchaufträge mit Fehlerbehandlung testen (G1, G2, G7). Danach Bewertung, Rückmeldungen und Entwürfe (G3, G8, G5), Posteingang und Hinweise (G6, G4) verbinden.
3. Je Abschnitt die unten beschriebenen Fälle einzeln und dann gemeinsam ausführen. Für lokale Rust-Tests im Projektordner `cargo test --locked` verwenden. Die jeweiligen Testfilter und Ergebnisse werden bei der Umsetzung ergänzt.
4. Zum Schluss die Tagesübersicht vom ersten Start über einen Neustart bis zur abgeschalteten Automatik prüfen. Bei einem Fehler den betroffenen Fall ergänzen, die Ursache korrigieren und die Abnahme wiederholen.

## G1 · Betrieb ohne Fenster und Windows-Anmeldung

- Neu starten und ohne Zustimmung schließen. Es darf kein Hintergrundlauf beginnen.
- Hintergrundbetrieb einschalten, schließen und bei geschlossenem Fenster einen fälligen Auftrag verarbeiten. Einen zweiten Start simulieren. Es darf nur ein Prozess schreiben. Beim Öffnen muss die Oberfläche übernehmen und das Ergebnis laden.
- Windows-Start mit einem Programmpfad mit Leerzeichen einrichten, Ziel und Argument kontrollieren, erneut einrichten und entfernen. Einen Fehler der Einrichtung sichtbar machen. Tests dürfen den echten Autostart nicht verändern.
- **Bestanden**, wenn sich der Dienst abschalten lässt, ohne Freigabe inaktiv bleibt und beim Wechsel keine Daten verloren gehen.

## G2 · Mehrere gespeicherte Suchen

- In Profil A zwei verschiedene Suchen und in B eine weitere speichern. Nur zwei freigeben. Uhr vor, auf und weit hinter den Termin setzen und neu starten.
- Ergebnisse derselben Stelle zweimal liefern. Treffer, Lauf und Zeit je Profil prüfen. Eine laufende Suche darf die aktuellen Eingabefelder und den gewählten Nutzer nicht verändern.
- Auftrag deaktivieren, gespeicherte Kriterien ändern und Profil entfernen. Alte Freigaben dürfen keine geänderten Anfragen auslösen.
- **Bestanden**, wenn alle fälligen freigegebenen Aufträge nacheinander laufen, Überschneidungen keine zweite Stelle erzeugen und verpasste Perioden höchstens einen Nachhollauf auslösen.

## G3 · Erklärbare Auswahl

- Eine passende, eine zu schwache, eine ausgeschlossene und eine abgelaufene Anzeige sowie ein Duplikat einlesen. Grenzwert genau auf den Wert der passenden Anzeige setzen.
- Gründe und Reihenfolge kontrollieren. Auch nach positivem Feedback dürfen Ausschluss und Ablauf nicht umgangen werden.
- **Bestanden**, wenn nur eindeutige passende Stellen mit nachvollziehbaren Gründen in der Auswahl landen. Andere Treffer bleiben im bisherigen Verlauf zugänglich.

## G4 · Hinweise und Fristen

- Benachrichtigungen auslassen, danach einschalten. Eine neue passende und eine unpassende Stelle einspielen. Eine Wiedervorlage auf heute und eine auf morgen setzen.
- Zweimal prüfen und den Arbeitsbereich neu öffnen. Am Folgetag nochmals prüfen. Den Systemdienst ausfallen lassen.
- **Bestanden**, wenn Wiederholungen unterbleiben, nur relevante Ereignisse gemeldet werden, der Sperrbildschirm keine persönlichen Angaben zeigt und Ergebnisse in der App erreichbar bleiben.

## G5 · Bewerbungsentwürfe

- Eine Stelle mit Anforderungen und einen fiktiven Lebenslauf mit passenden und fremden Erfahrungen wählen. Einmal vorbereiten, beide Entwürfe öffnen und mit den Ausgangstexten vergleichen.
- Erneut vorbereiten, vorhandene eigene Texte kontrollieren und mit fehlendem Lebenslauf wiederholen. Keine Fähigkeiten oder Stationen erfinden.
- **Bestanden**, wenn Anschreiben und stellenbezogener Lebenslauf zusammen zur Prüfung vorliegen, eigene Texte geschützt bleiben und kein Versand oder Bewerbungsstatus ausgelöst wird.

## G6 · Freigegebener Posteingang

- Einen lokal synchronisierten Mailordner mit synthetischen EML-Dateien für Jobalarm, Einladung, Absage, unbekannten und mehrdeutigen Absender anlegen. Erst nach individueller Ordnerfreigabe einlesen.
- Zweimal einlesen, defekte und übergroße Nachrichten hinzufügen, die Freigabe entziehen und eine weitere Datei hinzufügen. Keine Anhänge ausführen, entfernten Inhalte laden oder Zugriffsdaten speichern.
- **Bestanden**, wenn Nachrichten ohne Doppelungen erscheinen, eindeutige Zuordnungen prüfbar sind und Unsicherheit oder Widerruf keine automatischen Änderungen an Bewerbungen auslösen.

## G7 · Ausfälle und Wiederholung

- Eine funktionierende und eine gestörte Quelle im selben Lauf simulieren. Erfolgreiche Ergebnisse sichern und den Fehler benennen. Vor und nach der Wartezeit erneut prüfen.
- Ausfall wiederholen, Neustart simulieren und Wiederholungsgrenze prüfen. Anschließend eine erfolgreiche Antwort liefern. Eine leere erfolgreiche Antwort gesondert prüfen.
- **Bestanden**, wenn nur gestörte Quellen begrenzt und mit Wartezeit erneut laufen, der Fehler sichtbar bleibt und sich bei Erholung erledigt.

## G8 · Lernen aus Entscheidungen

- Die Reihenfolge zweier vergleichbarer Treffer festhalten. Ähnliche Stellen merken und ignorieren, danach neu bewerten. Den Einfluss mit der Begründung abgleichen.
- Ein zweites Profil prüfen. Lernen abschalten bzw. zurücksetzen und neu öffnen. Harte Filter erneut testen.
- **Bestanden**, wenn der Einfluss begrenzt, lokal, erklärbar und rückgängig zu machen ist und kein Profil ein anderes beeinflusst.

## Gemeinsame Freigabe

Vor dem Übernehmen auf `master` müssen Formatierung, Clippy mit Warnungen als Fehler, die vollständige Testsuite und die integrierte Ablaufprüfung erfolgreich sein. Betriebssystemprüfungen und Grenzen der Testumgebung getrennt ausweisen. Keine Veröffentlichung einer neuen Version.

Abschlussfrage nach jedem Durchgang

> was meinst du brauchen wir drigend noch damit das als autmatisches tool zu gebrauchen ist

Für jeden dringenden Befund Funktion, Fehlerfall, Prüfablauf und Bestehensbedingung ergänzen. Erst nach Behebung und erneuter Abnahme den geprüften Stand auf den vorhandenen Hauptzweig übernehmen.

## Erste Abnahme und Nachprüfung

Die erste vollständige Prüfung deckte eine verschobene Tastaturreihenfolge und einen verdeckten Importbericht auf. Der neue Bereich folgt jetzt der Datensicherung. Danach bestanden alle 1.316 regulären Tests, Formatierung, Clippy und der Linux-Fenstertest. Der Quellstand ist b7d512d.

Beim Durchgehen der Abschlussfrage ergaben sich drei weitere dringende Fälle. Diese ergänzen die acht Gates.

- **G2 und G4 · Nachricht im anderen Profil.** Bei offenem A einen Treffer und eine Einladung für B einspielen. Prüfen, dass ein kurzer Hinweis auf B sichtbar wird und mit einem Klick zu dessen Tagesansicht führt. Das Fenster darf das Profil nie selbständig wechseln.
- **G2 und G7 · Beschädigtes Profil.** In einem temporären Arbeitsbereich drei Suchen freigeben. Die Daten des mittleren Profils gezielt unlesbar machen. Die anderen beiden müssen weiterlaufen. Die App muss den Ausfall anzeigen und darf keine Abfragen mit Ersatzdaten schicken.
- **G1 und G6 · Freigaben nach einem Datenwechsel.** Freigegebene Suche und Mailordner anlegen, eine Datenbanksicherung wiederherstellen und mit denselben Profilnummern neu öffnen. Ohne erneute Freigabe müssen neue Suchen und Ordnerzugriffe ausbleiben. Eine reine Vorschau darf bestehende Freigaben nicht ändern.

## Reproduzierbare Prüfungen

Im Projektordner sind alle folgenden Filter mit `cargo test --locked <Filter>` ausführbar. Die Rust-Tests erzeugen die Profile, Anzeigen und Maildateien selbst. Es werden weder ein Modell noch ein echtes Postfach benötigt.

| Gate | Testfilter | Geprüftes Verhalten |
| --- | --- | --- |
| G1 | `headless_worker_yields`, `windows_startup_quotes` | Ohne Freigabe inaktiv, exklusiver Zugriff, Übernahme und Abschalten, Pfad mit Leerzeichen und ungültige Werte |
| G1 unter Windows | `register_and_remove_in_an_isolated_test_key` | Zweimal eintragen, Ziel mit Argument auslesen, entfernen und Fehlen bestätigen |
| G2 | `profiles_and_saved_searches`, `automation_opens_the_other` | Intervalle, Nachholen, mehrere Profile, Name und Eingabefelder unverändert, direkter Sprung zur Nachricht |
| G3 | `exact_cutoff_expiry` | Grenzwert, Doppelung, Firmenausschluss und abgelaufene Anzeige |
| G4 | `deadlines_are_opt_in`, `automation_from_settings` | Tageswechsel, Sperre gegen doppelte Meldungen, Fehler des Systemdienstes und zugängliche Übersicht |
| G5 | `pair_uses_only`, `automation_from_settings` | Textbelege, keine negierten Kenntnisse übernehmen, beide Entwürfe speichern, keine Statusänderung |
| G6 | `mail::inbox::`, `mailbox_requires_consent`, `backup_preview_preserves` | MIME, mehrdeutige Zuordnung, ungültige Dateien, Widerruf, Wiederherstellung |
| G7 | `partial_failures_retry`, `broken_profile_does_not_block` | Zwei zeitlich begrenzte Wiederholungen, Erholung, isolierter Profilfehler |
| G8 | `feedback_is_bounded` | Begrenzter Einfluss, Begründung, Profiltrennung, Abschalten und harter Ausschluss |

### Prüfung mit echtem Fenster unter Linux

Nach `cargo build --locked` in einer Umgebung mit Xvfb und Python-Xlib ausführen.

```sh
timeout 90 xvfb-run -a -s '-screen 0 1650x1200x24' python3 packaging/linux/automation.py target/debug/jobfinder
```

Der Test öffnet ein eigenes temporäres Profil, schließt das Fenster zunächst ohne und dann mit Freigabe, prüft die Prozesssperren und legt erst nach dem Schließen eine Einladung ab. Beim erneuten Öffnen muss die Oberfläche den Arbeitsbereich übernehmen. Nach dem Abschalten muss die Sperre frei und die Einladung genau einmal gespeichert sein.

## Ergebnis der zweiten lokalen Abnahme

Am 02.01.2027 bestanden `cargo fmt --check`, `cargo clippy --locked --all-targets -- -D warnings` und `cargo test --locked` mit **1.319 bestandenen Tests und null Fehlern**. 19 gesonderte Prüfungen gehören nicht zum regulären Lauf. Der erneute Fenstertest unter Linux bestand ebenfalls. Die drei Nachprüfungen sind grün. Tastaturfokus und Importbericht blieben erreichbar.

**Abschlussfrage**

> was meinst du brauchen wir drigend noch damit das als autmatisches tool zu gebrauchen ist

Für die freigegebenen Suchen, die lokale Postauswertung und die Entwurfserstellung gibt es nach der Nachprüfung keinen weiteren dringenden Funktionsbefund. Der [Plattformtest unter Windows und Linux](https://github.com/justStellaxo/Job-FAInder/actions/runs/53230369652) bestand. Der geprüfte Stand [3a48c40](https://github.com/justStellaxo/Job-FAInder/commit/3a48c40110c0e55531ef01b7f04d612e95aa9f3e) wurde am 02.01.2027 auf `master` übernommen.

**Grenzen der Abnahme.** Windows prüft die Autostart-Registrierung in einem eigenen Testschlüssel. Eine echte Anmeldung am persönlichen Rechner und die Darstellung von Meldungen bei aktivem Ruhemodus sind damit nicht geprüft. Die Ordneranbindung setzt einen lokalen EML-Export oder eine entsprechende Synchronisation voraus. Sie unterstützt keine direkte Anmeldung bei einem Mailanbieter. Die Einordnung ist ein Vorschlag. Es gab keinen Test mit privaten Nachrichten, echten Bewerbungen oder tatsächlichem Versand.
