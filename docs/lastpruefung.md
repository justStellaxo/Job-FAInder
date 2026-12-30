# Trefferliste mit 5.000 gespeicherten Stellen

## Ausreißer auf GitHub am 30.12.2026

Am 30.12.2026 scheiterte die Prüfung auf GitHub zweimal an einer einzelnen
Filteränderung, mit 160 und 133 ms. Eine [Messung auf drei GitHub-Rechnern](https://github.com/justStellaxo/Job-FAInder/actions/runs/52840409087)
mit 63 Durchläufen trennte deshalb Rechnen und Speichern:

| Anteil | Median je Rechner | Höchster Wert |
| --- | ---: | ---: |
| Rechnen und Zeichnen | 1,4 bis 1,8 ms | 50,6 ms |
| Speichern des Filters | 0,8 bis 0,9 ms | 382,5 ms |

Alle fünf gescheiterten Durchläufe hatten eine lange Wartezeit beim
Speichern. Auf einem der drei Rechner kam das gar nicht vor. Die Platten
der GitHub-Rechner stocken also zeitweise.

**Der Zielwert ist unverändert.** Auf dem Referenzrechner zählt das Speichern
weiterhin mit. Auf GitHub schreibt der Test alles, wartet aber nicht mehr
auf die Platte. Neu prüft er überall, dass jede Änderung höchstens einmal
speichert.

## Nachprüfung am 28.12.2026

### Letzter Programmstand

Mit [`e1b2bc6`](https://github.com/justStellaxo/Job-FAInder/commit/e1b2bc6)
dauerte das erste Bild höchstens **28,405 ms** und eine Änderung höchstens
**12,537 ms**. Alle 162 Trefferzahlen stimmten. Das Ziel von 100 ms galt
für jeden einzelnen Schritt.

| Beginn in UTC | Erstes Bild | Langsamste Änderung | Bedienung | Kontrollen |
| --- | ---: | ---: | --- | ---: |
| 07:54:12 | 27,397 ms | 12,044 ms | Umkreis Berlin 25 km einschalten | 41 |
| 07:54:17 | 28,092 ms | 12,537 ms | Umkreis Berlin 25 km zurücksetzen | 43 |
| 07:54:22 | 28,405 ms | 11,687 ms | Umkreis Berlin 25 km zurücksetzen | 41 |

Drei getrennte Läufe auf demselben Linux-Rechner und mit derselben
Methode wie unten, jeweils ein Testthread im optimierten Build mit
niedriger Priorität. Ende um 07:54:27 UTC. Alle 125 Prozesskontrollen im
Abstand von etwa 0,1 Sekunden bestätigten, dass kein paralleler Build
lief. Die beiden vorhandenen Cargo-Prozesse blieben untätig.

In der [Linux-Paketprüfung auf GitHub](https://github.com/justStellaxo/Job-FAInder/actions/runs/52251298660/job/161582952680)
stimmten ebenfalls alle 54 Trefferzahlen. Die erste Ansicht benötigte
23,010 ms und die langsamste Änderung 13,190 ms beim Einschalten des
Umkreises Berlin mit 25 km.

### Nach dem Lebenslaufvergleich

Beim Stand [`c1e1dbe`](https://github.com/justStellaxo/Job-FAInder/commit/c1e1dbe)
lagen alle 162 Messwerte unter dem Ziel von 100 ms. Zu jedem Schritt
stimmte die angezeigte Trefferzahl. Die langsamste erste Ansicht
brauchte **29,815 ms**, die langsamste Änderung **13,440 ms**.

| Beginn in UTC | Erstes Bild | Langsamste Änderung | Bedienung | Kontrollen |
| --- | ---: | ---: | --- | ---: |
| 07:42:39 | 29,815 ms | 13,440 ms | Umkreis Berlin 25 km zurücksetzen | 40 |
| 07:42:44 | 28,478 ms | 12,648 ms | Umkreis Berlin 25 km zurücksetzen | 40 |
| 07:42:49 | 29,119 ms | 12,493 ms | Umkreis Berlin 25 km einschalten | 41 |

Drei getrennte Läufe auf demselben Linux-Rechner und mit derselben
Methode wie unten, jeweils ein Testthread im optimierten Build mit
niedriger Priorität. Ende um 07:42:54 UTC. Die 121 Prozesskontrollen im
Abstand von etwa 0,1 Sekunden zeigten bis zum Ende keinen parallelen Build.
Beide vorhandenen Cargo-Prozesse schliefen mit unveränderten CPU-Zählern.

In der [Linux-Prüfung auf GitHub](https://github.com/justStellaxo/Job-FAInder/actions/runs/52249633891/job/161577765595)
stimmten ebenfalls alle 54 Trefferzahlen. Das erste Bild benötigte
24,111 ms, die langsamste Änderung 10,317 ms beim Einschalten des
Umkreises Berlin mit 25 km.

### Vorherige Nachprüfung

Mit dem Stand [`ad9eaea`](https://github.com/justStellaxo/Job-FAInder/commit/ad9eaea)
betrug die längste Zeit für das erste Bild **31,603 ms** und für
eine Änderung **13,008 ms**. Alle 162 Trefferzahlen stimmten.
Jeder einzelne Wert blieb unter dem Ziel von 100 ms.

| Beginn in UTC | Erstes Bild | Langsamste Änderung | Bedienung | Kontrollen |
| --- | ---: | ---: | --- | ---: |
| 06:48:37 | 31,603 ms | 13,008 ms | Umkreis Berlin 25 km zurücksetzen | 43 |
| 06:48:43 | 28,262 ms | 11,844 ms | Umkreis Berlin 25 km einschalten | 41 |
| 06:48:47 | 29,052 ms | 12,076 ms | Umkreis Berlin 25 km zurücksetzen | 41 |

Auf demselben Linux-Rechner wie bei der folgenden Messung liefen drei
getrennte Durchgänge des optimierten Tests mit je einem Testthread und
niedriger Priorität. Ende war um 06:48:52 UTC. Die 125 Prozesskontrollen
im Abstand von etwa 0,1 Sekunden zeigten keinen parallelen Build.
Beide vorhandenen Cargo-Prozesse schliefen mit unveränderten CPU-Zählern.

Die [Linux-Plattformprüfung desselben Stands](https://github.com/justStellaxo/Job-FAInder/actions/runs/52242099372/job/161553678747)
ergab dieselben 54 Trefferzahlen. Das erste Bild benötigte 23,720 ms.
Mit 10,837 ms dauerte das Filtern nach Mindestgehalt in Euro am längsten.

## Messung am 28.12.2026

Alle **162 Einzelmessungen** auf dem erweiterten Linux-Rechner blieben
unter 100 ms. Der langsamste Listenaufbau dauerte **54,547 ms**.
Die längste Änderung dauerte **19,781 ms** beim Zurücksetzen des
Umkreises von 25 km um Berlin. In allen Fällen stimmte die Trefferzahl.

Der optimierte [Test](../native/ui/load/saved.rs) lief mit dem Rust-Quellstand
[`ecafbb5`](https://github.com/justStellaxo/Job-FAInder/commit/ecafbb5).
Der Rechner hat jetzt sechs Kerne mit je zwei Threads unter KVM
(AMD EPYC-Milan) und 48 GB RAM. Betriebssystem und Übersetzer waren
Ubuntu 26.04.1 LTS x86-64 und Rust 1.101.0. Das unten beschriebene
Messverfahren und die Testdaten blieben gleich. Die drei getrennten
Läufe mit niedriger Priorität und je einem Testthread begannen
um 02:30:36, 02:30:41 und 02:30:46 UTC und endeten bis 02:30:50 UTC.

Bei 41, 41 und 38 Prozesskontrollen im Abstand von etwa 0,1 Sekunden
war kein Übersetzer oder Linker aktiv. Die drei vorhandenen
Cargo-Prozesse schliefen. Prozessnummer, Startzeit und CPU-Zähler
blieben während jedes Laufs gleich.

Die [Linux-Plattformprüfung für `40c0eea`](https://github.com/justStellaxo/Job-FAInder/actions/runs/52209153387/job/161448739636)
lief mit demselben Rust-Code auf einem anderen Rechner. Sie benötigte
21,568 ms für das erste Bild und höchstens 11,512 ms für eine Änderung.
Auch dort stimmten alle 54 Trefferzahlen.

<details>
<summary>Einzelwerte vom 28.12. in Millisekunden</summary>

| Bedienung | Treffer | Lauf 1 | Lauf 2 | Lauf 3 | Linux auf GitHub |
| --- | ---: | ---: | ---: | ---: | ---: |
| Erstes Bild | 5000 | 54,547 | 38,437 | 28,131 | 21,568 |
| Zweite Seite | 5000 | 0,993 | 0,613 | 0,606 | 0,574 |
| Zweite Seite zurücksetzen | 5000 | 0,696 | 0,373 | 0,381 | 0,400 |
| Letzte Seite | 5000 | 0,871 | 0,713 | 0,463 | 0,523 |
| Letzte Seite zurücksetzen | 5000 | 0,750 | 0,754 | 0,368 | 0,400 |
| Text am Ende der Anzeige | 1000 | 11,745 | 8,480 | 8,013 | 8,607 |
| Text am Ende der Anzeige zurücksetzen | 5000 | 4,793 | 3,359 | 2,819 | 3,010 |
| Text und Ort mit Umlaut | 250 | 8,829 | 8,465 | 8,272 | 8,628 |
| Text und Ort mit Umlaut zurücksetzen | 5000 | 3,177 | 3,114 | 2,977 | 2,946 |
| Text ohne Treffer | 0 | 6,467 | 6,203 | 5,972 | 5,836 |
| Text ohne Treffer zurücksetzen | 5000 | 3,018 | 3,063 | 2,911 | 2,780 |
| Status | 1000 | 1,868 | 2,023 | 1,686 | 2,392 |
| Status zurücksetzen | 5000 | 2,776 | 2,661 | 2,416 | 2,747 |
| Ignorierte ausblenden | 4500 | 2,519 | 2,643 | 2,166 | 2,711 |
| Ignorierte ausblenden zurücksetzen | 5000 | 2,428 | 2,559 | 2,097 | 2,858 |
| Passung ab 70 % | 1000 | 1,699 | 1,518 | 1,237 | 2,451 |
| Passung ab 70 % zurücksetzen | 5000 | 2,285 | 2,376 | 1,971 | 2,760 |
| Remote oder hybrid | 2500 | 2,212 | 1,766 | 1,609 | 2,590 |
| Remote oder hybrid zurücksetzen | 5000 | 2,390 | 2,441 | 2,152 | 2,656 |
| Nur als remote eingestuft | 1250 | 1,702 | 1,519 | 1,513 | 2,365 |
| Nur als remote eingestuft zurücksetzen | 5000 | 2,324 | 2,277 | 2,300 | 2,882 |
| Nur aktive Stellen | 3750 | 3,153 | 3,174 | 3,122 | 3,741 |
| Nur aktive Stellen zurücksetzen | 5000 | 2,153 | 2,187 | 2,194 | 2,724 |
| Neueste zuerst | 5000 | 3,470 | 3,369 | 3,391 | 3,843 |
| Neueste zuerst zurücksetzen | 5000 | 2,272 | 2,437 | 2,526 | 3,058 |
| Titel A–Z | 5000 | 2,961 | 3,141 | 2,962 | 3,495 |
| Titel A–Z zurücksetzen | 5000 | 2,262 | 2,285 | 2,195 | 2,890 |
| Firma A–Z | 5000 | 3,559 | 3,611 | 3,459 | 3,863 |
| Firma A–Z zurücksetzen | 5000 | 2,630 | 2,273 | 2,108 | 2,769 |
| Quelle | 2500 | 1,596 | 1,699 | 1,515 | 2,484 |
| Quelle zurücksetzen | 5000 | 2,072 | 2,078 | 2,052 | 2,779 |
| Letzte 7 Tage | 2000 | 2,868 | 3,075 | 2,694 | 3,395 |
| Letzte 7 Tage zurücksetzen | 5000 | 2,221 | 2,453 | 2,309 | 2,841 |
| Veröffentlicht seit | 3000 | 3,443 | 3,462 | 3,534 | 4,035 |
| Veröffentlicht seit zurücksetzen | 5000 | 2,161 | 2,657 | 2,544 | 2,734 |
| Arbeitszeit | 3000 | 8,735 | 10,580 | 8,028 | 10,698 |
| Arbeitszeit zurücksetzen | 5000 | 3,024 | 4,027 | 2,976 | 3,056 |
| Vertrag | 4000 | 8,485 | 12,477 | 8,186 | 7,715 |
| Vertrag zurücksetzen | 5000 | 2,743 | 3,962 | 2,638 | 2,823 |
| Sprache | 2000 | 4,158 | 5,485 | 3,677 | 4,289 |
| Sprache zurücksetzen | 5000 | 2,806 | 3,691 | 2,466 | 2,809 |
| Stufe | 3000 | 5,351 | 7,638 | 4,379 | 4,505 |
| Stufe zurücksetzen | 5000 | 2,728 | 3,469 | 2,142 | 2,833 |
| Mit Gehaltsangabe | 4000 | 5,200 | 7,334 | 4,926 | 5,379 |
| Mit Gehaltsangabe zurücksetzen | 5000 | 2,653 | 3,681 | 2,278 | 2,682 |
| Mindestgehalt EUR | 4000 | 12,643 | 19,150 | 11,542 | 9,985 |
| Fehlende Angaben ausblenden | 2000 | 12,060 | 18,526 | 11,735 | 9,615 |
| Mindestgehalt CHF | 1000 | 12,413 | 18,788 | 11,968 | 9,608 |
| Gehalt zurücksetzen | 5000 | 4,210 | 4,533 | 3,162 | 2,929 |
| Letzter Lauf | 2500 | 2,764 | 3,252 | 2,205 | 1,929 |
| Nur neu im Lauf | 500 | 1,978 | 2,301 | 1,691 | 1,688 |
| Alle Läufe | 5000 | 2,509 | 3,043 | 2,023 | 1,405 |
| Umkreis Berlin 25 km | 2500 | 12,905 | 19,238 | 12,723 | 11,337 |
| Umkreis Berlin 25 km zurücksetzen | 5000 | 14,041 | 19,781 | 12,488 | 11,512 |

</details>

## Messung am 27.12.2026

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
Für den direkten Zeitvergleich zählt die jeweils angegebene Rechnerausstattung.
