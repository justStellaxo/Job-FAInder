# Prüfung der Formularassistenz

Stand 26.12.2026. Für automatisierte Eingaben wurde bei den drei geprüften
Anbietern kein ausdrücklich frei zugängliches Testformular gefunden.

| Anbieter | Dokumentierter Testzugang |
| --- | --- |
| [Greenhouse](https://support.greenhouse.io/hc/en-us/articles/17053185557787-Use-a-sandbox) | Eigene Testumgebung der Organisation mit separaten Anmeldedaten oder Einladung. |
| [Lever](https://hire.lever.co/developer/partner) | Der Anbieter richtet den Testzugang nach Freigabe der Partnerintegration ein. |
| [Ashby](https://www.ashbyhq.com/integrations-directory) | Eine Testumgebung wird nach Prüfung und Freigabe der Integration bereitgestellt. |

## Stichprobe und lokaler Nachbau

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

Der [Plattformlauf](https://github.com/justStellaxo/Job-FAInder/actions/runs/52025812535)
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
dem bestehenden Filter `browser::`.

```sh
cargo test --locked browser::tests::offline_greenhouse_questions -- --ignored --nocapture
```

Der lokale Nachbau prüft die Feldzuordnung und das Verhalten bei offenen Fragen.
Die tatsächliche Browseroberfläche des Anbieters, nachgeladene Skripte,
Dateiübertragungen und Bestätigungen eines Arbeitgebers bleiben ungeprüft.
Auch [„Nur ausfüllen“](rust-browser.md) kann bei einer echten Bewerbung bereits
Angaben an den Anbieter übertragen.
