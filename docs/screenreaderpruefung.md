# JobFINDER mit Bildschirmlesern prüfen

## Windows UI Automation am 27.12.2026

Mit dem [Windows-ZIP 0.2.0 aus `416987d`](https://github.com/justStellaxo/Job-FAInder/actions/runs/52096038837/job/161087760832)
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

Am 27.12.2026 bestand auch das [entpackte Linux-Paket 0.2.0](https://github.com/justStellaxo/Job-FAInder/actions/runs/52096038837/job/161086573104)
den vollständigen Ablauf unter Ubuntu 26.04.1. Die Cache-Warnung trat beim
Start erneut auf. Die Fokuswechsel und die geordneten Texte der Sprachausgabe
stimmten, einschließlich Merken, Rückgängig und Notizen. Der Rechner hatte
keinen Netzzugang im Test. Es wurde kein Ton aufgezeichnet. SHA-256 der
Programmdatei
`2356141c73c80c6691dc7cf63227cc18592d8b7a6bcf8bfd93b5f82c7f114a5e`.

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

Für die Prüfung unter Ubuntu reichen `orca`, `speech-dispatcher` mit `sd_dummy`, `at-spi2-core`, `gir1.2-atspi-2.0`, `python3-gi`, `python3-xlib`,
`dbus-daemon`, `xvfb`, `xauth`, `xdotool` und die Grafikbibliotheken der App.

Den Helfer im Projektordner mit dem Pfad zur gebauten App starten.

```sh
/usr/bin/python3 packaging/linux/reader.py target/debug/jobfinder
```

Der Pfad kann auch auf ein bereits entpacktes Linux-Programm verweisen.
Der Helfer startet Xvfb und D-Bus selbst, beschränkt die Eingaben auf das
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
