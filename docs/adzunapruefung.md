# Adzuna für Deutschland prüfen

Am 27.12.2026 bestanden unter Linux alle sechs Tests in
[`sources::adzuna`](../native/sources/adzuna.rs). Der Lauf verwendete nur
Testdaten. **Die [Abnahme mit eigenem Zugang](lokale-abnahme.md) bleibt offen.**
Es gab keine Anfrage an die Such-API.

## Was die Beispiele belegen

Die [API-Übersicht](https://developer.adzuna.com/overview) beschreibt HTTPS,
`app_id`, `app_key` und die Wahl von JSON über `content-type`. Das
[Widget-Beispiel](https://developer.adzuna.com/docs/widget_example) verwendet
das Länderkürzel `de`. Die [Suchdokumentation](https://developer.adzuna.com/docs/search)
zeigt die Seitennummer im Pfad, die Parameter `what`, `where` und
`results_per_page` sowie zwei gekürzte **britische** Antworten. Eine deutsche
Musterantwort war dort nicht zu finden.

JobFINDER fragt für Deutschland `/v1/api/jobs/de/search/1` ab. Pro Land
sucht die App nach bis zu drei Titeln und fordert je Titel 50 Treffer an.
Sie übermittelt höchstens den ersten Ort und lässt `where` bei „Remote“ weg.
Welche Treffer der deutsche Dienst tatsächlich liefert und ob die hier
verwendete Gehaltsangabe in Euro pro Jahr zutrifft, bleibt zu prüfen.

## Offline nachprüfen

```sh
CARGO_INCREMENTAL=0 CARGO_PROFILE_TEST_DEBUG=0 cargo test --offline --locked -j2 sources::adzuna:: -- --test-threads=2
```

- Der Importtest übernimmt die Struktur des ersten Suchbeispiels mit
  erfundenen Daten. Ohne `count` bleibt die Gesamtzahl unbekannt. Ohne
  `contract_time` erscheint für `contract_type=permanent` nur „Unbefristet“.
  Die Stellenkennung behält ihre führenden Nullen. Der Import übernimmt den
  Ortsnamen samt Umlaut aus `location.display_name`, kennzeichnet den Text als
  Ausschnitt und zeigt die Gehaltsspanne ohne Schätzhinweis.
- Ein zweiter Test unterscheidet eine leere Trefferliste von fehlenden oder
  falsch typisierten `results` und unvollständigem JSON. Der Import meldet
  die drei Fehlerfälle als unlesbare Antwort.

## Nutzung und Speicherung

Die [API-Bedingungen](https://developer.adzuna.com/docs/terms_of_service)
erlauben die persönliche Stellensuche. Für kommerzielle Auswertungen oder
die Nutzung vollständiger Anzeigentexte verlangt Adzuna eine Lizenz. Die
konkreten Abrufgrenzen und mögliche Abweichungen bei der Kennzeichnung
stehen im jeweiligen Konto.

JobFINDER begrenzt **lokal** auf 25 Anfragen in 60 Sekunden und 250 in
24 Stunden. Diese Werte garantieren kein entsprechendes Kontingent beim
Anbieter. `feeds/adzuna-requests.json` enthält nur Zeitstempel.

Jede angezeigte Stelle braucht eine verlinkte Adzuna-Kennzeichnung. Für
Schätzungen kommen Symbol und Schriftzug mit Links zu Jobsworth und
Hinweistext hinzu. Die [Umsetzung](adzuna.md) beschreibt Maße und Linkziele.
Wer Stellen als aktuell veröffentlicht, muss sie regelmäßig aktualisieren und
geschlossene Anzeigen entfernen. JobFINDER speichert Suchhinweise im Profil.
Vor einer Bewerbung die Originalanzeige prüfen.

Bei Vertragsende verlangt Adzuna vorbehaltlich anderer Vereinbarungen die
umgehende Entfernung von Einbindungscode und Daten von Webseiten.
Der Abschnitt „Termination“ nennt keine feste Frist für private lokale
Kopien. Das Löschen der Zugangsdaten lässt gespeicherte Treffer,
Bewerbungsstände und [Sicherungen](rust-desktop.md#daten-und-wechsel) bestehen.
