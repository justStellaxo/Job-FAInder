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
    r"|\bAmt für\b|\bKammer für\b|kasse\b|verwaltung|ministerium|präsidium|anstalt|versicherung|bibliothek"
    r"|direktion|zentrale\b|gesellschaft|schule\b|universität|krankenhaus|werke?\b.*\d",
    re.IGNORECASE,
)
GERMAN_RECIPIENT = re.compile(
    r"\b(?:GbR|AöR|OHG|Magistrat|Rathaus|Landrat|Bürgermeister|Bezirksregierung|"
    r"Landtag|Berufsgenossenschaft|Studentenwerk|Zeitung|Polizeiinspektion|Polizeipräsident|"
    r"Bundeswehr|Stiftung|Staatsanwaltschaft|Berufsförderungswerk|Verlagshaus|KdöR|"
    r"ADAC|Allianz|Amazon|BARMER|BASF|BMW|Bosch|DaimlerChrysler|HUK|HUK24|IKEA|"
    r"Lufthansa|Siemens|Telekom|Volkswagen)\b|^Landkreis "
    r"|amt\b|gericht|kammer\b|bank\b",
    re.IGNORECASE,
)
GERMAN_TOWNS = {"Freiamt", "Freigericht", "Linsengericht", "Hohenkammer", "Maikammer", "Amt Neuhaus"}
SWISS_RECIPIENT = re.compile(
    r"\b(?!Holderbank\b|Hindelbank\b)\w+bank\b|\b(?:Ifolor|Ringier|Swisscom|UBS|PostFinance|Helsana)\b",
    re.IGNORECASE,
)


def state(name: str) -> str:
    return STATES.get(name, name.removeprefix("Kanton "))


def place_name(country: str, raw: str, region: str) -> str | None:
    """Keep geographic qualifiers and reject organisational recipients.

    >>> [place_name("CH", town + " AG", "Aargau") for town in ("Wohlen", "Reinach", "Buchs")]
    ['Wohlen AG', 'Reinach AG', 'Buchs AG']
    >>> place_name("CH", "Wohlen AG 1", "Aargau")
    'Wohlen AG'
    >>> place_name("CH", "Musterbank AG", "Aargau") is None
    True
    >>> place_name("CH", "Muster AG", "Zürich") is None
    True
    >>> place_name("CH", "Zofingen Ringier AG", "Aargau") is None
    True
    >>> place_name("CH", "Holderbank AG", "Aargau")
    'Holderbank AG'
    >>> [place_name("DE", name, "") for name in ("Freiamt", "Freigericht", "Linsengericht", "Amt Neuhaus")]
    ['Freiamt', 'Freigericht', 'Linsengericht', 'Amt Neuhaus']
    >>> place_name("AT", "Kammer", "Oberösterreich")
    'Kammer'
    >>> place_name("AT", "Sehr langer Ortsname an der Beispielstraße", "")
    'Sehr langer Ortsname an der Beispielstraße'
    >>> [place_name("DE", name, "") for name in ("Muster AG", "Finanzamt", "Amtsgericht", "Handelskammer", "Magistrat der Stadt Beispiel")]
    [None, None, None, None, None]
    """
    name = raw.strip()
    if country in ("CH", "LI"):
        # "Aarau 1" is a post office of Aarau.
        name = re.sub(r"\s\d+$", "", name)
    if country == "DE" and name not in GERMAN_TOWNS:
        # German large-volume recipients have their own codes. Retain the
        # long district names in the form "A-B, A", "A-B, B" or "A/B".
        base, _, district = name.partition(", ")
        if GERMAN_RECIPIENT.search(name) or (
            len(name) > 38 and "/" not in name and not (district and district in base)
        ):
            return None
    # Aargau uses "Town AG". A recipient like "Zofingen Ringier AG"
    # includes both a town and a company before the legal form.
    check = name
    if country == "CH" and region == "Aargau" and name.count(" ") == 1:
        check = name.removesuffix(" AG")
    if country == "CH" and SWISS_RECIPIENT.search(check):
        return None
    if not check or ORGANISATION.search(check):
        return None
    return name


def main() -> None:
    folder = Path(sys.argv[1])
    found = defaultdict(list)
    for country in ("DE", "AT", "CH", "LI"):
        for line in (folder / f"{country}.txt").read_text("utf-8").splitlines():
            field = line.split("\t")
            code, region = field[1], state(field[3])
            name = place_name(country, field[2], region)
            if name is None:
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
