# Aufgaben und noch offene Prüfungen

Stand 27.12.2026. Die [Einzelprüfung aller 172 Kriterien](abnahme-kriterien.md)
nennt zu jedem Punkt die Anforderung, den Stand und den Beleg. Zum Nachlesen
gibt es die [Bedienungsanleitung](rust-desktop.md), die
[Prüfprotokolle](rust-abnahme.md) und den [Vergleich der 19 früheren Funktionsbereiche](funktionsvergleich.md).

Der [Arbeitsplan für 0.2.0](weiterentwicklung.md) beschreibt
die zusätzlich geprüften Abläufe und die Ziele für die Oberfläche.

## Was noch offen ist

| Prüfung | Was belegt ist | Was fehlt |
| --- | --- | --- |
| Adzuna (B-10e) | [Beispielantworten, Quellenhinweise und Fehlerfälle](adzunapruefung.md) | Eigener Zugang für eine Live-Abfrage |
| Vorlesen unter Windows (N-2) | [Namen, Rollen und Zustände über UI Automation, unter Linux zusätzlich Orca](screenreaderpruefung.md) | Windows-Sitzung für eine Hörprobe mit Narrator oder NVDA |
| E-Mail-Entwürfe | [Thunderbird unter Linux und Windows](dokumentenpruefung.md) sowie lokale Prüfung von Nachricht und Anhang | Outlook und die frühere Windows-Mail-App |
| Herausgebersignaturen | [Signierwege und Paketprüfungen](signierung.md) ohne echte Zugangsdaten | Windows-Zertifikat, Apple Developer ID und Zugang für die Notarisierung |

Für die [Formularprüfung](formularpruefung.md) dienen ausschließlich lokale
Testseiten. Für einen Test der vollständigen Anbieterskripte samt Dateiübertragung
wäre eine eigene freigegebene Testumgebung nötig. Es wurden weder Bewerbungen
noch E-Mails verschickt.

## Weitere Prüfprotokolle

- Die [88 Arbeitgeber](arbeitgeber.md), [zehn Feeds](feeds.md) und
  [Websuche](quellenpruefung.md) liefern Stellen oder Suchhinweise.
  [116 weitere Portale](portale.md) öffnen sich auf Wunsch im Browser.
  Die [Zugriffsregeln](zugriffsregeln.md) unterscheiden Betreiberangaben
  und eigene Beschränkungen.
- [Jobalarme](jobalarmpruefung.md), [deutsche und englische Berufsbezeichnungen](berufspruefung.md),
  [Gehaltsorientierung nach Bundesland](rust-desktop.md#gehaltsorientierung-in-deutschland)
  und [Beispiele für Arbeitgeberseiten](boards.md) sind getrennt dokumentiert.
- Die [Dokumentenprüfung](dokumentenpruefung.md) enthält mehrsprachige
  PDF-Texte, eine Mappe mit externen Anlagen, Monatsnachweise und Kalenderdateien.
- Die [Messung mit 5.000 Stellen](lastpruefung.md) nennt die Zeit für
  jede Filteränderung. Frühere [Lastmessungen](rust-abnahme.md#lastmessungen)
  umfassen auch Sicherung und Wiederherstellung von 50.000 fiktiven Stellen.
- Zu Linux gibt es Prüfungen der [Dateidialoge unter X11, Sway und Weston](rust-abnahme.md#dateidialoge-unter-linux),
  zum [Versionswechsel](rust-abnahme.md#versionswechsel-unter-linux)
  und zum [Abbruch einer Suche](rust-abnahme.md#abbruch-und-wiederholung-einer-suche).

## Entscheidungen und Grenzen

- Der [eigene Lebenslauf](anforderungsabgleich.md#a-06-lebenslauffakten-wirklich-bestätigen-lassen)
  gilt für Entwurf, Export und Bewerbung als bestätigt. Neue persönliche
  Angaben brauchen eine Einzelbestätigung. Für die Profilbewertung wählt die
  Person ihre Kenntnisse gesondert aus.
- Der [Altimport](funktionsvergleich.md#wechsel-mit-einer-alten-datenbank)
  bleibt auf einen Teil der SQLite-Daten beschränkt. Keine Übernahme der
  vollständigen alten Datenbank, kein PostgreSQL, keine OCR, Web-API oder Docker.
- Kein Auslesen von LinkedIn, StepStone, Indeed, XING, der Bundesagentur
  für Arbeit oder jobs.ch. Keine Umgehung von CAPTCHA, Anmeldung, Abrufregeln
  oder Sperren.
- Keine automatische Bewerbung, keine Sammelbewerbung, kein „ATS-Score“
  und keine Vorhersage von Einstellungschancen.

## Veröffentlichung

Der [Entwurf 0.2.0](rust-abnahme.md#020-als-entwurf) enthält die drei
geprüften Pakete und die passenden Prüfsummen. Der erneute Download
am 27.12.2026 bestätigte alle sechs Dateien. Die Version ist noch nicht
öffentlich. Die Entscheidung zur Veröffentlichung liegt beim Nutzer.
Vor dem Wechsel auf 0.2.0 den [Datenordner aufbewahren](rust-desktop.md#daten-und-wechsel).

Die am 27.12.2026 veröffentlichte [Vorabversion 0.1.2](https://github.com/justStellaxo/Job-FAInder/releases/tag/v0.1.2)
enthält geprüfte Pakete für Windows, Linux und macOS sowie ihre Prüfsummen.
Die [Prüfung der öffentlichen Downloads](rust-abnahme.md#012-als-öffentliche-vorabversion)
und die [Änderungsliste](../CHANGELOG.md) dokumentieren den Wechsel.
Der [frühere Entwurf 0.1.1](rust-abnahme.md#011-als-entwurf) bleibt erhalten.

Weitere fachliche Entscheidungen sind derzeit nicht erforderlich.
