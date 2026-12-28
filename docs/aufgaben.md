# Aufgaben und noch offene Prüfungen

Stand 28.12.2026. Die [Einzelprüfung der bisherigen 172 Kriterien](abnahme-kriterien.md)
nennt zu jedem Punkt die Anforderung, den Stand und den Beleg. Zum Nachlesen
gibt es die [Bedienungsanleitung](rust-desktop.md), die
[Prüfprotokolle](rust-abnahme.md) und den [Vergleich der 19 früheren Funktionsbereiche](funktionsvergleich.md).

Der [Arbeitsplan für 0.2.0](weiterentwicklung.md) beschreibt
die zusätzlich geprüften Abläufe und die Ziele für die Oberfläche.

## Lokale KI mit Glimmer

**28.12.2026 · master · in Arbeit.** Das JobFINDER-Team und seine
Subagenten verantworten die Umsetzung und die Qualität der Ergebnisse
bis zur [Abnahme](abnahme-kriterien.md#lokale-ki-mit-glimmer).
Die [Prüfung mit erfundenen Daten](lokale-kipruefung.md) trennt
automatisierte Prüfungen und tatsächliche Modellantworten.

- [ ] **KI-01 · Gemeinsamer Textdienst.** Den lokalen Anbieter in den
  Einstellungen wählbar machen und ohne Bewerbungsdaten prüfen. Projekt
  und Auftrag getrennt halten. Für Analyse, Gespräch und Lebenslauf eine
  vollständige, zum jeweiligen Schema passende Antwort verlangen.
- [ ] **KI-02 · Verständliches Deutsch und Belege.** Zitate an der
  Originalstelle einschließlich Verneinungen, Alternativen und Einschränkungen
  prüfen. Fehlende oder widersprüchliche Belege kenntlich machen. Gesprächsfragen
  dürfen keine Erfahrung voraussetzen. Bei Änderungen am Lebenslauf die
  Vorschau, Auswahl und den Schutz des Originals nach A-06.2 erhalten.
- [ ] **KI-03 · Datenschutz und Abbruch.** Nur die gewählten Texte und
  den Lebenslauf nur nach Zustimmung je Auftrag verarbeiten. Bei Überlänge,
  nicht erreichbarem Dienst, Abbruch, Profilwechsel oder veralteter Antwort
  bisherige Ergebnisse und manuelle Eingaben schützen. Kein automatischer
  Wechsel zu einem anderen Anbieter.
- [ ] **KI-04 · Fachliche Prüfung.** Die 42 vorab festgelegten Fälle
  beurteilen, Fehler mit Gegenbeispiel beheben, erneut prüfen und die
  Nachweise fortschreiben. Modell, Hardware, Zeit, Speicher und Freigabe
  getrennt vom Funktionstest dokumentieren.

**Zwischenstand am 27.12.2026** Unter Linux bestehen die acht neuen
Bedienprüfungen, die 30 vorgegebenen Musterantworten und alle zwölf
Schutzfälle. Zwei der Schutzfälle prüfen die Bedienung. Alle Eingaben
sind erfunden. Der Textdienst und der Rust-Client sind zusammen mit
vorgegebenen Antworten geprüft. Der [zeitlich begrenzte Dienst](../tools/glimmer/README.md)
und die Modellanbindung sind implementiert. Die 28 lokalen Dienstprüfungen
verwenden eine simulierte Inferenz. Der echte Tokenizer hat die 40 für
das Modell vorgesehenen Anfragen der ersten Fassung vollständig verarbeitet.
Bei abgelehntem Zugang verlangt die App eine frische Verbindungsprobe.
Der lokale Dienst und die App melden zu lange oder abgelehnte Antworten
ohne Wiedergabe des übermittelten Textes. Geprüft sind auch vertauschte
Tätigkeiten, Adresszeilen, fremde Erfahrung und widersprüchliche
Anforderungen. Alle 40 überarbeiteten Modellanfragen passen vollständig
in das Standardprofil.

**28.12.2026** Die Prüfung von Dokumenten übernimmt eigenen Lebenslauftext
weiterhin ohne einzelne Freigabe. Bei neuen Aussagen unterscheidet sie
zwischen einer belegten eigenen Tätigkeit, einem Lernziel und fremder
Erfahrung. Die beiden anderen Projektbeispiele passen jetzt zum
gemeinsamen Schema. Zusammen bestehen 30 lokale Dienstprüfungen. Der
erste Versuch auf der Grafikkarte endete vor dem Modellstart. Ein
ergänzender CPU-Versuch mit anderen Gewichten dient der Fehlersuche.
Das JobFINDER-Team hat die Gesprächsfragen und die Hinweise zu
widersprüchlichen Lücken und mehrfachen Textstellen überarbeitet.
Die [Offline-Prüfung](../tools/glimmer/REVIEW.md) prüft 40 Antworten
gegen die Originalanfragen der Anwendung. Die Verbindungsprobe prüft
Modellstand, Laufzeit, Kontext und Sitzung. Ein Wechsel der Sitzung
erfordert eine neue Probe.

**Weitere Prüfungen am 28.12.2026** Die 70 Python-Tests des Textdiensts
und der Prüfhilfen sowie die gezielten Rust-Prüfungen bestehen. Die [Formatprüfung](../tools/glimmer/GRAMMAR.md)
mit dem echten Tokenizer umfasst sechs Antwortformate. Die Speicherprüfung
für den langen Kontext ist eingebaut und mit simulierten Kapazitäten geprüft.
Der Dienst lässt für diesen Kontext nur ein Projekt zu. Der Belegfilter schützt
jetzt unter anderem die Zuordnung persönlicher Merkmale und getrennter
Satzteile. Die ersten sechs echten CPU-Antworten waren fachlich brauchbar,
aber alle zu langsam. Vier weitere Gegenproben zum Schutz der Eingaben
führten zu Korrekturen bei Sitzungswechsel, Jobalarmen und der Zustimmung
zur Auswertung des Lebenslaufs. Die Belegprüfung unterscheidet jetzt
unabhängige Listeneinträge und deren Überschriften. Fehler beim Speichern
bleiben auch am Ende eines langen Entwurfs sichtbar. Bei Überlänge nennt
die App einen Weg ohne Kürzung der Originale. Alle 40 Musterantworten
ergaben über den [lokalen Testdienst](../tools/glimmer/REVIEW.md#über-die-lokale-verbindung-nachprüfen)
dieselben Ergebnisse wie in der direkten Prüfung.

**Stellenanalyse am 28.12.2026** Die ergänzende CPU-Messung endete nach
A10. Alle zehn Antworten enthalten fachlich passende Originalbelege,
zwei kamen innerhalb von 180 Sekunden. Die App fasst wiederholte
Belege zusammen und filtert weitere persönliche Kontaktzeilen aus.
Die Paketprüfung hat einen im entpackten Handbuch ungültigen Link zur
Glimmer-Einrichtung gefunden. Die korrigierte Ausgabe verweist auf
dieselbe Revision wie das Programm. Alle 15 lokalen Paketprüfungen bestehen.
Das JobFINDER-Team prüft als Nächstes den vollständigen Durchlauf
auf der vorgesehenen Grafikkarte sowie die Gesprächsfragen und
Änderungsvorschläge des Modells. Die Geräteabnahme mit den
vorgesehenen Gewichten und der Nachweis des tatsächlichen Speicherbedarfs
bleiben offen.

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

- Der [Bedienversuch mit 0.3.0](bedienpruefung.md) führt vom Einfügen eines
  eigenen Profils über die Suche am gewünschten Ort zum Stellenentwurf.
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

Der [Entwurf 0.3.0 für Linux und Windows](rust-abnahme.md#030-als-entwurf)
enthält die [Änderungen an Suche, Profil und Lebenslauf](../CHANGELOG.md).
Die Pakete und ihre Prüfsummen liegen auf GitHub. Eine öffentliche
Freigabe steht aus. Bei beiden Versuchen für macOS war kein Rechner frei.

Vor dem Start der neuen Version die bisherige App schließen und den
[gesamten Datenordner sichern](rust-desktop.md#daten-und-wechsel). Nach dem
Wechsel ist ein Start mit 0.2.0 nur mit einer getrennten alten Kopie möglich.

Die [Vorabversion 0.2.0](https://github.com/justStellaxo/Job-FAInder/releases/tag/v0.2.0)
ist seit dem 27.12.2026 öffentlich. Die [Downloadprüfung](rust-abnahme.md#020-als-öffentliche-vorabversion)
bestätigte alle drei Pakete und ihre Prüfsummen ohne Anmeldung.
Vor dem Wechsel von 0.1.x die App schließen und den
[Datenordner sichern](rust-desktop.md#daten-und-wechsel).

Die [Prüfung von 0.1.2](rust-abnahme.md#012-als-öffentliche-vorabversion)
und die [Änderungsliste](../CHANGELOG.md) dokumentieren den früheren Stand.
Der [frühere Entwurf 0.1.1](rust-abnahme.md#011-als-entwurf) bleibt erhalten.

Weitere fachliche Entscheidungen sind derzeit nicht erforderlich.
