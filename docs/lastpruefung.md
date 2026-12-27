# Trefferliste mit 5.000 gespeicherten Stellen

Am 27.12.2026 blieb jede der 162 Einzelmessungen unter 100 ms. Der langsamste
erste Listenaufbau dauerte **54,772 ms**, die langsamste Änderung **19,670 ms** beim
Zurücksetzen des Umkreises für Berlin.
Die angezeigte Trefferzahl stimmte in allen Fällen mit der erwarteten Zahl überein.

Die [frühere Messreihe für 0.1.2](lastpruefung-0.1.2.md) umfasste 50 Einzelschritte.
Für 0.2.0 kommen die Filter „Nur als remote eingestuft“ und „Nur aktive
Stellen“ sowie das Zurücksetzen beider Filter hinzu.

## So wurde gemessen

- Gemessen wurde am 27.12.2026 zwischen 13:43:21 und 13:43:40 UTC auf dem Referenzrechner.
  AMD EPYC-Milan, sechs virtuelle Prozessoren unter KVM, 24 GB RAM,
  Ubuntu 26.04.1 LTS, x86-64, Rust 1.101.0. Der optimierte Test der Version
  0.2.0 verwendet den Quellstand [`2beacd9`](https://github.com/justStellaxo/Job-FAInder/commit/2beacd9).
- Der optimierte Test wurde einmal gebaut und danach in drei getrennten
  Prozessen nacheinander ausgeführt, jeweils mit niedriger Priorität
  (`nice -n 10`) und einem Testthread. Die drei Durchläufe begannen um
  13:43:21, 13:43:27 und 13:43:34 UTC.
- Die Kontrolle der Prozesse vor, während und nach jeder Messreihe ergab
  keinen parallelen Build. Während der drei Durchläufe gab es 46, 48
  und 47 Kontrollen im Abstand von etwa 0,11 Sekunden. Kein Übersetzer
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
| Erstes Bild | 5000 | 35,530 | 54,772 | 33,752 |
| Zweite Seite | 5000 | 0,589 | 1,034 | 0,844 |
| Zweite Seite zurücksetzen | 5000 | 0,322 | 0,651 | 0,604 |
| Letzte Seite | 5000 | 0,566 | 0,900 | 0,826 |
| Letzte Seite zurücksetzen | 5000 | 0,348 | 0,738 | 0,643 |
| Text am Ende der Anzeige | 1000 | 7,542 | 11,204 | 8,343 |
| Text am Ende der Anzeige zurücksetzen | 5000 | 2,373 | 3,799 | 2,436 |
| Text und Ort mit Umlaut | 250 | 8,298 | 8,359 | 7,986 |
| Text und Ort mit Umlaut zurücksetzen | 5000 | 2,503 | 2,827 | 2,523 |
| Text ohne Treffer | 0 | 5,867 | 6,245 | 5,983 |
| Text ohne Treffer zurücksetzen | 5000 | 2,322 | 2,751 | 2,678 |
| Status | 1000 | 1,464 | 1,840 | 1,364 |
| Status zurücksetzen | 5000 | 2,459 | 2,277 | 1,935 |
| Ignorierte ausblenden | 4500 | 2,849 | 2,146 | 1,801 |
| Ignorierte ausblenden zurücksetzen | 5000 | 2,238 | 2,062 | 1,872 |
| Passung ab 70 % | 1000 | 1,300 | 1,260 | 1,065 |
| Passung ab 70 % zurücksetzen | 5000 | 2,361 | 1,937 | 1,809 |
| Remote oder hybrid | 2500 | 1,566 | 1,455 | 1,387 |
| Remote oder hybrid zurücksetzen | 5000 | 2,092 | 1,940 | 1,843 |
| Nur als remote eingestuft | 1250 | 1,438 | 1,424 | 1,227 |
| Nur als remote eingestuft zurücksetzen | 5000 | 2,109 | 2,360 | 1,835 |
| Nur aktive Stellen | 3750 | 2,981 | 3,261 | 2,895 |
| Nur aktive Stellen zurücksetzen | 5000 | 1,993 | 2,179 | 1,998 |
| Neueste zuerst | 5000 | 3,642 | 3,427 | 3,363 |
| Neueste zuerst zurücksetzen | 5000 | 2,156 | 2,277 | 2,074 |
| Titel A–Z | 5000 | 2,942 | 3,478 | 2,821 |
| Titel A–Z zurücksetzen | 5000 | 2,232 | 3,334 | 2,112 |
| Firma A–Z | 5000 | 3,605 | 5,710 | 3,619 |
| Firma A–Z zurücksetzen | 5000 | 2,080 | 3,719 | 2,035 |
| Quelle | 2500 | 1,535 | 2,842 | 1,475 |
| Quelle zurücksetzen | 5000 | 2,166 | 3,211 | 1,841 |
| Letzte 7 Tage | 2000 | 4,198 | 3,394 | 3,005 |
| Letzte 7 Tage zurücksetzen | 5000 | 2,997 | 2,578 | 1,967 |
| Veröffentlicht seit | 3000 | 3,704 | 3,896 | 3,405 |
| Veröffentlicht seit zurücksetzen | 5000 | 2,591 | 2,419 | 2,041 |
| Arbeitszeit | 3000 | 11,163 | 7,758 | 10,737 |
| Arbeitszeit zurücksetzen | 5000 | 2,978 | 2,768 | 4,410 |
| Vertrag | 4000 | 9,539 | 8,161 | 10,974 |
| Vertrag zurücksetzen | 5000 | 2,930 | 2,460 | 2,392 |
| Sprache | 2000 | 4,819 | 3,657 | 3,769 |
| Sprache zurücksetzen | 5000 | 3,841 | 2,306 | 2,323 |
| Stufe | 3000 | 5,513 | 4,323 | 4,286 |
| Stufe zurücksetzen | 5000 | 2,215 | 2,092 | 2,110 |
| Mit Gehaltsangabe | 4000 | 6,267 | 4,819 | 5,153 |
| Mit Gehaltsangabe zurücksetzen | 5000 | 3,376 | 2,090 | 2,234 |
| Mindestgehalt EUR | 4000 | 11,825 | 11,086 | 11,465 |
| Fehlende Angaben ausblenden | 2000 | 16,573 | 10,734 | 11,540 |
| Mindestgehalt CHF | 1000 | 18,649 | 11,226 | 11,276 |
| Gehalt zurücksetzen | 5000 | 4,064 | 2,927 | 2,863 |
| Letzter Lauf | 2500 | 3,228 | 2,356 | 2,086 |
| Nur neu im Lauf | 500 | 2,621 | 1,901 | 1,580 |
| Alle Läufe | 5000 | 3,033 | 2,155 | 1,802 |
| Umkreis Berlin 25 km | 2500 | 18,952 | 12,480 | 12,310 |
| Umkreis Berlin 25 km zurücksetzen | 5000 | 19,670 | 12,915 | 18,801 |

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

Zwei Vorversuche mit `136d945` und sieben mit `2beacd9` sind von der
Tabelle getrennt. Dabei liefen weitere Bauprogramme an oder der
Prozessmonitor meldete Cargo, ohne dass seine Tätigkeit feststand.
Alle sieben Vorversuche mit `2beacd9` hielten die Zeitgrenze ein. Für
die drei ausgewerteten Durchläufe wurde zusätzlich geprüft, ob Cargo
tatsächlich baut oder nur auf einen bereits gestarteten Test wartet.

## Wiederholen

Auf dem Referenzrechner ohne weitere Builds nacheinander dreimal ausführen.

```sh
CARGO_BUILD_JOBS=3 RUST_TEST_THREADS=1 nice -n 10 cargo test --release --locked ui::load::saved::saved_results_5000 -- --ignored --nocapture --test-threads=1
```

Die [Linux-Plattformprüfung](../.github/workflows/desktop-platform.yml)
führt dieselbe Messreihe als zusätzlichen Test im optimierten Build aus.
Für den direkten Zeitvergleich zählt der oben beschriebene Referenzrechner.
