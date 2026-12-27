# Trefferliste mit 5.000 gespeicherten Stellen

Am 27.12.2026 blieb jede der 162 Einzelmessungen unter 100 ms. Der langsamste
erste Listenaufbau dauerte **31,94 ms**, die langsamste Änderung **18,174 ms**.
Die angezeigte Trefferzahl stimmte in allen Fällen mit der erwarteten Zahl überein.

Die [frühere Messreihe für 0.1.2](lastpruefung-0.1.2.md) umfasste 50 Einzelschritte.
Für 0.2.0 kommen die Filter „Nur als remote eingestuft“ und „Nur aktive
Stellen“ sowie das Zurücksetzen beider Filter hinzu.

## So wurde gemessen

- Gemessen wurde am 27.12.2026 zwischen 12:31:02 und 12:31:20 UTC auf dem Referenzrechner.
  AMD EPYC-Milan, sechs virtuelle Prozessoren unter KVM, 24 GB RAM,
  Ubuntu 26.04.1 LTS, x86-64, Rust 1.101.0. Der optimierte Test der Version
  0.2.0 verwendet den Quellstand [`e341e73`](https://github.com/justStellaxo/Job-FAInder/commit/e341e73).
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
| Erstes Bild | 5000 | 29,464 | 31,940 | 31,630 |
| Zweite Seite | 5000 | 0,828 | 0,487 | 0,502 |
| Zweite Seite zurücksetzen | 5000 | 0,631 | 0,373 | 0,494 |
| Letzte Seite | 5000 | 0,439 | 0,510 | 0,491 |
| Letzte Seite zurücksetzen | 5000 | 0,396 | 0,395 | 0,408 |
| Text am Ende der Anzeige | 1000 | 7,543 | 7,416 | 8,725 |
| Text am Ende der Anzeige zurücksetzen | 5000 | 2,488 | 2,793 | 2,866 |
| Text und Ort mit Umlaut | 250 | 7,644 | 8,034 | 8,056 |
| Text und Ort mit Umlaut zurücksetzen | 5000 | 2,400 | 2,683 | 2,762 |
| Text ohne Treffer | 0 | 5,535 | 5,673 | 5,846 |
| Text ohne Treffer zurücksetzen | 5000 | 2,355 | 2,543 | 2,659 |
| Status | 1000 | 1,484 | 1,606 | 1,932 |
| Status zurücksetzen | 5000 | 1,942 | 2,287 | 2,529 |
| Ignorierte ausblenden | 4500 | 1,953 | 2,176 | 2,411 |
| Ignorierte ausblenden zurücksetzen | 5000 | 2,027 | 2,226 | 2,303 |
| Passung ab 70 % | 1000 | 1,100 | 1,411 | 1,328 |
| Passung ab 70 % zurücksetzen | 5000 | 1,931 | 2,167 | 2,063 |
| Remote oder hybrid | 2500 | 1,736 | 1,616 | 1,722 |
| Remote oder hybrid zurücksetzen | 5000 | 2,306 | 1,886 | 1,986 |
| Nur als remote eingestuft | 1250 | 1,308 | 1,451 | 1,385 |
| Nur als remote eingestuft zurücksetzen | 5000 | 2,020 | 1,968 | 1,958 |
| Nur aktive Stellen | 3750 | 3,308 | 3,076 | 3,038 |
| Nur aktive Stellen zurücksetzen | 5000 | 1,847 | 2,220 | 2,003 |
| Neueste zuerst | 5000 | 2,964 | 3,549 | 3,170 |
| Neueste zuerst zurücksetzen | 5000 | 1,938 | 2,554 | 2,398 |
| Titel A–Z | 5000 | 2,870 | 3,125 | 5,237 |
| Titel A–Z zurücksetzen | 5000 | 1,986 | 2,442 | 3,998 |
| Firma A–Z | 5000 | 3,168 | 3,828 | 4,618 |
| Firma A–Z zurücksetzen | 5000 | 1,852 | 2,292 | 2,628 |
| Quelle | 2500 | 1,461 | 2,008 | 1,981 |
| Quelle zurücksetzen | 5000 | 2,118 | 2,538 | 2,363 |
| Letzte 7 Tage | 2000 | 2,568 | 3,375 | 2,968 |
| Letzte 7 Tage zurücksetzen | 5000 | 2,001 | 3,206 | 2,378 |
| Veröffentlicht seit | 3000 | 3,239 | 4,561 | 3,613 |
| Veröffentlicht seit zurücksetzen | 5000 | 2,764 | 3,297 | 2,178 |
| Arbeitszeit | 3000 | 8,316 | 8,134 | 8,252 |
| Arbeitszeit zurücksetzen | 5000 | 2,497 | 2,564 | 2,612 |
| Vertrag | 4000 | 7,754 | 8,567 | 8,499 |
| Vertrag zurücksetzen | 5000 | 2,266 | 2,523 | 2,638 |
| Sprache | 2000 | 4,152 | 3,907 | 4,411 |
| Sprache zurücksetzen | 5000 | 2,242 | 2,301 | 2,452 |
| Stufe | 3000 | 4,227 | 6,185 | 4,769 |
| Stufe zurücksetzen | 5000 | 2,217 | 3,547 | 2,260 |
| Mit Gehaltsangabe | 4000 | 5,900 | 5,565 | 5,362 |
| Mit Gehaltsangabe zurücksetzen | 5000 | 2,651 | 2,504 | 2,185 |
| Mindestgehalt EUR | 4000 | 12,184 | 13,054 | 11,888 |
| Fehlende Angaben ausblenden | 2000 | 11,409 | 11,780 | 11,376 |
| Mindestgehalt CHF | 1000 | 18,174 | 12,149 | 10,888 |
| Gehalt zurücksetzen | 5000 | 3,221 | 3,079 | 2,741 |
| Letzter Lauf | 2500 | 2,310 | 2,574 | 2,390 |
| Nur neu im Lauf | 500 | 1,678 | 1,891 | 1,838 |
| Alle Läufe | 5000 | 1,908 | 2,168 | 2,025 |
| Umkreis Berlin 25 km | 2500 | 11,788 | 12,914 | 12,735 |
| Umkreis Berlin 25 km zurücksetzen | 5000 | 12,548 | 14,680 | 13,006 |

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

Auf dem Referenzrechner liefen bei zwei Vorversuchen mit `136d945`
andere Bauprogramme an. Diese Versuche blieben getrennt von den
drei Messreihen in der Tabelle. Für den Zielwert gilt der Referenzrechner.

## Wiederholen

Auf dem Referenzrechner ohne weitere Builds nacheinander dreimal ausführen.

```sh
CARGO_BUILD_JOBS=3 RUST_TEST_THREADS=1 nice -n 10 cargo test --release --locked ui::load::saved::saved_results_5000 -- --ignored --nocapture --test-threads=1
```

Die [Linux-Plattformprüfung](../.github/workflows/desktop-platform.yml)
führt dieselbe Messreihe als zusätzlichen Test im optimierten Build aus.
Für den direkten Zeitvergleich zählt der oben beschriebene Referenzrechner.
