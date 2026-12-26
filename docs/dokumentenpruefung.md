# Bewerbungsmappe und E-Mail prüfen

Am 26.12.2026 unter Linux mit fiktiven Daten geprüft. Der Test verwendet die Import- und
Exportfunktionen der Rust-App direkt. Der anschließende Sichttest lief in Thunderbird.

| Prüfung | Beobachtung |
| --- | --- |
| Externe Anlage | PyMuPDF 2.3 erzeugte ein zweitseitiges Musterzeugnis mit komprimierten PDF-Objekten. Die erste Seite enthält Text und einen Rahmen, die zweite ein eingebettetes Bild im Querformat. |
| Bewerbungsmappe | Alle vier Seiten bei 96 dpi angesehen. Anschreiben, Lebenslauf und beide Zeugnisseiten stehen in dieser Reihenfolge und sind pixelgleich mit den Einzeldokumenten. Der Zeugnistext ist weiterhin auslesbar. |
| Entwurf | Pythons `email`-Modul las Empfänger, mehrzeiligen codierten Betreff, Nachricht mit Umlauten und die Kennzeichnung `X-Unsent: 1` korrekt. Die einzige Anlage ist bytegleich mit der exportierten PDF-Mappe. |
| Thunderbird 162.0 | Die deutsche Linux-Version öffnete `Bewerbung.eml` im Fenster „Verfassen“. Nach dem Laden waren `team@example.org`, der vollständige Betreff, alle Textabsätze und ein Anhang `Bewerbung_Mueller.pdf` (11,3 kB) sichtbar. Getrenntes Offline-Testprofil unter Xvfb ohne SMTP-Server. Kein Versand ausgelöst. |
| Jobalarm | Aus der künstlichen mehrteiligen Mail blieben zwei Stellen mit unterschiedlichen Adressen hinter `#` erhalten. Absenderdomain und Datum stimmen. Der Abmeldelink und ein Link in einer angehängten HTML-Datei wurden ausgelassen. |

Offen bleiben Tests unter Windows mit Outlook, Thunderbird und der Windows-Mail-App
sowie der Import echter Portalnachrichten. Das Musterzeugnis enthält keine Formularfelder
oder digitalen Signaturen.

## Prüfung wiederholen

Der optionale Test benötigt Python 3 mit PyMuPDF. Die App selbst braucht PyMuPDF nicht.
Im Projektordner unter Linux mit einer eigenen Python-Umgebung ausführen.

```sh
python3 -m venv target/document-check
. target/document-check/bin/activate
python3 -m pip install PyMuPDF==2.3
JOBFINDER_KEEP_DOCUMENTS=1 cargo test --locked documents::tests::external_documents -- --ignored --exact --nocapture
```

Der [Prüfhelfer](../packaging/check_documents.py) erzeugt die Testanlage und den Jobalarm
und vergleicht nach dem Export die Dokumente. Ohne `JOBFINDER_KEEP_DOCUMENTS` löscht der Test
das temporäre Verzeichnis automatisch. Mit der Variable gibt der Test den Ordner aus.
Für die Sichtprüfung dort `Seite-1.png` bis `Seite-4.png` ansehen und `Bewerbung.eml`
im Offline-Testprofil des Mailprogramms öffnen. Empfänger, Betreff, Text und Anhang mit der
Tabelle vergleichen. Das Fenster schließen, ohne „Senden“ oder „Später senden“ auszuwählen.

Der reguläre Test `cargo test --locked mail::tests` benötigt keine Python-Umgebung.
Er prüft zusätzlich Base64, ältere Zeichensätze, doppelte Links und beschädigte Eingaben.
