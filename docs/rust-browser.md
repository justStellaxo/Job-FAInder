# Formularassistenz der nativen App

Die Assistenz ist optional. Verwende sie nur, wenn der Anbieter dies erlaubt.
Prüfe vor jedem Start Stelle, Arbeitgeber, Kontaktangaben und die konkrete
Datei. **Auch „Nur ausfüllen“ kann bereits Daten und den gesamten Lebenslauf
an den Anbieter übertragen.** Die Seite kann Eingaben speichern und Dateien
sofort hochladen. Das Schließen des Fensters ruft diese Daten nicht zurück.

## Ablauf und Grenzen

* Bei einer Arbeitgeberliste fragt der erste Klick den aktuellen Stand ab.
  Erst nach der Rückmeldung öffnet ein zweiter Klick die Originalanzeige
  oder startet genau die gewählte Formularaktion. Die Prüfung gilt zwei Minuten.
  Bei einer fehlenden oder geschlossenen Anzeige oder einem Abruffehler
  erscheint eine Warnung. Vor der Bestätigung ist kein Formular reserviert.
  Bei geänderten Anzeigendaten die Quelle erneut durchsuchen und den neuen
  Stand prüfen. Links zu reinen Browserportalen bleiben manuell.
* Die App startet einen installierten Chrome oder Chromium in einem eigenen
  sichtbaren Fenster mit temporärem Profil. Die Assistenz verwendet weder
  vorhandene Browserprofile noch Python, Node oder einen separaten WebDriver.
  Für den Start bis zum leeren Tab sind bis zu 60 Sekunden vorgesehen.
  Während der Prüfung bitte nicht gleichzeitig selbst absenden.
* Die Stelle muss aus der zugehörigen Arbeitgeberliste stammen. Der Link
  allein, zum Beispiel aus einem manuellen Eintrag oder aus der Websuche,
  reicht für die Assistenz nicht. Unterstützt werden direkte HTTPS-Links auf
  `boards.greenhouse.io`,
  `job-boards.greenhouse.io`, `job-boards.eu.greenhouse.io`, `jobs.lever.co`,
  `jobs.eu.lever.co` und `jobs.ashbyhq.com`. Die Assistenz entfernt Parameter
  und Fragmente und ergänzt für Lever `/apply`, für Ashby `/application`.
  Liegt eine Greenhouse-Stelle auf der Seite des Arbeitgebers, öffnet die App
  das zugehörige Greenhouse-Formular und füllt es nur aus. Vor der Freigabe
  siehst du die vollständige Zieladresse des Formulars. Der direkte und der
  eingebettete Weg zur gleichen Stelle teilen sich die Versandsperre. Dieses
  eingebettete Formular wurde ausschließlich lokal nachgestellt. Andere
  Karriereseiten bleiben manuell.
* Vor der ersten Eingabe vergleicht die App den freigegebenen Stellentitel
  mit der sichtbaren Überschrift. Fehlt sie, gibt es mehrere oder weicht
  der Text ab, bleiben Kontakt und Datei bei dir. Prüfe die Stelle selbst
  im Browser. Ändert sich der Titel nach einer Eingabe, stoppt die App und
  die Sperre bleibt bestehen.
* Sie sucht eindeutige Felder für Vor- und Nachname oder vollständigen Namen,
  E-Mail, gegebenenfalls Telefon und genau einen Lebenslauf. Sie ersetzt keine
  abweichenden Eingaben oder vorhandenen Anhänge. Das Modul akzeptiert PDF und
  DOCX bis 10 MiB. Es prüft nur Dateiendung und Anfangsbytes und übergibt die
  Datei unverändert unter ihrem eigenen Namen, ohne Ordner. Metadaten im
  Dokument bleiben erhalten.
* **Nur ausfüllen** löst keinen Absende-Klick aus. Zusatzfragen, Einwilligungen
  und CAPTCHA bleiben unberührt. Die App zeigt bis zu 30 Hinweise zu
  erkannten offenen Pflichtfeldern und weiteren Prüfschritten. Pro Hinweis
  erscheinen bis zu 160 Zeichen, auch im Verlauf der Stelle. Prüfe alle
  Fragen auf der Seite, auch freiwillige Angaben. Bei einer erkannten
  Anmeldung, einem fremden Empfänger oder einem bereits abgeschlossenen
  Formular trägt sie nichts ein. Bei einzeln genehmigtem
  Versand ist höchstens ein Klick möglich. Voraussetzungen sind u. a. dieselbe
  Formularadresse und dasselbe Dokument, eine unveränderte eindeutige
  Hauptüberschrift, ein eindeutiger sichtbarer Absende-Button und unveränderte
  Kontaktdaten samt Anhang. Native HTML-Formulare müssen POST verwenden.
  Bei Zusatzfragen, Auswahlelementen, freien Textbereichen, unbekannten
  Elementen, Einwilligungen, erkannten Login- oder
  CAPTCHA-Schritten, manuellen Eingriffen oder Zweifeln endet die Automatik.
  Bitte im Browser selbst prüfen und bei Bedarf dort abschließen. Es gibt
  keine automatische Fortsetzung nach einer Sicherheitsabfrage.
* Eine Bestätigung setzt voraus, dass nach dem Klick das Formular verschwindet
  und im selben Dokument eine eindeutige, sichtbare deutsche oder englische
  Eingangsbestätigung zweimal hintereinander zu sehen ist. Bei einer
  namentlichen Bestätigung muss der Arbeitgeber mit dem der Stelle
  übereinstimmen. Der Hinweis belegt nur die Anzeige auf der Seite.
  Andere Texte, Seitenwechsel, ein Verbindungsabbruch nach dem Klick oder eine
  ausbleibende Bestätigung führen zu **Versand unklar**. Vor jedem weiteren
  Schritt den Eingang beim Arbeitgeber oder im Postfach prüfen. Kein
  automatischer Wiederholungsversuch.

## Was nach der Übergabe zu tun ist

- **Im Browser weiterarbeiten** heißt, dass du das Formular dort selbst
  prüfen und gegebenenfalls absenden musst. Die App erkennt deine späteren
  Schritte im Browser nicht. Prüfe vor **Ich habe die Bewerbung abgesendet**
  das angezeigte Datum. Bei leerem Datumsfeld übernimmt die App den heutigen Tag.
  Liegt der Versand zurück, wähle **Bewerbungsdatum ändern** und trage das
  tatsächliche Datum ein. Die Bestätigung übernimmt dieses Datum für den
  Nachweis. Sie übermittelt keine Daten.
- Bei **Versand prüfen** kontrolliere das Portal und dein Postfach. Nur
  wenn du sicher bist, dass keine Bewerbung abgesendet wurde, darfst du
  **Sperre aufheben** wählen. Eine Statuskorrektur allein hebt die Sperre
  nicht auf. Die Sperre gilt für die Formularadresse in allen Profilen,
  auch wenn dort später eine andere Stelle steht.
- Mit **Ursprüngliche Bewerbung öffnen** gelangst du zu der Bewerbung,
  die das Formular benutzt hat. Nur dort kannst du den Versand klären.
  Sind mehrere Bewerbungen zugeordnet, bleibt die Sperre bestehen. Kann
  die App frühere Bewerbungen nicht verlässlich prüfen, fehlt die
  Möglichkeit zum einmaligen Absenden. Öffne die Stelle nach Beheben
  der Ursache wieder.
- **Versandsperre ohne Zuordnung** kann etwa nach einer Profillöschung oder
  Wiederherstellung erscheinen. Prüfe alle Profile, das Portal und das
  Postfach. **Sperre für alle Profile aufheben** erfordert eine eigene
  Bestätigung. Bei Zweifeln die Sperre bestehen lassen.
- Ändern sich zwischen Prüfung und Übergabe die Stelle, der Kontakt oder
  das Dokument, prüfe die aktuellen Angaben erneut. Beim Schließen der App
  kann eine laufende Übergabe noch Zeit brauchen. Warte auf das Ergebnis.

## Betrieb und Integration

`Target` entsteht nur aus geprüften Adressen. Vor `assist` muss der Aufrufer Quelle,
Mandant und Stellen-ID mit dem gespeicherten Angebot abgleichen, die Freigabe
für genau diese Stelle einholen und das Ziel dauerhaft gegen Wiederholung
sperren. Die Sperre fällt nur, wenn nichts übertragen wurde oder der Nutzer das
bestätigt. Für die Titelprüfung beim Ausfüllen zählt genau eine sichtbare
Hauptüberschrift (`h1` oder die entsprechende zugängliche Überschrift der
ersten Ebene) oder die Stellenüberschrift `.posting-headline h2`. Leerraum
wird vereinheitlicht. Ein Absende-Klick erfordert zusätzlich ein eindeutiges
`h1`. Auch während des Ausfüllens wird der Titel erneut verglichen.
`assist` blockiert und gehört in einen Hintergrundthread. Gleichzeitig ist
nur ein Aufruf im Prozess zugelassen. Statusmeldungen enthalten keine
Formularwerte, Dateipfade oder Protokollantworten. Von der Seite stammen nur die
Bezeichnungen offener Fragen.

Rust steuert einen einzelnen Tab über das Chrome DevTools Protocol (CDP).
Die DOM-Prüfungen laufen als JavaScript in einem isolierten Browserkontext.
Die Website selbst kontrolliert ihre Skripte und Datenübertragungen. Das Modul
kann deren Verhalten oder die Vollständigkeit der Sicherheitsabfragen nicht
garantieren. Ändern Anbieter ihre Formulare, kann eine manuelle Bewerbung
erforderlich sein.

CDP nutzt einen zufälligen lokalen Port auf `127.0.0.1`. Andere lokale
Prozesse könnten bis zum Schließen des Browsers darauf zugreifen. Nur auf
vertrauenswürdigen Geräten verwenden und das separate Fenster nach Gebrauch
schließen. Die App beendet ihre Verbindung nach der Assistenz und versucht,
das Profil nach Browserende zu löschen. Bleiben Profil oder Lebenslaufkopie
nach einem vorzeitigen App-Ende zurück, versucht die App beim Start erneut
aufzuräumen. Dazu muss die letzte Änderung des Profilordners mindestens
60 Sekunden zurückliegen und die Browser-Sperrdatei fehlen.
Nach einem Browserabsturz unter
Linux oder macOS können Profildaten liegen bleiben. Unter macOS beendet erst
Cmd+Q den Browser, das Schließen des Fensters genügt nicht.

## Tests ohne Bewerbungen

```sh
cargo test --offline browser::tests
cargo test --offline browser:: -- --ignored --skip local_lever_form
```

Der zweite Test erfordert einen installierten Browser und läuft nur im
Test-Build ohne sichtbares Fenster. Die Testnavigation akzeptiert ausschließlich
lokale `data:text/html`-Seiten. Die Fixtures verwenden erfundene Kontakte und
synthetische Bytes. Eine Content Security Policy blockiert externe Ressourcen
und Formularübertragungen. Geprüft werden u. a. Ausfüllen ohne Klick,
Sicherheitsabfragen, geänderte Felder oder Ziele, manuelle Eingriffe,
einmaliges Klicken sowie eindeutige und fehlende Bestätigungen. Diese Tests
belegen keine Kompatibilität mit aktuellen Live-Formularen. Ein separater
[Test mit einer lokal gespeicherten Lever-Seite](formularpruefung.md)
benötigt eine eigene, leere HTML-Kopie.
