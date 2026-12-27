# Deutsche Berufsbezeichnungen in der lokalen Bewertung

Stand 27.12.2026. Die Tests zu [A-07](anforderungsabgleich.md#a-07-alle-berufe-und-die-deutsche-sprache-unterstützen)
verwenden erfundene Anzeigen. Die Berufsbezeichnungen helfen beim Auffinden
ähnlicher Tätigkeiten. Aus einem Treffer lässt sich keine Anerkennung eines
Abschlusses oder Berufszulassung ableiten.

| Bereich | Geprüfte Bezeichnungen und Quellen |
| --- | --- |
| Pflege | [DGKP und Gesundheits- und Krankenpflegeperson in Österreich](https://www.gesundheit.gv.at/gesundheitsleistungen/berufe/gesundheitsberufe-a-z/pflegeberufe/gesundheits-und-krankenpflegepersonen.html) |
| Handwerk | [Platten- und FliesenlegerIn in Österreich](https://bis.ams.or.at/bis/beruf-ausdruck/476), [Plattenleger/in EFZ in der Schweiz](https://www.berufsberatung.ch/de/berufe/plattenleger-in-efz) |
| Kfz | [KraftfahrzeugtechnikerIn in Österreich](https://www.berufslexikon.at/berufe/3439/) |
| Friseurgewerbe | [Coiffeur und Coiffeuse in der Schweiz](https://www.berufsberatung.ch/de/berufe/coiffeur-euse-efz) |
| Gastronomie | [Fachleute für Restaurants und Veranstaltungsgastronomie in Deutschland](https://www.bibb.de/de/153702.php), [Restaurantfachleute in der Schweiz](https://www.berufsberatung.ch/de/berufe/restaurantfachmann-frau-efz), [Kochhilfe, Berufsgruppe 29301](https://statistik.arbeitsagentur.de/DE/Statischer-Content/Grundlagen/Klassifikationen/Klassifikation-der-Berufe/KldB2010-erste-Fassung/Generische-Publikationen/Printversionen/KldB2010-ersteFassung-Printversion-Band2.pdf?__blob=publicationFile&v=11#page=515) |

Mit `cargo test --locked --offline model::` lassen sich die Fälle wiederholen.
`local_language_and_professions` und `professions_match_with_an_explanation`
prüfen Pflege, Handwerk, Verwaltung, Handel und IT mit und ohne Kenntnisse.
`title_filter_observes_profession_boundaries` prüft zusätzlich die Begründungen
und den Filter „Alle Suchwörter im Titel“. Bei der Suche nach „Koch“ zählt
„Jungkoch“ als Treffer. „Kochhilfe“ erhält für diesen Beruf null Punkte.
Freie Stichwörter wie „Pflege“ finden weiterhin „Pflegefachkraft“.

Die Wortliste ist begrenzt. Weitere Zusammensetzungen können fehlen. Die Tests
prüfen die Bewertung vorhandener Anzeigen und messen keine Live-Trefferzahlen.
