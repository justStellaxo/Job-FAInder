# Trefferliste mit 5.000 gespeicherten Stellen

Am 27.12.2026 blieb jede der 162 Einzelmessungen unter 100 ms. Der langsamste
erste Listenaufbau dauerte **38,767 ms**, die langsamste Änderung **20,12 ms**.
Die angezeigte Trefferzahl stimmte in allen Fällen mit der erwarteten Zahl überein.

Die [frühere Messreihe für 0.1.2](lastpruefung-0.1.2.md) umfasste 50 Einzelschritte.
Für 0.2.0 kommen die Filter „Nur als remote eingestuft“ und „Nur aktive
Stellen“ sowie das Zurücksetzen beider Filter hinzu.

## So wurde gemessen

- Gemessen wurde am 27.12.2026 zwischen 09:54:02 und 09:54:18 UTC auf dem Referenzrechner.
  AMD EPYC-Milan, sechs virtuelle Prozessoren unter KVM, 24 GB RAM,
  Ubuntu 26.04.1 LTS, x86-64, Rust 1.101.0. Der optimierte Test der Version
  0.2.0 verwendet den Quellstand [`83a85d8`](https://github.com/justStellaxo/Job-FAInder/commit/83a85d8).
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
| Erstes Bild | 5000 | 31,880 | 32,829 | 38,767 |
| Zweite Seite | 5000 | 0,540 | 0,599 | 0,642 |
| Zweite Seite zurücksetzen | 5000 | 0,441 | 0,316 | 0,437 |
| Letzte Seite | 5000 | 0,431 | 0,482 | 0,456 |
| Letzte Seite zurücksetzen | 5000 | 0,355 | 0,359 | 0,359 |
| Text am Ende der Anzeige | 1000 | 10,631 | 10,554 | 12,668 |
| Text am Ende der Anzeige zurücksetzen | 5000 | 5,626 | 4,896 | 6,921 |
| Text und Ort mit Umlaut | 250 | 15,022 | 10,680 | 14,004 |
| Text und Ort mit Umlaut zurücksetzen | 5000 | 7,899 | 4,868 | 7,685 |
| Text ohne Treffer | 0 | 13,611 | 8,540 | 13,263 |
| Text ohne Treffer zurücksetzen | 5000 | 6,917 | 4,648 | 6,215 |
| Status | 1000 | 3,589 | 4,020 | 6,425 |
| Status zurücksetzen | 5000 | 3,952 | 4,136 | 7,318 |
| Ignorierte ausblenden | 4500 | 4,012 | 3,918 | 7,909 |
| Ignorierte ausblenden zurücksetzen | 5000 | 6,264 | 3,972 | 7,628 |
| Passung ab 70 % | 1000 | 5,677 | 3,290 | 6,355 |
| Passung ab 70 % zurücksetzen | 5000 | 5,941 | 3,913 | 7,684 |
| Remote oder hybrid | 2500 | 5,306 | 3,592 | 7,270 |
| Remote oder hybrid zurücksetzen | 5000 | 5,537 | 4,035 | 7,954 |
| Nur als remote eingestuft | 1250 | 3,335 | 3,590 | 6,442 |
| Nur als remote eingestuft zurücksetzen | 5000 | 4,059 | 4,032 | 5,236 |
| Nur aktive Stellen | 3750 | 5,013 | 5,111 | 5,750 |
| Nur aktive Stellen zurücksetzen | 5000 | 3,815 | 4,125 | 4,250 |
| Neueste zuerst | 5000 | 6,459 | 5,359 | 5,395 |
| Neueste zuerst zurücksetzen | 5000 | 6,165 | 4,271 | 4,101 |
| Titel A–Z | 5000 | 7,184 | 5,177 | 4,680 |
| Titel A–Z zurücksetzen | 5000 | 4,716 | 4,508 | 4,057 |
| Firma A–Z | 5000 | 5,730 | 5,591 | 5,339 |
| Firma A–Z zurücksetzen | 5000 | 4,226 | 4,189 | 3,978 |
| Quelle | 2500 | 3,614 | 3,771 | 3,654 |
| Quelle zurücksetzen | 5000 | 3,951 | 4,152 | 4,292 |
| Letzte 7 Tage | 2000 | 4,706 | 4,703 | 4,820 |
| Letzte 7 Tage zurücksetzen | 5000 | 4,119 | 4,149 | 4,192 |
| Veröffentlicht seit | 3000 | 5,572 | 6,508 | 5,316 |
| Veröffentlicht seit zurücksetzen | 5000 | 4,366 | 5,173 | 4,241 |
| Arbeitszeit | 3000 | 10,063 | 10,286 | 10,904 |
| Arbeitszeit zurücksetzen | 5000 | 4,863 | 4,865 | 4,968 |
| Vertrag | 4000 | 13,069 | 11,795 | 10,076 |
| Vertrag zurücksetzen | 5000 | 4,695 | 5,788 | 4,617 |
| Sprache | 2000 | 6,137 | 6,883 | 5,905 |
| Sprache zurücksetzen | 5000 | 5,260 | 5,470 | 4,389 |
| Stufe | 3000 | 9,819 | 8,679 | 6,455 |
| Stufe zurücksetzen | 5000 | 5,585 | 5,730 | 4,325 |
| Mit Gehaltsangabe | 4000 | 7,055 | 8,148 | 6,920 |
| Mit Gehaltsangabe zurücksetzen | 5000 | 4,109 | 5,342 | 3,977 |
| Mindestgehalt EUR | 4000 | 12,997 | 15,455 | 13,219 |
| Fehlende Angaben ausblenden | 2000 | 12,714 | 15,035 | 13,410 |
| Mindestgehalt CHF | 1000 | 13,520 | 14,361 | 13,442 |
| Gehalt zurücksetzen | 5000 | 5,675 | 6,702 | 4,811 |
| Letzter Lauf | 2500 | 4,668 | 5,107 | 3,710 |
| Nur neu im Lauf | 500 | 3,652 | 3,961 | 2,878 |
| Alle Läufe | 5000 | 4,597 | 5,093 | 3,811 |
| Umkreis Berlin 25 km | 2500 | 16,203 | 15,708 | 14,300 |
| Umkreis Berlin 25 km zurücksetzen | 5000 | 20,120 | 15,859 | 14,186 |

## Wiederholen

Auf dem Referenzrechner ohne weitere Builds nacheinander dreimal ausführen.

```sh
CARGO_BUILD_JOBS=3 RUST_TEST_THREADS=1 nice -n 10 cargo test --release --locked ui::load::saved::saved_results_5000 -- --ignored --nocapture --test-threads=1
```

Die [Linux-Plattformprüfung](../.github/workflows/desktop-platform.yml)
führt dieselbe Messreihe als zusätzlichen Test im optimierten Build aus.
Für den direkten Zeitvergleich zählt der oben beschriebene Referenzrechner.
