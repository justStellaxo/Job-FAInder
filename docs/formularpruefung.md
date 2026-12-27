# Prüfung der Formularassistenz

Stand 27.12.2026. Für automatisierte Eingaben wurde bei den drei geprüften
Anbietern kein ausdrücklich frei zugängliches Testformular gefunden.

| Anbieter | Dokumentierter Testzugang |
| --- | --- |
| [Greenhouse](https://support.greenhouse.io/hc/en-us/articles/17053185557787-Use-a-sandbox) | Eigene Testumgebung der Organisation mit separaten Anmeldedaten oder Einladung. |
| [Lever](https://hire.lever.co/developer/partner) | Der Anbieter richtet den Testzugang nach Freigabe der Partnerintegration ein. |
| [Ashby](https://www.ashbyhq.com/integrations-directory) | Eine Testumgebung wird nach Prüfung und Freigabe der Integration bereitgestellt. |

## Änderungen nach der Vorabversion 0.1.2

In der Vorabversion 0.1.2 ist bei einer Pflichtfrage mit gruppierten
Antworten ein Klick trotz offener Frage möglich. Für diese Version empfehlen
wir, das Formular selbst auszufüllen und zu prüfen.

Am 27.12.2026 zeigte `offline_chrome` vor der Korrektur einen Klick statt
null. In der Entwicklungsversion sperren offene Angaben und sichtbare
Einwilligungstexte das Absenden. Eine zweite Prüfung direkt vor dem Klick
erfasst auch neu eingeblendete Fragen. Ein Newsletter daneben und die
Adresse einer Referenzperson bleiben leer. Verschwindet das Formular nach
einer Eingabe, bleibt der Versand ungeklärt und gesperrt. Der Bericht
prüft, ob der angehängte Lebenslauf noch im Dateifeld steht.

Die neue Prüfung
`reviewed_form_checks_the_visible_posting_before_and_during_each_transfer`
verwendet denselben Einstieg wie die App und zusätzlich kontrollierte
Eingabeereignisse. Im ersten Versuch erhielt eine Seite mit fremdem
Stellentitel einen Testnamen, eine fiktive E-Mail-Adresse und eine
Dateiattrappe. Nach der Korrektur blieben die Felder bei fremder,
fehlender, verborgener oder doppelter Überschrift in beiden Betriebsarten
leer. Wechselte die Überschrift nach der ersten Eingabe, blieben E-Mail
und Datei leer und der Versuch galt als ungeklärt. Eine einzelne passende
Stellenüberschrift der zweiten Ebene nach dem Muster von Lever erlaubte nur
das Ausfüllen. Die lokale Testseite mit passendem Haupttitel registrierte
genau einen Klick nach der ausdrücklichen Einzelfreigabe. Ein zusätzlicher
Titelwechsel nach dem letzten Bericht und unmittelbar vor der Aktion
ergab null Klicks. Danach warnt die App vor dem Absenden und behält die
Sperre bei. Der Oberflächentest
`the_hosted_form_displays_its_actual_destination_and_keeps_the_shared_lock`
prüft unabhängig davon, dass auch für ein eingebettetes Formular schon
vor der Freigabe die tatsächliche Zieladresse angezeigt wird.

Am 27.12.2026 bestand auch der [Paketstand 0.2.0](https://github.com/justStellaxo/Job-FAInder/commit/416987d)
den Test `offline_greenhouse_questions` und die oben genannten Prüfungen
sowie `profile_is_locked_while_in_use_and_deleted_afterwards`.
Der Prüflauf mit Chrome for Testing 159.0.8154.112 unter Linux nutzte
ausschließlich lokale Testformulare und erfundene Daten. Bubblewrap trennte
die Testumgebung vom Netzwerk. In diesem Lauf war die zusätzliche interne
Chrome-Sandbox im Testbrowser deaktiviert. Die Startoptionen des Browsers in
der Anwendung haben sich nicht geändert. Die drei Formulartests und die
Prüfung der Profilsperre waren erfolgreich.

## Eine echte Lever-Vorlage lokal ausfüllen

Am 27.12. wurde die leere [Bewerbungsseite einer Unzer-Stelle](https://jobs.eu.lever.co/unzer/5f5eea30-bf44-4225-9cb6-56fd3397e1c8/apply)
einmal als HTML abgerufen. Der Link kann nach Ende der Ausschreibung ablaufen.
Nur das Formular aus dieser Datei wurde in der Prüfung verwendet. Die Kopie
gehört weder zum Repository noch zum Download. Der Test lief in einer
Linux-VM ohne Netzwerkkarte mit Chrome for Testing 159.0.8154.112 und
eingeschalteter Browser-Sandbox. Nur die lokale Loopback-Verbindung zum
Browser war verfügbar.

Der Test `local_lever_form` verwendet ein leeres Formular ohne Zieladresse,
ersetzt die Überschrift durch „Musterstelle“ und sperrt externe Ressourcen,
Seitenskripte und Versand per Content Security Policy. Die Assistenz trug
Vor- und Nachname ins gemeinsame Namensfeld ein, dazu eine Testadresse,
eine fiktive Telefonnummer und eine lokale PDF-Attrappe. Drei Pflichtfragen
und das CAPTCHA blieben offen. Die drei Fragen werden jetzt mit dem sichtbaren
Fragetext angezeigt. Vorher erschienen zum Teil interne Feldnamen oder Platzhalter.
Alle weiteren Felder, Auswahllisten und Einwilligungen waren unverändert.
Das Formular registrierte weder einen Klick noch ein Absendeereignis.

Bei hoher Auslastung scheiterten einzelne Versuche an den getrennten
Zeitlimits für den Start und die Verbindung zu Chrome. Für die gesamte
Startphase bis zum leeren Tab stehen jetzt 60 Sekunden zur Verfügung.
Ein lokaler Test prüft, dass die App bei bereits abgelaufenem Zeitlimit
keinen Befehl über die Verbindung schickt. Mit der Änderung gelangen zwei
Durchläufe mit derselben Datei in der isolierten VM, einmal auch während
des parallelen Release-Builds. Der gesamte Test einschließlich Start,
Ausfüllen, Vergleich und Schließen dauerte 55 beziehungsweise 68 Sekunden.
Weitere Durchläufe auf `a3b6192` und `4dafe85` dauerten 41 und 24 Sekunden.
Es blieben dieselben vier Eingaben offen und es gab keine Übermittlung.
Das belegt die Feldzuordnung im gespeicherten HTML.
Das Verhalten der Anbieterskripte und der tatsächliche Upload bleiben offen.

Für eine Wiederholung eine eigene, öffentlich freigegebene und leere
Lever-Vorlage ohne persönliche Daten im Offline-Testsystem bereitstellen.
Der Test setzt dieselben Feldtypen und offenen Pflichtfragen voraus.

```sh
JOBFINDER_TEST_LEVER_HTML=/absoluter/pfad/leer.html \
  cargo test --offline --locked --release browser::tests::local_lever_form -- --ignored --exact --nocapture
```

## Greenhouse-Stichprobe und lokaler Nachbau

Zwei anonyme GET-Anfragen an die [öffentliche Greenhouse Job Board API](https://docs.greenhouse.io/job-board.html)
lieferten eine Stellenliste und das [Fragenschema einer einzelnen Münchner Stelle](https://boards-api.greenhouse.io/v1/boards/contentful/jobs/8327853?questions=true).
Beide Anfragen ergaben HTTP 200. Der zweite Link kann nach Ende der Ausschreibung ablaufen.
Die Anfragen enthielten keine Kontaktdaten oder Dateien. Es gab keine Eingaben auf
einer fremden Seite und keinen Versand.

Der Test `offline_greenhouse_questions` in [native/browser/tests.rs](../native/browser/tests.rs)
bildet die Feldtypen und Pflichtangaben dieser Stichprobe nach. Die API lieferte
elf allgemeine Fragen und drei Ortsfelder. Das lokale Formular enthält getrennte
Namen, E-Mail als gewöhnliches Textfeld, optionales Telefon, jeweils einen Datei-
und Texteingang für Lebenslauf und Anschreiben, zwei Pflicht-Auswahllisten,
drei optionale Textfelder, den Wohnort und zwei verborgene Koordinatenfelder.
Beschriftungen und Daten sind erfunden. Quelltext und Skripte des Arbeitgebers
wurden nicht übernommen.

## Was der Browser geprüft hat

Der [Plattformlauf](https://github.com/justStellaxo/Job-FAInder/actions/runs/52042807614)
bestand unter Windows und Ubuntu mit den folgenden Prüfungen.

1. Im ersten Durchlauf ist die Versandoption im Test aktiv. Die Assistenz darf
   Vorname, Nachname, E-Mail, Telefon und Lebenslauf eintragen. Wohnort,
   Arbeitserlaubnis und Fundort müssen als offen erscheinen. Die hochgeladene
   Testdatei besteht aus synthetischen Bytes mit DOCX-Kennung. Geprüft werden
   alle Bytes, Dateiname mit Umlaut ohne Verzeichnis und Medientyp.
2. Im zweiten Durchlauf ist nur das Ausfüllen aktiv. Die im Test bereits vorhandene
   Telefonnummer und Dateiauswahl müssen erhalten bleiben. Die Assistenz soll
   beide zur persönlichen Prüfung anzeigen.
3. In beiden Durchläufen bleiben Anschreiben, alternative Texteingaben,
   Zusatzangaben, Auswahlfelder und Koordinaten unberührt. Klicks auf die
   Absende-Schaltfläche und Formularereignisse werden getrennt gezählt.
   Beide Zähler müssen null bleiben. Damit fällt auch ein Klick auf, den die
   Pflichtfeldprüfung des Browsers vor dem Absendeereignis abfängt.

## Wiederholen

Ein installierter Chrome oder Chromium genügt für den Browserteil. Das Testprogramm
erlaubt nur lokale `data:text/html`-Seiten und verwendet ein temporäres Profil.
Die Seite sperrt externe Ressourcen und Formularübertragungen per Content Security
Policy. Die [CI](../.github/workflows/desktop-platform.yml) erfasst den Test mit
dem Filter `browser::` und lässt den Test mit lokaler Lever-Datei aus.

```sh
cargo test --locked browser::tests::offline_greenhouse_questions -- --ignored --nocapture
```

Der lokale Nachbau prüft die Feldzuordnung und das Verhalten bei offenen Fragen.
Die tatsächliche Browseroberfläche des Anbieters, nachgeladene Skripte,
Dateiübertragungen und Bestätigungen eines Arbeitgebers bleiben ungeprüft.
Auch [„Nur ausfüllen“](rust-browser.md) kann bei einer echten Bewerbung bereits
Angaben an den Anbieter übertragen.
