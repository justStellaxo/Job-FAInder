# Trefferliste mit 5.000 gespeicherten Stellen

Am 27.12.2026 blieb jede der 162 Einzelmessungen unter 100 ms. Der langsamste
erste Listenaufbau dauerte **36,393 ms**, die langsamste Änderung **14,743 ms**
bei „Fehlende Angaben ausblenden“.
Die angezeigte Trefferzahl stimmte in allen Fällen mit der erwarteten Zahl überein.

Die [erste Messreihe für 0.3.0](https://github.com/justStellaxo/Job-FAInder/blob/08ee1f2/docs/lastpruefung.md) entstand vor der letzten
Korrektur für Linux-Bildschirmleser. Die [Messreihe für 0.2.0](https://github.com/justStellaxo/Job-FAInder/blob/cff014bf4023f379cd253a6530a091b9017d3004/docs/lastpruefung.md)
enthält dieselben 54 Schritte je Durchlauf. Die
[frühere Messreihe für 0.1.2](lastpruefung-0.1.2.md) umfasste 50 Einzelschritte.
Neu seit 0.2.0 sind „Nur als remote eingestuft“ und „Nur aktive Stellen“
sowie das Zurücksetzen beider Filter.

## So wurde gemessen

- Gemessen wurde am 27.12.2026 zwischen 21:37:01 und 21:43:00 UTC auf dem Referenzrechner.
  AMD EPYC-Milan, sechs virtuelle Prozessoren unter KVM, 24 GB RAM,
  Ubuntu 26.04.1 LTS, x86-64, Rust 1.101.0. Der optimierte Test der Version
  0.3.0 verwendet den Quellstand [`1f89100`](https://github.com/justStellaxo/Job-FAInder/commit/1f89100).
- Der optimierte Test wurde einmal gebaut und danach in drei getrennten
  Prozessen nacheinander ausgeführt, jeweils mit niedriger Priorität
  (`nice -n 10`) und einem Testthread. Die drei Durchläufe begannen um
  21:37:01, 21:42:49 und 21:42:55 UTC.
- Die Kontrolle der Prozesse vor, während und nach jeder Messreihe ergab
  keinen parallelen Build. Beim ersten Lauf gab es 48 Kontrollen,
  beim zweiten 46 und beim dritten 45. Die Abstände betrugen rund
  0,1 Sekunden. Kein Übersetzer oder Linker war aktiv.
  In allen drei Läufen lief im Hintergrund bereits ein anderer Test.
  Das darauf wartende Cargo war im Schlafzustand. Seine CPU-Zähler sowie
  die Prozessnummern und Startzeiten blieben je Durchlauf unverändert.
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
| Erstes Bild | 5000 | 29,777 | 36,393 | 35,156 |
| Zweite Seite | 5000 | 0,557 | 0,562 | 0,488 |
| Zweite Seite zurücksetzen | 5000 | 0,365 | 0,376 | 0,421 |
| Letzte Seite | 5000 | 0,431 | 0,542 | 0,443 |
| Letzte Seite zurücksetzen | 5000 | 0,444 | 0,390 | 0,382 |
| Text am Ende der Anzeige | 1000 | 8,172 | 8,300 | 8,526 |
| Text am Ende der Anzeige zurücksetzen | 5000 | 3,091 | 2,974 | 3,040 |
| Text und Ort mit Umlaut | 250 | 8,915 | 10,451 | 8,801 |
| Text und Ort mit Umlaut zurücksetzen | 5000 | 3,019 | 3,172 | 3,144 |
| Text ohne Treffer | 0 | 6,800 | 9,587 | 6,390 |
| Text ohne Treffer zurücksetzen | 5000 | 2,911 | 4,617 | 3,337 |
| Status | 1000 | 1,462 | 2,746 | 2,032 |
| Status zurücksetzen | 5000 | 2,203 | 4,039 | 2,810 |
| Ignorierte ausblenden | 4500 | 1,948 | 4,080 | 3,246 |
| Ignorierte ausblenden zurücksetzen | 5000 | 2,012 | 3,745 | 3,033 |
| Passung ab 70 % | 1000 | 1,122 | 2,318 | 1,719 |
| Passung ab 70 % zurücksetzen | 5000 | 1,855 | 3,211 | 3,273 |
| Remote oder hybrid | 2500 | 1,557 | 2,512 | 2,859 |
| Remote oder hybrid zurücksetzen | 5000 | 2,109 | 2,774 | 3,237 |
| Nur als remote eingestuft | 1250 | 1,446 | 1,502 | 2,480 |
| Nur als remote eingestuft zurücksetzen | 5000 | 2,304 | 2,189 | 3,325 |
| Nur aktive Stellen | 3750 | 3,247 | 3,184 | 3,690 |
| Nur aktive Stellen zurücksetzen | 5000 | 2,260 | 2,103 | 2,300 |
| Neueste zuerst | 5000 | 3,619 | 3,423 | 4,283 |
| Neueste zuerst zurücksetzen | 5000 | 2,392 | 2,228 | 2,695 |
| Titel A–Z | 5000 | 2,891 | 2,879 | 3,358 |
| Titel A–Z zurücksetzen | 5000 | 2,174 | 2,152 | 3,236 |
| Firma A–Z | 5000 | 3,405 | 3,468 | 3,948 |
| Firma A–Z zurücksetzen | 5000 | 2,003 | 2,085 | 2,387 |
| Quelle | 2500 | 1,532 | 1,582 | 1,680 |
| Quelle zurücksetzen | 5000 | 1,933 | 2,048 | 1,973 |
| Letzte 7 Tage | 2000 | 2,780 | 2,872 | 2,821 |
| Letzte 7 Tage zurücksetzen | 5000 | 2,161 | 2,771 | 2,126 |
| Veröffentlicht seit | 3000 | 3,193 | 3,799 | 3,437 |
| Veröffentlicht seit zurücksetzen | 5000 | 2,047 | 2,383 | 2,455 |
| Arbeitszeit | 3000 | 7,684 | 8,060 | 7,964 |
| Arbeitszeit zurücksetzen | 5000 | 2,304 | 2,594 | 2,984 |
| Vertrag | 4000 | 7,557 | 9,875 | 8,335 |
| Vertrag zurücksetzen | 5000 | 2,306 | 2,758 | 2,672 |
| Sprache | 2000 | 3,810 | 3,982 | 3,902 |
| Sprache zurücksetzen | 5000 | 2,945 | 2,962 | 2,588 |
| Stufe | 3000 | 4,460 | 4,474 | 4,780 |
| Stufe zurücksetzen | 5000 | 2,118 | 2,106 | 2,463 |
| Mit Gehaltsangabe | 4000 | 5,035 | 5,684 | 5,971 |
| Mit Gehaltsangabe zurücksetzen | 5000 | 2,056 | 3,169 | 2,820 |
| Mindestgehalt EUR | 4000 | 11,047 | 13,704 | 12,427 |
| Fehlende Angaben ausblenden | 2000 | 11,716 | 14,743 | 11,639 |
| Mindestgehalt CHF | 1000 | 11,904 | 14,301 | 11,680 |
| Gehalt zurücksetzen | 5000 | 3,148 | 3,997 | 3,370 |
| Letzter Lauf | 2500 | 2,570 | 2,955 | 2,488 |
| Nur neu im Lauf | 500 | 1,800 | 1,937 | 1,950 |
| Alle Läufe | 5000 | 2,150 | 2,707 | 2,351 |
| Umkreis Berlin 25 km | 2500 | 13,639 | 12,718 | 12,804 |
| Umkreis Berlin 25 km zurücksetzen | 5000 | 14,725 | 12,396 | 13,572 |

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
- [Linux mit `1f89100`](https://github.com/justStellaxo/Job-FAInder/actions/runs/52174632261/job/161337586525)
  benötigte 19,911 ms für das erste Bild, 5,437 ms für „Text ohne Treffer“
  und höchstens 21,618 ms für eine Änderung (Mindestgehalt CHF).
  Alle 54 Trefferzahlen stimmten.

Zwei Vorversuche mit `136d945` und sieben mit `2beacd9` sind von der
früheren Messreihe getrennt. Dabei liefen weitere Bauprogramme an oder der
Prozessmonitor meldete Cargo, ohne dass seine Tätigkeit feststand.
Alle sieben Vorversuche mit `2beacd9` hielten die Zeitgrenze ein. Seitdem
wird bei jedem Durchlauf zusätzlich geprüft, ob Cargo
tatsächlich baut oder nur auf einen bereits gestarteten Test wartet.

Beim Stand `1f89100` startete während eines weiteren Durchlaufs ein
anderer Build. Dieser Durchlauf blieb für die Tabelle unberücksichtigt.
Alle drei aufgeführten Durchläufe waren frei von parallelen Builds.

## Wiederholen

Auf dem Referenzrechner ohne weitere Builds nacheinander dreimal ausführen.

```sh
CARGO_BUILD_JOBS=3 RUST_TEST_THREADS=1 nice -n 10 cargo test --release --locked ui::load::saved::saved_results_5000 -- --ignored --nocapture --test-threads=1
```

Die [Linux-Plattformprüfung](../.github/workflows/desktop-platform.yml)
führt dieselbe Messreihe als zusätzlichen Test im optimierten Build aus.
Für den direkten Zeitvergleich zählt der oben beschriebene Referenzrechner.
