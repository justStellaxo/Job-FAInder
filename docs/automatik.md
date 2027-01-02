# Automatik für die tägliche Stellensuche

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
