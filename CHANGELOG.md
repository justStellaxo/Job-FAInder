# Änderungen

## Unveröffentlicht

Erste Fassung der Desktop-App in Rust. Sie ersetzt die frühere Python-Version.

### Neu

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

- Gleich lange Textänderungen konnten falsche Dublettengruppen bestehen lassen. Eine manuelle
  Trennung wird jetzt für beide Stellen in einer Transaktion gespeichert.
- Eine laufende Suche aktualisiert offene Treffer und Hinweise auch bei unveränderter Trefferzahl.
- In der Stellenansicht fehlten Richtungspfeile. Bei einer einzelnen Stelle oder Quelle stand der Plural.
- Treffer gingen verloren, wenn das Fenster während einer Suche geschlossen wurde.
- Eine Suche konnte selbst erfasste Stellen überschreiben.
- „Homeoffice kann nicht angeboten werden“ galt als Homeoffice.
- „Köln, DE“ traf jede Stelle in Deutschland.
- Gespeicherte Stellen behielten nach einer Profiländerung ihre alte Bewertung.
