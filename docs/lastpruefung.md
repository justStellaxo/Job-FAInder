# Trefferliste mit 5.000 gespeicherten Stellen

Am 27.12.2026 blieb jede der 162 Einzelmessungen unter 100 ms. Der langsamste
erste Listenaufbau dauerte **38,486 ms**, die langsamste Änderung **31,689 ms** beim
Zurücksetzen des Umkreises für Berlin.
Die angezeigte Trefferzahl stimmte in allen Fällen mit der erwarteten Zahl überein.

Die [Messreihe für 0.2.0](https://github.com/justStellaxo/Job-FAInder/blob/cff014bf4023f379cd253a6530a091b9017d3004/docs/lastpruefung.md)
enthält dieselben 54 Schritte je Durchlauf. Die
[frühere Messreihe für 0.1.2](lastpruefung-0.1.2.md) umfasste 50 Einzelschritte.
Neu seit 0.2.0 sind „Nur als remote eingestuft“ und „Nur aktive Stellen“
sowie das Zurücksetzen beider Filter.

## So wurde gemessen

- Gemessen wurde am 27.12.2026 zwischen 21:13:09 und 21:13:29 UTC auf dem Referenzrechner.
  AMD EPYC-Milan, sechs virtuelle Prozessoren unter KVM, 24 GB RAM,
  Ubuntu 26.04.1 LTS, x86-64, Rust 1.101.0. Der optimierte Test der Version
  0.3.0 verwendet den Quellstand [`e58018c`](https://github.com/justStellaxo/Job-FAInder/commit/e58018c).
- Der optimierte Test wurde einmal gebaut und danach in drei getrennten
  Prozessen nacheinander ausgeführt, jeweils mit niedriger Priorität
  (`nice -n 10`) und einem Testthread. Die drei Durchläufe begannen um
  21:13:09, 21:13:16 und 21:13:23 UTC.
- Die Kontrolle der Prozesse vor, während und nach jeder Messreihe ergab
  keinen parallelen Build. Während der drei Durchläufe gab es jeweils 51
  Kontrollen im Abstand von etwa 0,11 Sekunden. Kein Übersetzer
  oder Linker war aktiv. Ein anderes, bereits gebautes Testprogramm lief
  im Hintergrund. Das darauf wartende Cargo war bei allen Kontrollen
  im Schlafzustand. Seine CPU-Zähler sowie die Prozessnummern und
  Startzeiten beider Programme blieben je Durchlauf unverändert.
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
| Erstes Bild | 5000 | 32,486 | 38,422 | 38,486 |
| Zweite Seite | 5000 | 0,845 | 0,690 | 0,831 |
| Zweite Seite zurücksetzen | 5000 | 0,626 | 0,338 | 0,501 |
| Letzte Seite | 5000 | 0,847 | 0,624 | 0,595 |
| Letzte Seite zurücksetzen | 5000 | 0,673 | 0,359 | 0,478 |
| Text am Ende der Anzeige | 1000 | 11,544 | 14,523 | 9,074 |
| Text am Ende der Anzeige zurücksetzen | 5000 | 6,127 | 3,451 | 3,361 |
| Text und Ort mit Umlaut | 250 | 12,505 | 10,214 | 8,674 |
| Text und Ort mit Umlaut zurücksetzen | 5000 | 4,556 | 3,845 | 4,186 |
| Text ohne Treffer | 0 | 9,497 | 7,628 | 8,617 |
| Text ohne Treffer zurücksetzen | 5000 | 4,781 | 4,027 | 3,791 |
| Status | 1000 | 5,203 | 2,274 | 7,891 |
| Status zurücksetzen | 5000 | 3,635 | 3,783 | 2,916 |
| Ignorierte ausblenden | 4500 | 3,172 | 3,617 | 3,291 |
| Ignorierte ausblenden zurücksetzen | 5000 | 3,167 | 3,492 | 2,478 |
| Passung ab 70 % | 1000 | 1,894 | 2,222 | 2,340 |
| Passung ab 70 % zurücksetzen | 5000 | 3,124 | 3,273 | 3,488 |
| Remote oder hybrid | 2500 | 2,028 | 2,461 | 3,268 |
| Remote oder hybrid zurücksetzen | 5000 | 2,008 | 2,893 | 2,711 |
| Nur als remote eingestuft | 1250 | 1,617 | 2,004 | 1,909 |
| Nur als remote eingestuft zurücksetzen | 5000 | 2,402 | 3,356 | 3,358 |
| Nur aktive Stellen | 3750 | 3,116 | 4,003 | 4,718 |
| Nur aktive Stellen zurücksetzen | 5000 | 2,105 | 3,074 | 3,524 |
| Neueste zuerst | 5000 | 4,804 | 5,403 | 4,900 |
| Neueste zuerst zurücksetzen | 5000 | 2,905 | 3,436 | 3,087 |
| Titel A–Z | 5000 | 3,693 | 4,495 | 4,944 |
| Titel A–Z zurücksetzen | 5000 | 2,588 | 13,288 | 3,237 |
| Firma A–Z | 5000 | 3,646 | 7,276 | 5,088 |
| Firma A–Z zurücksetzen | 5000 | 8,821 | 3,413 | 3,394 |
| Quelle | 2500 | 1,890 | 2,633 | 2,122 |
| Quelle zurücksetzen | 5000 | 2,022 | 3,295 | 4,063 |
| Letzte 7 Tage | 2000 | 2,972 | 3,811 | 3,376 |
| Letzte 7 Tage zurücksetzen | 5000 | 2,234 | 3,579 | 2,635 |
| Veröffentlicht seit | 3000 | 3,497 | 4,718 | 4,738 |
| Veröffentlicht seit zurücksetzen | 5000 | 2,258 | 3,863 | 2,877 |
| Arbeitszeit | 3000 | 8,406 | 9,762 | 24,908 |
| Arbeitszeit zurücksetzen | 5000 | 3,153 | 3,661 | 3,290 |
| Vertrag | 4000 | 8,780 | 9,757 | 8,216 |
| Vertrag zurücksetzen | 5000 | 2,665 | 3,399 | 2,648 |
| Sprache | 2000 | 3,677 | 4,742 | 3,828 |
| Sprache zurücksetzen | 5000 | 2,123 | 3,640 | 2,481 |
| Stufe | 3000 | 4,239 | 6,163 | 5,080 |
| Stufe zurücksetzen | 5000 | 1,995 | 3,292 | 2,568 |
| Mit Gehaltsangabe | 4000 | 5,014 | 6,357 | 5,189 |
| Mit Gehaltsangabe zurücksetzen | 5000 | 2,824 | 3,148 | 2,565 |
| Mindestgehalt EUR | 4000 | 12,146 | 26,686 | 12,351 |
| Fehlende Angaben ausblenden | 2000 | 11,114 | 22,522 | 11,801 |
| Mindestgehalt CHF | 1000 | 11,048 | 13,221 | 11,813 |
| Gehalt zurücksetzen | 5000 | 2,726 | 4,542 | 3,476 |
| Letzter Lauf | 2500 | 2,320 | 2,971 | 2,692 |
| Nur neu im Lauf | 500 | 2,052 | 2,141 | 1,983 |
| Alle Läufe | 5000 | 2,136 | 2,653 | 2,419 |
| Umkreis Berlin 25 km | 2500 | 13,255 | 14,760 | 18,549 |
| Umkreis Berlin 25 km zurücksetzen | 5000 | 12,800 | 31,689 | 14,712 |

## Vergleich mit den Plattformprüfungen

In einem [früheren Test auf GitHub](https://github.com/justStellaxo/Job-FAInder/actions/runs/52102007037/job/161104919225)
überschritt „Text ohne Treffer“ mit 100,489 ms die Grenze. Der Test schlug
daher fehl. Eine einzelne Messung erlaubt keinen Schluss auf die Ursache.
Seit [der Änderung am Textfilter](https://github.com/justStellaxo/Job-FAInder/commit/7783db5)
prüft die Liste identische Suchwörter nur einmal. Die gleichen 54 Schritte
mit unveränderter Zeitgrenze bestanden in den folgenden Prüfungen.

- [Linux mit `136d945`](https://github.com/justStellaxo/Job-FAInder/actions/runs/52103638579/job/161110202857)
  benötigte für „Text ohne Treffer“ 5,669 ms.
- [Linux mit `e341e73`](https://github.com/justStellaxo/Job-FAInder/actions/runs/52107805329/job/161123551993)
  benötigte dafür 5,710 ms. Das erste Bild dauerte 22,182 ms, die
  langsamste Änderung 11,763 ms. Alle Trefferzahlen stimmten.
- [Linux mit `2beacd9`](https://github.com/justStellaxo/Job-FAInder/actions/runs/52110326737/job/161131593983)
  benötigte dafür 4,693 ms. Das erste Bild dauerte 17,007 ms, die
  langsamste Änderung 10,024 ms für den Umkreis Berlin mit 25 km.
  Auch hier stimmten alle 54 Trefferzahlen.
- [Linux mit `e58018c`](https://github.com/justStellaxo/Job-FAInder/actions/runs/52171974186/job/161329042319)
  benötigte 16,378 ms für das erste Bild, 3,995 ms für „Text ohne Treffer“
  und höchstens 9,313 ms für eine Änderung (Umkreis Berlin 25 km).
  Alle 54 Trefferzahlen stimmten.

Zwei Vorversuche mit `136d945` und sieben mit `2beacd9` sind von der
früheren Messreihe getrennt. Dabei liefen weitere Bauprogramme an oder der
Prozessmonitor meldete Cargo, ohne dass seine Tätigkeit feststand.
Alle sieben Vorversuche mit `2beacd9` hielten die Zeitgrenze ein. Seitdem
wird bei jedem Durchlauf zusätzlich geprüft, ob Cargo
tatsächlich baut oder nur auf einen bereits gestarteten Test wartet.

## Wiederholen

Auf dem Referenzrechner ohne weitere Builds nacheinander dreimal ausführen.

```sh
CARGO_BUILD_JOBS=3 RUST_TEST_THREADS=1 nice -n 10 cargo test --release --locked ui::load::saved::saved_results_5000 -- --ignored --nocapture --test-threads=1
```

Die [Linux-Plattformprüfung](../.github/workflows/desktop-platform.yml)
führt dieselbe Messreihe als zusätzlichen Test im optimierten Build aus.
Für den direkten Zeitvergleich zählt der oben beschriebene Referenzrechner.
