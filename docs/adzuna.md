# Adzuna in JobFINDER

Unter „Stellen suchen“ den Abschnitt „Adzuna mit eigenem Schlüssel durchsuchen“
öffnen. App-ID und Schlüssel aus dem [Adzuna-Entwicklerportal](https://developer.adzuna.com/)
eintragen, übernehmen und die Länder auswählen. Bei der Suche erhält Adzuna die
Zugangsdaten, den jeweiligen Zieltitel und gegebenenfalls den ersten Ort. Die
Zugangsdaten liegen unter Windows in der Anmeldeinformationsverwaltung. Auf
anderen Systemen gelten sie für die laufende Sitzung.

Die [Such-API](https://developer.adzuna.com/docs/search) liefert Ausschnitte.
Die Trefferliste und die Details zeigen den gespeicherten Stand. Vor einer
Bewerbung über „Originalanzeige öffnen“ prüfen, ob die Stelle noch offen ist.

## Kennzeichnung und Bildquellen

Grundlage sind die [API-Bedingungen von Adzuna](https://developer.adzuna.com/docs/terms_of_service)
im Abschnitt „API user Obligations“, geprüft am 26.12.2026. Abweichende
Konditionen und Abruflimits des eigenen Tarifs im Adzuna-Konto prüfen.

- Das [Logo aus dem API-Portal](https://developer.adzuna.com/images/adzuna_logo.png)
  liegt unverändert in `native/data/adzuna.png`. Es erscheint mit mindestens
  128 × 34 Pixeln in der Trefferliste, in den Details und bei der gespeicherten
  Anzeige zur Bewerbung. Der Link führt zur Landesdomain der Quelle, bei
  unbekanntem Land zur britischen Seite.
- Bei einem von Adzuna als Schätzung markierten Betrag führen das
  [Markensymbol von Adzuna](https://www.adzuna.com/hire/wp-content/uploads/2025/04/Brandmark.svg)
  und „Adzuna Jobsworth“ zum [Gehaltsrechner](https://www.adzuna.co.uk/jobs/salary-predictor.html).
  Beide zeigen beim Überfahren „Salary estimate powered by Adzuna Jobsworth“.
  Adzuna verlangt ein Symbol ab 20 × 20 Pixeln. Das verwendete Zeichen ist
  Adzunas allgemeines Markensymbol. Die SVG-Datei wurde mit resvg in Originalgröße
  (42 × 45 Pixel) als `native/data/adzuna-brandmark.png` ausgegeben.

Beide Markenzeichen stammen von Adzuna und dienen ausschließlich der
Quellenkennzeichnung. Die App lädt sie aus der Programmdatei. Das Anzeigen der
Grafiken löst keine Netzwerkanfrage aus.
