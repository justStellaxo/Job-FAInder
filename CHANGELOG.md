# Änderungen

## [0.1.2](https://github.com/justStellaxo/Job-FAInder/releases/tag/v0.1.2) · Vorabversion vom 27.12.2026

### Unterlagen und Bewerbungen

- Der eigene Lebenslauf gilt für Entwurf, Export und Bewerbung als bestätigt.
  Zusätzliche persönliche Aussagen sind einzeln zu prüfen, auch in Betreff
  und Text der E-Mail. Aus der Anzeige zählen nur Firma, Titel und Ansprechperson
  als Beleg. Eine geforderte Qualifikation gilt nicht als eigene Erfahrung.
- Bei einem Wechsel von Profil, Lebenslauf, Kontaktdaten, Anzeige oder Ziel
  verfällt die Freigabe für das Formular. Bei ungewissem Versand bleiben
  die ursprüngliche Adresse und die Sperre auch nach einem Neustart erhalten.
- Neu ausgegebene Unterlagen bleiben in der damaligen Fassung abrufbar,
  wenn der Lebenslauf ersetzt oder eine Anlage gelöscht wird.
  Die PDF-Ausgabe unterstützt zusätzliche europäische Schriftzeichen.
- Notizen, Termine und der Bewerbungsstand bleiben beim Zusammenführen
  und späteren Trennen von Treffern erhalten. Korrigierte Bewerbungsdaten
  zählen in Monatsnachweisen und Statistiken nur noch für den richtigen Monat.

### Suche und Bedienung

- Bei mehrdeutigen Orten wie Frankfurt und Neustadt bietet die App eine Auswahl.
  Die Filter berücksichtigen auch Gehalt und Vertragsart aus dem Anzeigentext.
  Die Liste lässt sich nach Titel oder Firma sortieren.
- Eine unvollständige Arbeitgeberliste reicht nicht aus, um eine Stelle als
  verschwunden zu markieren. Vor dem Öffnen einer prüfbaren Arbeitgeberanzeige
  oder eines Formulars zeigt die App das Ergebnis der erneuten Abfrage.
- Einzelne Quellen lassen sich abbrechen und wiederholen. Auch bei Import,
  Sicherung und Wiederherstellung bleibt das Fenster bedienbar.
  Die CSV-Vorschau zeigt Probleme mit der jeweiligen Zeilennummer.
- Die Tastaturbedienung und die Beschriftung für Bildschirmleser wurden
  überarbeitet. Erinnerungen aus anderen Profilen bleiben sichtbar.
- Die [Messung mit 5.000 Stellen](docs/lastpruefung.md) prüft den Aufbau der
  Trefferliste und jede Filteränderung einzeln. Für die
  [172 Kriterien](docs/abnahme-kriterien.md) sind die Belege und Grenzen aufgeführt.

### Wechsel von einer älteren Version

Vor dem Wechsel eine Sicherung anlegen. Bereits gelöschte Dateien lassen
sich rückwirkend nicht ergänzen. Ältere Erinnerungen bleiben sichtbar,
wenn die Daten keinen gemeinsamen Löschvorgang erkennen lassen. Beim
ersten erneuten Import einer früher exportierten Wiedervorlage kann im
Kalender ein zweiter Eintrag erscheinen. Ab jetzt hat jede Wiedervorlage
eine eigene Kennung, auch bei derselben Stelle in zwei Profilen.

## 0.1.1

- [50 Arbeitgeber](docs/arbeitgeber.md) lassen sich nach Name und Branche filtern.
  30 davon sind neu. Alle 50 lieferten bei den Probeabrufen Stellen.
  Wenn die Liste nur die technische Kennung liefert, zeigt die App bei diesen
  Arbeitgebern den Firmennamen an.
- [Karriere.NRW](docs/feeds.md) ergänzt als zehnter Feed Stellen und Ausbildungsangebote
  im öffentlichen Dienst. Die App weist auf die begrenzte erste Seite hin
  und verlinkt die vollständige Suche. Fehlt der Anzeigentext, verweist die
  Detailansicht auf das Original.
- Die Portalübersicht enthält Jobspresso und Startup Jobs. Veraltete oder eingeschränkte Links
  wurden ersetzt und die Suche bei Jobware sowie Randstad angepasst.
- Die Websuche fragt gezielt nach Stellenangeboten. Sie lässt bekannte Lexika
  und erkennbare Berufsratgeber aus und zählt sie im Suchverlauf separat.
- Die Trefferliste und die Meldung nach einer geplanten Suche unterscheiden
  Stellen von Suchhinweisen. Gemischte Ergebnisse heißen „Treffer“.
- Der Import von [Jobalarm-Mails](docs/jobalarmpruefung.md) erkennt die Titellinks von
  zehn Anbietern einschließlich PeelJobs. Zieladressen lassen sich vor der Übernahme
  aufklappen. Der Aktivitätsverlauf enthält keine zusätzliche Kopie des Links.
- Regionale [Berufsbezeichnungen](docs/berufspruefung.md) und Schreibvarianten werden
  besser erkannt. Eine Kochhilfe gilt bei der Suche nach einem Koch als eigener Beruf.
- Die [Gehaltsorientierung](docs/rust-desktop.md#gehaltsorientierung-in-deutschland)
  zeigt für Deutschland und alle Bundesländer den Median und die mittleren 50 Prozent.
- Die Formularassistenz zeigt bei offenen Lever-Fragen den Fragetext an.
  Der Start von Chrome hat bei hoher Systemlast mehr Zeit. Die Assistenz
  wiederholt keine Formulareingaben und keinen Versand.
- Die App benennt Fenster, Filter und Bildlaufleisten für Bildschirmleser. Bei schmalen
  Fenstern wechseln Auswahlfelder bei Bedarf in die nächste Zeile.
- Dateidialoge erhalten das Hauptfenster als übergeordnetes Fenster. Die
  Sicherungsvorschau, der CSV-Import und der Bewerbungsnachweis verwenden bei
  einem Eintrag die Einzahl.
- Die Prüfung großer Sicherungen liest Stellen und Suchläufe einzeln.
- Beim Neustart unter Linux bleibt der Arbeitsbereich auch dann verfügbar,
  wenn ein gerade gestarteter Hilfsprozess noch einen Dateideskriptor hält.
- Die Archive enthalten zusätzlich Anleitungen für Arbeitgeber und Feeds.
- Die Paketprüfung erfasst auch Wayland und die Navigation im Windows-Fenster.
  Unter Linux gibt es einen [Test für den Versionswechsel](packaging/linux/upgrade.py).

## [0.1.0](https://github.com/justStellaxo/Job-FAInder/releases/tag/v0.1.0) · Vorabversion vom 26.12.2026

Erste Fassung der Desktop-App in Rust. Sie ersetzt die frühere Python-Version.

### Neu

- Neun öffentliche Feeds einschließlich Nomado24, Euro Remote Talent und Remote Backend Jobs.
  Pinpoint ist als weitere Arbeitgeberplattform verfügbar. 20 Firmen lassen sich direkt auswählen.
- 116 externe Stellenportale in sieben Gruppen mit Filter für Namen und Gruppen.
- Windows und Linux prüfen die entpackten Pakete in GitHub Actions mit einer geplanten
  Offline-Suche. Für lokale Pakete gibt es optionale Signierung und Apple-Notarisierung.
- **Suche:** Umkreis für DE, AT, CH und LI, softgarden, Lever EU, Adzuna mit eigenem Schlüssel, Boards
  aus einer eingefügten Adresse, Stellen aus einem Link, Jobalarm-Mails, geplante Suche.
- **Bewertung:** Berufe und Orte in Deutsch und Englisch, Homeoffice-Angaben mit Tagen und Absagen,
  Erfahrungsstufe und Gehalt aus dem Text, Grund für ausgeschlossene Stellen.
- **Treffer:** Gruppen für dieselbe Stelle aus mehreren Quellen, Hinweise auf neue, geänderte und nicht
  mehr gefundene Stellen, mehr Filter.
- **Unterlagen:** Original-Lebenslauf, Anschreiben, Anlagen, Bewerbungsmappe als PDF, E-Mail-Entwurf,
  Checkliste und Gesprächsfragen.
- **Bewerbungen:** Kontakte, Termine, Warnung vor Doppelbewerbungen, Hinweise auf auffällige Anzeigen,
  Nachweis je Monat, CSV-Import.

### Geändert

- Die Treffer zeigen Quellenlinks, Adzuna-Logo und die Herkunft geschätzter Gehälter.
- Abrufabstände der Feeds gelten auch nach Abbruch und Fehlern. Ist der Zwischenspeicher
  nicht beschreibbar, fällt der Abruf mit einem Hinweis aus.
- Treffer und CSV zeigen das Aktualisierungsdatum der Quelle und den Tag, an dem JobFINDER eine
  Textänderung erkannt hat, getrennt an.
- Beim Windows-Paketbau startet die lokale SearXNG-Prüfung jetzt aus dem fertig entpackten ZIP.
  Die Anleitung zur Browserassistenz liegt allen Paketen bei.
- Stellen ohne erkennbaren Ort werden trotz „Zielregion erforderlich“ nicht mehr ausgeschlossen, sondern
  gekennzeichnet.
- Der Firmenname zählt nicht mehr für Suchbegriffe und Kenntnisse.
- „Nur ausfüllen“ endet nicht mehr bei CAPTCHA oder Zusatzfragen, sondern listet sie als offen auf.
  Die Assistenz bedient CAPTCHA nie.
- Der Original-Lebenslauf geht unter seinem eigenen Dateinamen an das Formular.
- Beim Löschen des Lebenslaufs fragt die App, ob exportierte Fassungen und Anlagen bleiben.

### Behoben

- Fehlende Anzeigentexte zählen bei der Bewertung als unbekannt. Fehlt bei derselben
  Arbeitgeberstelle der nächste Text, bleibt der letzte bekannte Text gekennzeichnet erhalten.
- Die Vorschau löst verknüpfte Firmennamen in JobPosting-Daten auf. softgarden liefert
  das Änderungsdatum teilweise auf der Ebene des Listeneintrags.
- Jobalarme behalten getrennte Stellen hinter unterschiedlichen URL-Fragmenten bei.
  Angehängte HTML-Dateien liefern keine Treffer.
- Die geplante Suche berücksichtigt den nächsten Fälligkeitstermin beim Aufwecken des Fensters.
- Gleich lange Textänderungen konnten falsche Dublettengruppen bestehen lassen. Eine manuelle
  Trennung wird jetzt für beide Stellen in einer Transaktion gespeichert.
- Eine laufende Suche aktualisiert offene Treffer und Hinweise auch bei unveränderter Trefferzahl.
- In der Stellenansicht fehlten Richtungspfeile. Bei einer einzelnen Stelle oder Quelle stand der Plural.
- Treffer gingen verloren, wenn das Fenster während einer Suche geschlossen wurde.
- Eine Suche konnte selbst erfasste Stellen überschreiben.
- „Homeoffice kann nicht angeboten werden“ galt als Homeoffice.
- „Köln, DE“ traf jede Stelle in Deutschland.
- Gespeicherte Stellen behielten nach einer Profiländerung ihre alte Bewertung.
