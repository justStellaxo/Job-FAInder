# Trefferliste mit 5.000 gespeicherten Stellen

Am 27.12.2026 blieb jede der 150 Einzelmessungen unter 100 ms. Der langsamste
erste Listenaufbau dauerte **39,259 ms**, die langsamste Änderung **23,765 ms**.
Die angezeigte Trefferzahl stimmte in allen Fällen mit der erwarteten Zahl überein.

## So wurde gemessen

- Gemessen wurde am 27.12.2026 zwischen 05:20:52 und 05:21:08 UTC auf dem Referenzrechner.
  AMD EPYC-Milan, sechs virtuelle Prozessoren unter KVM, 24 GB RAM,
  Ubuntu 26.04.1 LTS, x86-64, Rust 1.101.0. Der optimierte Test der Version
  0.1.1 verwendet den Quellstand [`9d7a673`](https://github.com/justStellaxo/Job-FAInder/commit/9d7a673).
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
| Erstes Bild | 5000 | 32,343 | 39,259 | 31,557 |
| Zweite Seite | 5000 | 0,459 | 0,600 | 0,503 |
| Zweite Seite zurücksetzen | 5000 | 0,359 | 0,312 | 0,400 |
| Letzte Seite | 5000 | 0,407 | 0,443 | 0,417 |
| Letzte Seite zurücksetzen | 5000 | 0,372 | 0,332 | 0,360 |
| Text am Ende der Anzeige | 1000 | 11,466 | 11,131 | 10,132 |
| Text am Ende der Anzeige zurücksetzen | 5000 | 5,173 | 5,362 | 5,199 |
| Text und Ort mit Umlaut | 250 | 11,379 | 11,046 | 10,466 |
| Text und Ort mit Umlaut zurücksetzen | 5000 | 5,596 | 5,569 | 5,015 |
| Text ohne Treffer | 0 | 9,235 | 8,930 | 8,519 |
| Text ohne Treffer zurücksetzen | 5000 | 6,156 | 5,787 | 5,099 |
| Status | 1000 | 3,988 | 3,923 | 3,301 |
| Status zurücksetzen | 5000 | 4,591 | 5,148 | 4,263 |
| Ignorierte ausblenden | 4500 | 4,471 | 4,767 | 4,035 |
| Ignorierte ausblenden zurücksetzen | 5000 | 4,099 | 4,769 | 4,303 |
| Passung ab 70 % | 1000 | 3,825 | 3,616 | 3,513 |
| Passung ab 70 % zurücksetzen | 5000 | 4,632 | 4,603 | 4,101 |
| Remote oder hybrid | 2500 | 3,923 | 4,061 | 3,880 |
| Remote oder hybrid zurücksetzen | 5000 | 4,533 | 5,378 | 4,128 |
| Neueste zuerst | 5000 | 5,774 | 9,013 | 5,486 |
| Neueste zuerst zurücksetzen | 5000 | 4,468 | 7,423 | 4,379 |
| Titel A–Z | 5000 | 5,143 | 6,603 | 5,148 |
| Titel A–Z zurücksetzen | 5000 | 4,481 | 5,243 | 4,387 |
| Firma A–Z | 5000 | 5,805 | 6,423 | 5,943 |
| Firma A–Z zurücksetzen | 5000 | 4,511 | 5,089 | 4,499 |
| Quelle | 2500 | 4,177 | 4,571 | 3,813 |
| Quelle zurücksetzen | 5000 | 4,582 | 5,048 | 4,952 |
| Letzte 7 Tage | 2000 | 5,126 | 5,913 | 4,947 |
| Letzte 7 Tage zurücksetzen | 5000 | 4,529 | 5,441 | 4,410 |
| Veröffentlicht seit | 3000 | 5,528 | 6,560 | 5,503 |
| Veröffentlicht seit zurücksetzen | 5000 | 4,505 | 7,199 | 4,771 |
| Arbeitszeit | 3000 | 10,384 | 14,147 | 10,916 |
| Arbeitszeit zurücksetzen | 5000 | 5,527 | 6,487 | 4,872 |
| Vertrag | 4000 | 17,252 | 13,895 | 12,992 |
| Vertrag zurücksetzen | 5000 | 8,418 | 5,820 | 7,370 |
| Sprache | 2000 | 10,372 | 7,537 | 6,571 |
| Sprache zurücksetzen | 5000 | 8,375 | 6,419 | 5,076 |
| Stufe | 3000 | 9,740 | 8,808 | 7,947 |
| Stufe zurücksetzen | 5000 | 6,164 | 7,249 | 7,722 |
| Mit Gehaltsangabe | 4000 | 8,093 | 13,905 | 10,206 |
| Mit Gehaltsangabe zurücksetzen | 5000 | 5,491 | 8,348 | 6,368 |
| Mindestgehalt EUR | 4000 | 15,371 | 16,959 | 17,393 |
| Fehlende Angaben ausblenden | 2000 | 14,629 | 16,059 | 16,908 |
| Mindestgehalt CHF | 1000 | 14,688 | 15,241 | 23,765 |
| Gehalt zurücksetzen | 5000 | 5,244 | 6,195 | 7,470 |
| Letzter Lauf | 2500 | 4,177 | 5,067 | 6,562 |
| Nur neu im Lauf | 500 | 3,175 | 3,916 | 5,703 |
| Alle Läufe | 5000 | 4,047 | 5,167 | 6,684 |
| Umkreis Berlin 25 km | 2500 | 15,729 | 17,142 | 20,504 |
| Umkreis Berlin 25 km zurücksetzen | 5000 | 16,291 | 18,272 | 15,795 |

## Wiederholen

Auf dem Referenzrechner ohne weitere Builds nacheinander dreimal ausführen.

```sh
CARGO_BUILD_JOBS=3 RUST_TEST_THREADS=1 nice -n 10 cargo test --release --locked ui::load::saved::saved_results_5000 -- --ignored --nocapture --test-threads=1
```

Die [Linux-Plattformprüfung](../.github/workflows/desktop-platform.yml)
führt dieselbe Messreihe als zusätzlichen Test im optimierten Build aus.
Für den direkten Zeitvergleich zählt der oben beschriebene Referenzrechner.
