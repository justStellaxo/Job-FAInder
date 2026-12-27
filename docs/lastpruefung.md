# Trefferliste mit 5.000 gespeicherten Stellen

Am 27.12.2026 blieb jede der 162 Einzelmessungen unter 100 ms. Der langsamste
erste Listenaufbau dauerte **32,959 ms**, die langsamste Änderung **23,633 ms**.
Die angezeigte Trefferzahl stimmte in allen Fällen mit der erwarteten Zahl überein.

Die [frühere Messreihe für 0.1.2](lastpruefung-0.1.2.md) umfasste 50 Einzelschritte.
Für 0.2.0 kommen die Filter „Nur als remote eingestuft“ und „Nur aktive
Stellen“ sowie das Zurücksetzen beider Filter hinzu.

## So wurde gemessen

- Gemessen wurde am 27.12.2026 zwischen 10:39:23 und 10:39:39 UTC auf dem Referenzrechner.
  AMD EPYC-Milan, sechs virtuelle Prozessoren unter KVM, 24 GB RAM,
  Ubuntu 26.04.1 LTS, x86-64, Rust 1.101.0. Der optimierte Test der Version
  0.2.0 verwendet den Quellstand [`416987d`](https://github.com/justStellaxo/Job-FAInder/commit/416987d).
- Es lief jeweils nur ein Messprozess mit niedriger Priorität (`nice -n 10`).
  Vor, während und nach jedem Durchlauf wurden parallel laufende Übersetzer
  und Bauprogramme geprüft, während der Messung etwa alle 250 ms.
  In den drei Durchläufen wurde kein gleichzeitiger Build festgestellt.
- Der [Test `saved_results_5000`](../native/ui/load/saved.rs) legt je Durchlauf
  eine neue lokale Datenbank mit erfundenen Anzeigen an und öffnet sie erneut.
  Zwei Quellen, 40 Firmen, vier Städte, fünf Berufsgruppen, Beschreibungen
  von 3.000 bis 5.000 Byte mit durchschnittlich 4.058 Byte. Manche Anzeigen
  enthalten Gehalt und Vertrag nur im Text, anderen fehlen die Angaben.
- Beim ersten Bild startet die Uhr mit dem Anwenden der Listeneinstellungen
  im geöffneten Profil. Es gab vorher kein gezeichnetes Bild der Liste.
  Bei einer Änderung zählen das Anwenden, nötige Speichern, Filtern, Sortieren
  und Neuberechnen der Bewertung bis zum fertig aufgebauten Bild der Oberfläche.
  Der Test liest die Trefferzahl danach aus den gezeichneten Texten und prüft
  auch die Seitenanzeige und Beispiele für die Sortierung.
- Die Messung endet nach dem Zeichnen durch egui bei 1.180 × 800 Punkten.
  Programmstart, Laden der Datenbank, Netzwerk und Ausgabe der Grafikkarte
  auf einem physischen Bildschirm liegen außerhalb dieses Zeitraums.

## Einzelwerte in Millisekunden

Jede Zeile enthält einen Einzelwert pro Durchlauf. Die Grenze gilt auch
für das Zurücksetzen. Der Test schlägt bei einer einzigen Überschreitung
oder einer falschen Anzeige fehl. Die Durchläufe wurden getrennt gestartet.

| Bedienung | Treffer | Lauf 1 | Lauf 2 | Lauf 3 |
| --- | ---: | ---: | ---: | ---: |
| Erstes Bild | 5000 | 32,959 | 32,498 | 30,841 |
| Zweite Seite | 5000 | 0,556 | 0,482 | 0,579 |
| Zweite Seite zurücksetzen | 5000 | 0,314 | 0,402 | 0,322 |
| Letzte Seite | 5000 | 0,473 | 0,437 | 0,452 |
| Letzte Seite zurücksetzen | 5000 | 0,339 | 0,429 | 0,347 |
| Text am Ende der Anzeige | 1000 | 11,404 | 10,851 | 10,823 |
| Text am Ende der Anzeige zurücksetzen | 5000 | 6,312 | 6,426 | 4,874 |
| Text und Ort mit Umlaut | 250 | 12,033 | 13,087 | 10,713 |
| Text und Ort mit Umlaut zurücksetzen | 5000 | 5,474 | 5,212 | 5,075 |
| Text ohne Treffer | 0 | 10,083 | 8,846 | 8,601 |
| Text ohne Treffer zurücksetzen | 5000 | 6,040 | 4,961 | 4,607 |
| Status | 1000 | 4,156 | 4,171 | 3,582 |
| Status zurücksetzen | 5000 | 4,323 | 4,713 | 4,045 |
| Ignorierte ausblenden | 4500 | 4,419 | 4,948 | 3,916 |
| Ignorierte ausblenden zurücksetzen | 5000 | 4,643 | 4,522 | 3,993 |
| Passung ab 70 % | 1000 | 3,695 | 3,706 | 3,331 |
| Passung ab 70 % zurücksetzen | 5000 | 4,138 | 4,218 | 3,983 |
| Remote oder hybrid | 2500 | 4,036 | 4,229 | 4,115 |
| Remote oder hybrid zurücksetzen | 5000 | 5,007 | 4,082 | 4,986 |
| Nur als remote eingestuft | 1250 | 4,158 | 3,511 | 4,190 |
| Nur als remote eingestuft zurücksetzen | 5000 | 4,244 | 4,137 | 4,691 |
| Nur aktive Stellen | 3750 | 5,940 | 5,154 | 6,165 |
| Nur aktive Stellen zurücksetzen | 5000 | 5,887 | 4,160 | 5,100 |
| Neueste zuerst | 5000 | 7,654 | 5,187 | 5,987 |
| Neueste zuerst zurücksetzen | 5000 | 4,783 | 4,165 | 4,798 |
| Titel A–Z | 5000 | 5,227 | 4,873 | 5,580 |
| Titel A–Z zurücksetzen | 5000 | 4,730 | 4,168 | 4,659 |
| Firma A–Z | 5000 | 5,928 | 5,565 | 6,113 |
| Firma A–Z zurücksetzen | 5000 | 4,486 | 4,107 | 4,656 |
| Quelle | 2500 | 4,139 | 3,666 | 4,092 |
| Quelle zurücksetzen | 5000 | 5,132 | 4,319 | 5,712 |
| Letzte 7 Tage | 2000 | 6,200 | 4,894 | 5,783 |
| Letzte 7 Tage zurücksetzen | 5000 | 5,176 | 4,315 | 5,292 |
| Veröffentlicht seit | 3000 | 7,323 | 6,230 | 6,495 |
| Veröffentlicht seit zurücksetzen | 5000 | 6,174 | 4,432 | 5,317 |
| Arbeitszeit | 3000 | 13,120 | 9,971 | 10,909 |
| Arbeitszeit zurücksetzen | 5000 | 5,282 | 4,461 | 5,438 |
| Vertrag | 4000 | 10,805 | 10,466 | 11,444 |
| Vertrag zurücksetzen | 5000 | 4,825 | 4,803 | 5,131 |
| Sprache | 2000 | 6,065 | 6,056 | 6,178 |
| Sprache zurücksetzen | 5000 | 4,719 | 4,475 | 4,607 |
| Stufe | 3000 | 7,185 | 6,710 | 7,163 |
| Stufe zurücksetzen | 5000 | 4,492 | 4,268 | 4,499 |
| Mit Gehaltsangabe | 4000 | 9,808 | 6,988 | 7,506 |
| Mit Gehaltsangabe zurücksetzen | 5000 | 6,129 | 4,224 | 4,546 |
| Mindestgehalt EUR | 4000 | 23,633 | 13,331 | 14,627 |
| Fehlende Angaben ausblenden | 2000 | 18,532 | 13,003 | 14,508 |
| Mindestgehalt CHF | 1000 | 18,902 | 12,778 | 14,843 |
| Gehalt zurücksetzen | 5000 | 7,396 | 4,439 | 5,991 |
| Letzter Lauf | 2500 | 5,970 | 3,873 | 4,720 |
| Nur neu im Lauf | 500 | 4,595 | 3,008 | 3,189 |
| Alle Läufe | 5000 | 5,468 | 3,893 | 4,027 |
| Umkreis Berlin 25 km | 2500 | 15,332 | 14,059 | 14,448 |
| Umkreis Berlin 25 km zurücksetzen | 5000 | 16,398 | 14,447 | 14,532 |

## Wiederholen

Auf dem Referenzrechner ohne weitere Builds nacheinander dreimal ausführen.

```sh
CARGO_BUILD_JOBS=3 RUST_TEST_THREADS=1 nice -n 10 cargo test --release --locked ui::load::saved::saved_results_5000 -- --ignored --nocapture --test-threads=1
```

Die [Linux-Plattformprüfung](../.github/workflows/desktop-platform.yml)
führt dieselbe Messreihe als zusätzlichen Test im optimierten Build aus.
Für den direkten Zeitvergleich zählt der oben beschriebene Referenzrechner.
