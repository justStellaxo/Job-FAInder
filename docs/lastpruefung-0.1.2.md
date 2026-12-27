# Trefferliste mit 5.000 gespeicherten Stellen

Am 27.12.2026 blieb jede der 150 Einzelmessungen unter 100 ms. Der langsamste
erste Listenaufbau dauerte **31,78 ms**, die langsamste Änderung **22,758 ms**.
Die angezeigte Trefferzahl stimmte in allen Fällen mit der erwarteten Zahl überein.

## So wurde gemessen

- Gemessen wurde am 27.12.2026 zwischen 05:36:38 und 05:36:54 UTC auf dem Referenzrechner.
  AMD EPYC-Milan, sechs virtuelle Prozessoren unter KVM, 24 GB RAM,
  Ubuntu 26.04.1 LTS, x86-64, Rust 1.101.0. Der optimierte Test der Version
  0.1.2 verwendet den Quellstand [`4c24f74`](https://github.com/justStellaxo/Job-FAInder/commit/4c24f74).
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
| Erstes Bild | 5000 | 31,296 | 31,565 | 31,780 |
| Zweite Seite | 5000 | 0,512 | 0,569 | 0,536 |
| Zweite Seite zurücksetzen | 5000 | 0,411 | 0,306 | 0,296 |
| Letzte Seite | 5000 | 0,494 | 0,623 | 0,388 |
| Letzte Seite zurücksetzen | 5000 | 0,422 | 0,345 | 0,358 |
| Text am Ende der Anzeige | 1000 | 11,087 | 10,771 | 10,383 |
| Text am Ende der Anzeige zurücksetzen | 5000 | 5,696 | 5,463 | 5,103 |
| Text und Ort mit Umlaut | 250 | 11,218 | 11,531 | 12,336 |
| Text und Ort mit Umlaut zurücksetzen | 5000 | 5,331 | 5,824 | 8,468 |
| Text ohne Treffer | 0 | 8,727 | 9,653 | 12,912 |
| Text ohne Treffer zurücksetzen | 5000 | 5,263 | 6,073 | 7,543 |
| Status | 1000 | 3,858 | 4,536 | 5,797 |
| Status zurücksetzen | 5000 | 5,177 | 5,792 | 6,590 |
| Ignorierte ausblenden | 4500 | 5,038 | 5,334 | 4,720 |
| Ignorierte ausblenden zurücksetzen | 5000 | 5,578 | 5,599 | 4,524 |
| Passung ab 70 % | 1000 | 3,912 | 4,396 | 3,455 |
| Passung ab 70 % zurücksetzen | 5000 | 4,988 | 5,497 | 4,165 |
| Remote oder hybrid | 2500 | 4,162 | 4,766 | 4,775 |
| Remote oder hybrid zurücksetzen | 5000 | 4,220 | 5,368 | 5,038 |
| Neueste zuerst | 5000 | 5,326 | 6,764 | 5,815 |
| Neueste zuerst zurücksetzen | 5000 | 4,269 | 5,829 | 4,913 |
| Titel A–Z | 5000 | 4,916 | 6,623 | 5,245 |
| Titel A–Z zurücksetzen | 5000 | 4,294 | 5,795 | 4,255 |
| Firma A–Z | 5000 | 5,553 | 7,007 | 5,746 |
| Firma A–Z zurücksetzen | 5000 | 4,103 | 5,211 | 4,162 |
| Quelle | 2500 | 3,601 | 4,856 | 3,544 |
| Quelle zurücksetzen | 5000 | 3,864 | 5,157 | 4,034 |
| Letzte 7 Tage | 2000 | 4,504 | 5,906 | 4,856 |
| Letzte 7 Tage zurücksetzen | 5000 | 4,184 | 5,678 | 4,093 |
| Veröffentlicht seit | 3000 | 5,897 | 6,795 | 5,359 |
| Veröffentlicht seit zurücksetzen | 5000 | 4,288 | 5,612 | 4,426 |
| Arbeitszeit | 3000 | 9,700 | 11,677 | 9,792 |
| Arbeitszeit zurücksetzen | 5000 | 4,497 | 6,018 | 4,993 |
| Vertrag | 4000 | 9,914 | 11,971 | 10,458 |
| Vertrag zurücksetzen | 5000 | 4,514 | 7,654 | 5,068 |
| Sprache | 2000 | 5,852 | 9,974 | 6,009 |
| Sprache zurücksetzen | 5000 | 4,359 | 8,556 | 4,576 |
| Stufe | 3000 | 6,746 | 11,689 | 6,619 |
| Stufe zurücksetzen | 5000 | 3,926 | 7,181 | 4,216 |
| Mit Gehaltsangabe | 4000 | 7,567 | 9,803 | 7,231 |
| Mit Gehaltsangabe zurücksetzen | 5000 | 4,577 | 6,237 | 4,492 |
| Mindestgehalt EUR | 4000 | 13,390 | 15,983 | 13,955 |
| Fehlende Angaben ausblenden | 2000 | 13,621 | 15,111 | 13,683 |
| Mindestgehalt CHF | 1000 | 13,519 | 22,758 | 13,367 |
| Gehalt zurücksetzen | 5000 | 5,418 | 8,723 | 4,945 |
| Letzter Lauf | 2500 | 4,708 | 6,740 | 3,896 |
| Nur neu im Lauf | 500 | 3,462 | 3,954 | 2,939 |
| Alle Läufe | 5000 | 4,497 | 5,127 | 3,904 |
| Umkreis Berlin 25 km | 2500 | 15,043 | 15,777 | 14,852 |
| Umkreis Berlin 25 km zurücksetzen | 5000 | 15,348 | 15,587 | 15,148 |

## Wiederholen

Auf dem Referenzrechner ohne weitere Builds nacheinander dreimal ausführen.

```sh
CARGO_BUILD_JOBS=3 RUST_TEST_THREADS=1 nice -n 10 cargo test --release --locked ui::load::saved::saved_results_5000 -- --ignored --nocapture --test-threads=1
```

Die [Linux-Plattformprüfung](../.github/workflows/desktop-platform.yml)
führt dieselbe Messreihe als zusätzlichen Test im optimierten Build aus.
Für den direkten Zeitvergleich zählt der oben beschriebene Referenzrechner.
