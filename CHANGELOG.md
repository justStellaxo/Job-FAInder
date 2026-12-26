# Änderungen

## 0.1.1

- Zehn weitere Arbeitgeber stehen zur direkten Auswahl. Alle 30 lieferten beim Probeabruf Stellen.
- Die Portalübersicht enthält Jobspresso und Startup Jobs. Veraltete oder eingeschränkte Links
  wurden ersetzt und die Suche bei Jobware sowie Randstad angepasst.
- Jobalarme im geprüften Format von PeelJobs übernehmen die beiden Stellentitel
  ohne die zusätzlichen Firmen-, Orts- und Navigationslinks.
- Die Paketprüfung erfasst auch Wayland und die Navigation im Windows-Fenster.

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
