# Lokale Pakete signieren

Zuerst die App und [SearXNG](../packaging/searxng/README.md) auf dem Zielsystem
[wie im README beschrieben](../README.md) bauen. Nur der letzte Schritt
`python packaging/bundle.py` verwendet die folgenden Umgebungsvariablen.
Er arbeitet auf Kopien. Die Eingaben in `target/release` und `dist/searxng`
bleiben unverändert.

Ohne diese Variablen entsteht wie bisher unter Windows ein unsigniertes ZIP,
unter macOS eine ad hoc signierte App im TAR.GZ und unter Linux ein TAR.GZ.
Die GitHub-Workflows setzen keine Signieridentität.

| Variable | Wert | Ausgabe in `dist/` |
| --- | --- | --- |
| `JOBFINDER_WINDOWS_CERT_SHA1` | Fingerabdruck des Windows-Codesignaturzertifikats | `*-signed.zip` |
| `JOBFINDER_MACOS_CERT_SHA1` | Fingerabdruck einer „Developer ID Application“-Identität | `*-signed.zip` |
| `JOBFINDER_NOTARY_PROFILE` | Zusätzlich auf macOS der Name eines gespeicherten Keychain-Profils | `*-notarized.zip` |

Ein Fingerabdruck besteht aus 40 Hexadezimalzeichen ohne Leerzeichen. SHA-1
dient hier der Auswahl des Zertifikats. Die Werte werden als öffentliche
Kennungen an die Systemwerkzeuge übergeben. Niemals Schlüssel, Passwörter,
PINs oder den Inhalt von Zertifikatsdateien eintragen. Das Skript unterdrückt
Werkzeugausgaben und meldet bei Fehlern den Arbeitsschritt und den Rückgabecode.

## Windows

[SignTool](https://learn.microsoft.com/en-us/windows/win32/seccrypto/signtool)
aus dem Windows SDK muss im Suchpfad liegen. Das Codesignaturzertifikat mit
Zugriff auf den privaten Schlüssel muss im persönlichen Zertifikatsspeicher
des aktuellen Benutzers vorhanden sein. In einer eigenen PowerShell für den
Build den Fingerabdruck einsetzen.

```powershell
$env:JOBFINDER_WINDOWS_CERT_SHA1 = "<Fingerabdruck>"
py -3.12 packaging/bundle.py
```

SignTool signiert `jobfinder.exe` und `searxng/jobfinder-searxng.exe` mit
SHA-256 und fordert für beide einen
[RFC-3161-Zeitstempel von DigiCert](https://knowledge.digicert.com/solution/troubleshooting-timestamping-problems)
an. Dafür ist Netzwerkzugriff erforderlich. Das Skript prüft beide Signaturen
und Zeitstempel vor dem Verpacken und nochmals nach dem Entpacken. Es testet
die lokale Suche aus dem entpackten ZIP. Fremde DLLs werden unverändert übernommen.

## macOS

Xcode mit den Kommandozeilenwerkzeugen und eine lokale
[Developer-ID-Identität](https://developer.apple.com/documentation/xcode/creating-distribution-signed-code-for-the-mac/)
mit privatem Schlüssel sind erforderlich. Für einen signierten Build ohne
Notarisierung den Fingerabdruck einsetzen und das Profil weglassen.

```sh
JOBFINDER_MACOS_CERT_SHA1='<Fingerabdruck>' python3.12 packaging/bundle.py
```

Das Skript signiert die nativen Programme und Bibliotheken des Suchprozesses,
umschließende Frameworks und schließlich die App mit Hardened Runtime und
Apple-Zeitstempel. Es prüft die Signaturen und den
[Zertifikatstyp](https://developer.apple.com/documentation/technotes/tn3127-inside-code-signing-requirements).
Bereits der Zeitstempel benötigt Netzwerkzugriff.

**Nur zur Notarisierung** das Profil ergänzen. Damit wird eine ZIP-Kopie der
gesamten App einschließlich SearXNG an Apple übermittelt. Ein bestehendes
[notarytool-Profil](https://developer.apple.com/documentation/security/customizing-the-notarization-workflow)
im Schlüsselbund verwenden. Der Profilname beginnt mit einem Buchstaben oder
einer Ziffer und darf zusätzlich Punkt, Bindestrich und Unterstrich enthalten.

```sh
JOBFINDER_MACOS_CERT_SHA1='<Fingerabdruck>' JOBFINDER_NOTARY_PROFILE='jobfinder' python3.12 packaging/bundle.py
```

Erst nach Apples Antwort `Accepted` fügt das Skript das Ticket der App hinzu
und validiert es. Das endgültige ZIP wird mit `ditto` neu erstellt, entpackt
und erneut auf Signaturen sowie gegebenenfalls das Ticket geprüft.

## Kontrolle

Die SHA-256-Datei gehört zum fertigen Archiv. Ungültige oder leere Variablen,
eine falsche Plattform und fehlgeschlagene Prüfungen brechen den Bau ab.
Bereits vorhandene Pakete können aus früheren Läufen stammen. Nur den bei
erfolgreichem Abschluss ausgegebenen Pfad verwenden.

`python packaging/test_signing.py` prüft die Abläufe offline mit simulierten
Werkzeugen. Für eine Freigabe bleiben ein Build mit echten Zertifikaten und
die Prüfung auf dem jeweiligen Zielsystem erforderlich.
