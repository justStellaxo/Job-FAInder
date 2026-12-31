# JobFINDER mit Bildschirmlesern prüfen

## Paketprüfung 0.5.0 am 31.12.2026

Im [Linux-Paket aus `8a909d7`](https://github.com/justStellaxo/Job-FAInder/actions/runs/52900844829)
bestanden sowohl der [Tastaturtest mit Orca](../packaging/linux/reader.py) (alle
49 erwarteten Ansagen einschließlich zweimaliger Rückkehr zur Suche, Merken,
Rückgängig und Notizen, mit 2,5-facher Pause unter Last) als auch die
[Prüfung gesperrter Schaltflächen](../packaging/linux/availability.py) in einer
vom Netzwerk getrennten X11-Sitzung ohne Ton. Die SHA-256-Prüfsumme der
entpackten Programmdatei war
`6ad027a7c9d712b700ec079ebcfeed82a0e055115b8ece88f756d762f58ad51d`.

## Rückkehr zur Suche am 31.12.2026

Nach der ersten Offline-Demo waren die Suchfelder beim Wechsel mit Strg+1
wieder per Tastatur erreichbar. Orca behandelte die Felder unter Linux
weiterhin als entfernt. Im [Paket aus `0a982ff`](https://github.com/justStellaxo/Job-FAInder/actions/runs/52878234268)
fehlten daher die Ansagen für Rolle, Ort und Offline-Demo beim zweiten
Besuch. In der Kontrollprobe mit dem [Stand vor der Korrektur](https://github.com/justStellaxo/Job-FAInder/actions/runs/52879582686)
trat das Problem auch mit vollständig eingerichteter Sprachausgabe auf.

Die [Linux-Anbindung](../vendor/accesskit_atspi_common/NOTICE) meldet vor der
Fokusübergabe, dass ein zuvor entferntes Element wieder zum Fenster gehört.
Die Kennungen der Eingabefelder bleiben erhalten. Ein [automatischer Test](../native/linux_accessibility/return_focus.rs)
prüft zweimal das Entfernen und Wiedereinblenden desselben Feldes.
Beim erneuten Zeichnen des offenen Formulars darf keine weitere Ansage entstehen.

Im [Linux-Paket aus `0f0f9df`](https://github.com/justStellaxo/Job-FAInder/actions/runs/52882198292)
bestand der [Tastaturtest mit Orca](../packaging/linux/reader.py).
Alle 49 erwarteten Ansagen kamen in der richtigen Reihenfolge. Orca las
bei der Rückkehr zur Suche „Rolle oder Stichwörter“ und „Ort oder Region“
vor. In der Plattformauswahl folgte „Greenhouse“. Zurück im Suchformular
kündigte Orca „Offline-Demo starten“ erneut an. Der Test
öffnete den einzigen passenden Treffer, merkte ihn, nahm die Änderung mit
Strg+Z zurück und erreichte das Notizfeld.

In einer zweiten Prüfung blieben die Feldkennungen nach dem Seitenwechsel
gleich. Die eingegebene Rolle ließ sich mit der Rücktaste wieder zum
Bearbeiten öffnen. Beim Ort ließ sich die Eingabe aus dem ersten Besuch
zurücknehmen und wiederholen. Auch die [Prüfung gesperrter Schaltflächen](../packaging/linux/availability.py)
bestand.

Die X11-Sitzung lief ohne Netzwerk mit erfundenen Daten. Geprüft wurden
Tastaturfokus und die Reihenfolge der von Orca zur Ausgabe bestimmten
Texte. Der Ton war abgeschaltet. Unter Last waren die Pausen zwischen den
Eingaben 2,5-mal so lang. Die bekannte Cache-Warnung trat wieder auf.
Die entpackte Programmdatei hatte die SHA-256-Prüfsumme
`63e503a6834d77ed77e09872fa9504d91b68660eb966e115b668b1588639f88d`.

## Paketprüfung 0.4.1 am 30.12.2026

Das [Linux-Paket aus `6eaf65e`](https://github.com/justStellaxo/Job-FAInder/actions/runs/52844290456)
enthält die [Korrekturen für D-Bus](../vendor/zbus/NOTICE). Damit bestand
der [Tastaturtest mit Orca](../packaging/linux/reader.py) in einer vom
Netzwerk getrennten X11-Sitzung: Fehlerhinweis zum leeren Profilnamen,
Offline-Demo, Suche nach Rolle und Ort, Treffer, Merken, Rückgängig und
Notizen. Auch der [Test der gesperrten und verfügbaren Knöpfe](../packaging/linux/availability.py)
bestand. Die SHA-256-Prüfsumme der entpackten Programmdatei war
`2c2ecc7e695c64d963e39838659c69d82fb075f2592401d7ac2463785ada2c8b`.

Der Rechner war dabei stark ausgelastet. Mit den üblichen kurzen Pausen
zwischen den Tasten scheiterten auch Läufe mit 0.3.0 und 0.4.0, weil die
nächste Taste Orca unterbrach. Deshalb liefen die Pausen 2,5-mal so lang, mit
denselben erwarteten Ansagen. Ein Lauf mit 0.4.0 und einer von zwei
Läufen mit einem Entwicklungsstand scheiterten bei noch höherer Last auch
so. Der Ton war abgeschaltet.

## Paketprüfung 0.3.0 am 27.12.2026

### Linux

Im [Paket aus `1f89100`](https://github.com/justStellaxo/Job-FAInder/actions/runs/52174632261/job/161338671918)
bestand der [Tastaturtest mit Orca](../packaging/linux/reader.py) unter
Ubuntu 26.04.1 in einer vom Netzwerk getrennten X11-Sitzung. Nach dem
Fehlerhinweis zum leeren Profilnamen wurde ein Testprofil angelegt.
Ab dann war das Fenster 850 × 590 Bildpunkte groß.

- Die erste Offline-Demo meldete drei Treffer. Über die Rollen- und
  Ortseingabe folgten „rust“ und „berlin“. Nach dem Öffnen von
  **Suchoptionen** meldete Orca „Alle Suchwörter im Titel“ als abgewählt
  und „Zielregion erforderlich“ als ausgewählt.
- Über **Arbeitgeber hinzufügen** war die Plattformauswahl mit dem Wert
  „Greenhouse“ erreichbar. Die zweite Demo meldete einen Treffer.
- „Rust Developer“ wurde als Link angesagt. Die Prüfung öffnete ihn
  mit Enter, merkte die Stelle und nahm die Änderung mit Strg+Z zurück.
  Sie erreichte das Notizfeld und gab dort Text ein.

Geprüft wurden Fokus und Reihenfolge der zur Ausgabe bestimmten Texte.
Der Ton war abgeschaltet. Die unten genannte Cache-Warnung trat wieder
auf. Die SHA-256-Prüfsumme der entpackten Programmdatei war
`7941372d49f3f14dfd9dc364b2601e14ff78ccad0fc677c5fd1ebbd8eee47895`.

Bei der Gegenprobe an der Vorgängerausgabe `e58018c` meldete AT-SPI die
gesperrten Knöpfe fälschlich als bedienbar. Der Fehler ließ sich vor dem
Anlegen eines Profils und am Knopf für eine kostenpflichtige KI-Anfrage
nachstellen. Die [Anpassung der Linux-Anbindung](../vendor/accesskit_atspi_common/NOTICE)
übernimmt die [Korrektur von AccessKit](https://github.com/AccessKit/accesskit/commit/6ee0558b6315b3ef1594db24ce45a030ecac7cb5).
Der [neue Pakettest](../packaging/linux/availability.py) bestand auf GitHub
und vor Ort. Er prüft jeweils beide Zustände `ENABLED` und `SENSITIVE`.

| Schritt | Erwartung und Beobachtung |
| --- | --- |
| Erstes Fenster | „Suche“ verfügbar, „Treffer“, „Bewerbungen“ und „Lebenslauf“ gesperrt |
| Profil angelegt | „Treffer“ verfügbar |
| Anpassung ohne Schlüssel | Zustimmung gesperrt und leer, „Kostenpflichtig anpassen“ gesperrt |
| Klick und Abbruch | Keine Veränderung am Lebenslauf, kein Entwurf und kein Bewerbungsversuch |

Unter Wayland mit Sway ließen sich die Knöpfe des GTK-Dateidialogs über
AT-SPI bedienen und die Vorschau der erneut geöffneten Sicherung auslesen.
Der Orca-Durchlauf verwendete X11.

### Windows

Mit dem [entpackten Windows-ZIP aus `1f89100`](https://github.com/justStellaxo/Job-FAInder/actions/runs/52174632261/job/161340035270)
bestanden die Prüfung der gesperrten Seiten beim ersten Start und die
geplante Suche im minimierten Fenster. Das [direkt angelegte Testprofil](../packaging/windows/smoke.py)
verwendet die Einstellungen eines früheren Profils ohne verbindliche
Zielregion. Die Demo speicherte drei Stellen.

In der Suche erkannte UI Automation „Ort oder Region“ als Eingabefeld und
„Suchoptionen“ als Schaltfläche. Beim Öffnen wechselte der Zustand von
`Off` auf `On`. Danach war „Zielregion erforderlich“ als leeres
Kontrollkästchen erreichbar. In der Trefferliste waren Textfeld und
Statusauswahl sofort erreichbar. „Weitere Filter“ wechselte von `Off`
auf `On` und zeigte „Remote oder hybrid“ als leeres Kontrollkästchen.
Die tatsächliche Sprachausgabe mit Narrator oder NVDA bleibt offen.

## Windows UI Automation am 27.12.2026

Mit dem [Windows-ZIP 0.2.0 aus `2beacd9`](https://github.com/justStellaxo/Job-FAInder/actions/runs/52110326737/job/161133661240)
bestand der folgende Ablauf erneut. Beim ersten Start waren Treffer,
Bewerbungen und Lebenslauf gesperrt. Nach der geplanten Suche im minimierten
Fenster konnte der Test zu den Treffern wechseln und alle drei Filter
auslesen. Die drei Fensterbilder zeigen die Einrichtung, die Suche und die
Trefferliste auf der neuen weißen Oberfläche. Die Hörprobe bleibt offen.

Auf einem Windows-Testrechner von GitHub lief das Programm aus dem
[entpackten ZIP zu `12ad15e`](https://github.com/justStellaxo/Job-FAInder/actions/runs/52059626229/job/160970620316).
[Die Prüfung](../packaging/windows/open_results.ps1) liest die Windows-Angaben
im JobFINDER-Fenster aus. Die [Wiederholung mit dem ZIP von 0.1.2](https://github.com/justStellaxo/Job-FAInder/actions/runs/52062850511/job/160981034100)
bestätigte alle unten genannten Angaben. Die Bilder von Profileinrichtung,
Suche und Trefferliste wurden zusätzlich angesehen.
Die Prüfung sucht nach Namen und Rolle und prüft, ob die
Bedienung freigegeben ist. Bei Schaltern prüft sie zusätzlich die Auswahl.

| Ansicht | Windows meldete |
| --- | --- |
| Noch kein Profil | „Profilname“ als Eingabefeld, „Profil anlegen“ als Schaltfläche, „Suche“ ausgewählt. „Treffer“, „Bewerbungen“ und „Lebenslauf“ waren gesperrte Schaltflächen. |
| Geplante Suche mit Testprofil | „Suchprofil“ als Auswahl, „Ort oder Region“ als Eingabefeld, „Zielregion erforderlich“ als leeres Kontrollkästchen. „Suche“ war ausgewählt, „Treffer“ war bedienbar und abgewählt. |
| Wechsel zu den Treffern | Die Prüfung aktivierte „Treffer“. Windows meldete anschließend „Treffer“ ausgewählt und „Suche“ abgewählt. Auch der Hauptinhalt des Fensters änderte sich. |
| Filter | „Filtern nach“ als Eingabefeld, „Statusfilter“ als Auswahl und „Remote oder hybrid“ als leeres Kontrollkästchen. Alle drei waren aktiv. |

Die [Paketprüfung](../packaging/windows/acceptance.py) bricht ab, wenn eine
der erwarteten Angaben fehlt. Für eine Hörprobe mit Narrator oder NVDA
fehlt eine Windows-Sitzung mit Sprachausgabe. Die Prüfung umfasst die
genannten Stationen, keine Aussage zum Vorlesen sämtlicher Dialoge.

## Orca unter Linux

Am 27.12.2026 lief JobFINDER 0.1.1 auf Ubuntu 26.04.1 LTS (x86-64) mit
Orca 50.3, AT-SPI 2.60.4 und Speech Dispatcher 0.12.1. Die Prüfung nutzte
ein sichtbares Fenster auf einem virtuellen X11-Bildschirm (Xvfb), eigene
D-Bus-Sitzungen, Softwaregrafik und ein leeres Profil. Der Testprozess
hatte über Bubblewrap keinen Netzwerkzugriff. Alle Eingaben waren erfunden.

Der [Prüfhelfer](../packaging/linux/reader.py) kontrolliert den Tastaturfokus
über AT-SPI. Davon getrennt prüft er die Reihenfolge der von Orca zur
Sprachausgabe erzeugten Texte im Debugprotokoll (`SPEECH OUTPUT`). Speech
Dispatcher lief mit dem stummen Modul `dummy`. Die Rollen spricht Orca bei
`LANG=C.UTF-8` auf Englisch aus, die Beschriftungen der App bleiben deutsch.

## Beobachtungen

Am 27.12.2026 bestand auch das [entpackte Linux-Paket 0.2.0](https://github.com/justStellaxo/Job-FAInder/actions/runs/52110326737/job/161132550470)
den vollständigen Ablauf unter Ubuntu 26.04.1. Die Cache-Warnung trat beim
Start erneut auf. Die Fokuswechsel und die geordneten Texte der Sprachausgabe
stimmten, einschließlich Merken, Rückgängig und Notizen. Der Rechner hatte
keinen Netzzugang im Test. Es wurde kein Ton aufgezeichnet. SHA-256 der
Programmdatei
`e9fa577f966be3bf58ec3873cb74572c26b875acc2bfb8bf71504995920b4a06`.

Der Ablauf bestand am 27.12.2026 auch mit dem Programm aus dem
[entpackten Linux-Paket 0.1.2](rust-abnahme.md#012-als-entwurf) unter Ubuntu
26.04.1 mit denselben Versionen von Orca, AT-SPI und Speech Dispatcher.
Der Helfer bestätigte Fokus und Ansagen in der unten genannten Reihenfolge.
Die bekannte Cache-Warnung trat erneut auf. SHA-256 der Programmdatei
`99e8559fea63192743efc8ca8522fcbfcfaccee753e14ed9c67f5f2f874d53bf`.

Der Ablauf bestand im korrigierten Debug-Build und im optimierten
Linux-Build der Version 0.1.1. Er bestand auch mit dem Programm aus dem
[entpackten Archiv zu `4dafe85`](https://github.com/justStellaxo/Job-FAInder/actions/runs/52042807614).
Die SHA-256-Prüfsumme der entpackten Datei `JobFINDER/jobfinder` lautet
`73d686963768b505156fc8ad724fdeeb8f10919b982063efd82b24390bb0201e`.

Der Prüflauf bestand in rund 70 Sekunden. Die SHA-256-Prüfsumme der
getesteten Datei `target/debug/jobfinder` lautet
`fc994dadf4f17d424f3783a9de7718ff9b28e3de3b071ee1bbc8d3dfa1dff6a3`.

| Handlung mit der Tastatur | Auszug aus der Orca-Ausgabe |
| --- | --- |
| Fenster öffnen und mit Tab zur Suche wechseln | „JobFINDER“, „Suche“, „toggle button pressed.“ |
| „Profil anlegen“ ohne Namen mit Eingabe auslösen | „Profilname“, „entry.“, „Profil anlegen“, „button.“, „Fehler: Profilname fehlt.“ |
| Fehler schließen, Profil `test` anlegen | „Bereit“, „Suchprofil“, „combo box.“, „test.“, „Seiteninhalt“ |
| `rust` und `berlin` eingeben, mit Tab weitergehen | „Rolle oder Stichwörter“, „Ort oder Region“, „Nur Ortsname.“, „Alle Suchwörter im Titel“, „check box not checked.“ |
| „Offline-Demo starten“ auslösen | „3 Treffer · 3 neu · 0 Quellenfehler · 0 gekürzt“, „Treffer“, „toggle button pressed.“ |
| Statusfilter fokussieren und die erste Stelle öffnen | „Statusfilter“, „combo box.“, „Alle Status.“, „Rust Developer“, „link.“, „Status“, „Neu.“ |
| „Merken →“ auslösen, mit Strg+Z zurücknehmen und mit Tab zu den Notizen gehen | „Rust Developer: Merkliste“, `Zurückgenommen: Rust Developer ist wieder „Neu“`, „Notizen“, „entry.“ |

**Gegenprobe.** Beim vorherigen lokalen Release-Build der Version 0.1.1
(`914c98ab0770…`) lieferte AT-SPI einen leeren Fensternamen. Orca sagte
beim Fokuswechsel nur „frame“. Die erste Fassung des Helfers scheiterte
deshalb beim erwarteten Text „JobFINDER“. Zwischenstände zeigten zwei
weitere Probleme. Der Inhaltsbereich und die Bildlaufleiste hatten keine
Namen. Bei Auswahlfeldern fehlte der aktuelle Wert in der Ansage. AT-SPI
meldet die beiden Scrollbereiche jetzt als „panel“ und „scroll bar“ mit
dem Namen „Seiteninhalt“. Die Auswahlwerte werden unter Linux zusätzlich
als Beschreibung übermittelt. Der getrennte Name „Statusfilter“ verhindert,
dass Orca „Alle Status“ als Wiederholung des Namens „Status“ auslässt.

## Wiederholen

Unter Ubuntu umfasst die Testumgebung `orca`, `speech-dispatcher` mit
`sd_dummy`, `speech-dispatcher-espeak-ng`, `at-spi2-core`, `gir1.2-atspi-2.0`,
`python3-gi`, `python3-xlib`, `dbus-daemon`, `xvfb`, `xauth`, `xdotool` und die
Grafikbibliotheken der App. Speech Dispatcher 0.12.1 lädt eSpeak NG beim
Start als Ersatzmodul, auch bei abgeschaltetem Ton. Ohne dieses Paket
brach der Dienst in unserer Testumgebung gelegentlich mit `SIGPIPE` ab.

Beide Helfer im Projektordner mit dem Pfad zur gebauten App starten.

```sh
/usr/bin/python3 packaging/linux/reader.py target/debug/jobfinder
/usr/bin/python3 packaging/linux/availability.py target/debug/jobfinder
```

Der Pfad kann auch auf ein bereits entpacktes Linux-Programm verweisen.
Auf einem ausgelasteten Rechner verlängert `READER_PACE=2.5` die Pausen
zwischen den Tasten. Jeder Helfer startet Xvfb und D-Bus selbst, beschränkt die Eingaben auf das
fokussierte JobFINDER-Fenster und löscht Profil und Protokolle beim Beenden.
Für dieselbe Netztrennung wie im Prüflauf das Testsystem offline betreiben.
Die Ausgabe des Helfers hängt von Sprache und Orca-Version ab.

## Grenzen

Der übergeordnete AT-SPI-Knoten „application“ hat weiterhin einen leeren
Namen. Beim Abruf des AT-SPI-Caches erschien die Warnung
`Unknown object '/org/a11y/atspi/cache'`. Die Fokusereignisse und
Ansagen der Tabelle kamen trotzdem an. Beim schnellen Durchtabben fehlten
einzelne Ansagen, insbesondere bei zwei gleichzeitigen Testläufen mit nur
0,25 Sekunden zwischen Tastendrücken. Der Helfer wartet daher jeweils
0,65 Sekunden. Er prüft die genannten Stationen des Ablaufs.
Offen bleiben Hörqualität, Braille, die Bedienung durch Menschen mit
Sehbehinderung, weitere Fenster und Dialoge sowie die Ausgabe unter
Wayland, Windows und macOS.
