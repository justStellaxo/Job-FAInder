"""Condense the GeoNames postal code files of DE, AT, CH and LI for the radius search.

Usage: python packaging/places.py FOLDER, with DE.txt, AT.txt, CH.txt and LI.txt from
https://download.geonames.org/export/zip/ (CC BY 4.0, https://www.geonames.org).
"""

import re
import sys
import zipfile
from collections import defaultdict
from pathlib import Path

TARGET = Path(__file__).resolve().parents[1] / "native" / "data" / "places.zip"
STATES = {
    "Bavaria": "Bayern",
    "Lower Saxony": "Niedersachsen",
    "Saxony-Anhalt": "Sachsen-Anhalt",
    "Saxony": "Sachsen",
    "Thuringia": "Thüringen",
    "Mecklenburg-Western Pomerania": "Mecklenburg-Vorpommern",
    "Land Berlin": "Berlin",
    "Canton de Berne": "Bern",
    "Canton de Vaud": "Waadt",
    "Canton du Valais": "Wallis",
    "Cantone Ticino": "Tessin",
    "Ticino": "Tessin",
    "Canton de Fribourg": "Freiburg",
    "Canton de Jura": "Jura",
    "Canton de Neuchâtel": "Neuenburg",
    "Neuchâtel": "Neuenburg",
    "Canton de Genève": "Genf",
    "Genève": "Genf",
}
# Postal codes of authorities and companies are listed under their names, not under a place.
ORGANISATION = re.compile(
    r"\b(AG|SE|KG|KGaA|GmbH|mbH|eG|e\.? ?V\.?|SC|Agentur|Bank|Niederlassung|Universität|Klinikum|Verlag|"
    r"Versicherung(en)?|Deutsche[rns]?|Direktion|Postfach|Verwaltung|Ministerium|Museum|Hochschule|"
    r"Technische|Service|Center|Zentrale|Betriebsstätte|IKK|AOK|BKK|DAK|IHK|ZDF|WDR|NDR|SWR|ARD)\b"
    r"|amt\b|gericht|kasse\b|bank\b|verwaltung|ministerium|präsidium|anstalt|versicherung|bibliothek"
    r"|direktion|zentrale\b|gesellschaft|kammer\b|schule\b|universität|krankenhaus|werke?\b.*\d",
    re.IGNORECASE,
)


def state(name: str) -> str:
    return STATES.get(name, name.removeprefix("Kanton "))


def main() -> None:
    folder = Path(sys.argv[1])
    found = defaultdict(list)
    for country in ("DE", "AT", "CH", "LI"):
        for line in (folder / f"{country}.txt").read_text("utf-8").splitlines():
            field = line.split("\t")
            code, name, region = field[1], field[2].strip(), state(field[3])
            if country in ("CH", "LI"):
                # "Aarau 1" is a post office of Aarau.
                name = re.sub(r"\s\d+$", "", name)
            if ORGANISATION.search(name) or (len(name) > 38 and "/" not in name):
                continue
            found[(country, name, region)].append((float(field[9]), float(field[10]), code))
    lines = []
    for (country, name, region), rows in sorted(found.items()):
        # Villages of the same name exist several times in one state.
        while rows:
            lat, lon = rows[0][:2]
            near = [r for r in rows if abs(r[0] - lat) < 0.2 and abs(r[1] - lon) < 0.3]
            rows = [r for r in rows if r not in near]
            lat, lon = (sorted(r[i] for r in near)[len(near) // 2] for i in (0, 1))
            codes = ",".join(sorted({r[2] for r in near}))
            lines.append(f"{country}|{name}|{region}|{lat:.3f}|{lon:.3f}|{codes}")
    TARGET.parent.mkdir(exist_ok=True)
    entry = zipfile.ZipInfo("places.txt", (2026, 12, 26, 0, 0, 0))
    entry.compress_type = zipfile.ZIP_DEFLATED
    with zipfile.ZipFile(TARGET, "w") as out:
        out.writestr(entry, "\n".join(lines), compresslevel=9)
    print(len(lines), "places,", TARGET.stat().st_size, "bytes")


if __name__ == "__main__":
    main()
