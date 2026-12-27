"""Verify the acceptance table against the Linux output of cargo test -- --list."""

from collections import Counter
from pathlib import Path
import re
import sys


DOCS = Path(__file__).resolve().parents[1] / "docs"


def expected_ids():
    # Preserve the numbering of the individual requirements, including the
    # lettered sections. Counting lines alone would miss duplicated IDs.
    for prefix, counts in [
        ("A", (5, 5, 5, 7, 5, 5, 5, 6, 6)),
        ("B", (5, 5, 6, 4, 5, 4, 5, 4, 5, 5, 3, 3)),
        ("C", (4, 3, 2, 2, 2, 4)),
    ]:
        for i, count in enumerate(counts, 1):
            letters = prefix == "C" or (prefix == "B" and i >= 7)
            for j in range(count):
                suffix = chr(ord("a") + j) if letters else f".{j + 1}"
                yield f"{prefix}-{i:02}{suffix}"
    for i in range(1, 8):
        yield f"N-{i}"
    for i in range(1, 31):
        yield f"U-{i:02}"
    for i in range(1, 12):
        for suffix in {8: "abcd", 10: "ab"}.get(i, [""]):
            yield f"S-{i:02}{suffix}"


def check(table, listing):
    tests = Counter(
        line.removesuffix(": test").split("::")[-1]
        for line in listing.splitlines() if line.endswith(": test")
    )
    if not tests:
        raise ValueError("Keine Testliste erhalten")
    pending = set(expected_ids())
    states = Counter()
    cited = set()
    for line in table.splitlines():
        if not line.startswith("| ") or line.startswith(("| Kennung ", "| --- ")):
            continue
        key, description, state, proof = line.strip("| ").split(" | ")
        if key not in pending:
            raise ValueError(f"{key} ist unbekannt oder doppelt")
        pending.remove(key)
        if not description.strip() or not proof.strip():
            raise ValueError(f"{key} braucht ein Kriterium und einen Beleg oder Grund")
        if state not in {"Erfüllt", "Mittel fehlen", "Bewusst entfallen"}:
            raise ValueError(f"{key} hat keinen gültigen Stand")
        if state == "Bewusst entfallen" and "Nutzer" not in proof:
            raise ValueError(f"{key} braucht eine Nutzerentscheidung")
        names = re.findall(r"`([^`]+)`", proof)
        for name in names:
            if tests[name] != 1:
                raise ValueError(f"{key} verweist auf {tests[name]} Tests namens {name}")
        cited.update(names)
        dated = re.search(r"\[[^]]*\d{2}\.\d{2}\.\d{4}[^]]*]\([^)]+\.md(?:#[^)]+)?\)", proof)
        if state == "Erfüllt" and not (names or dated):
            raise ValueError(f"{key} braucht einen Test oder ein datiertes Protokoll")
        for link in re.findall(r"\]\(([^)]+\.md(?:#[^)]+)?)\)", line):
            name, _, fragment = link.partition("#")
            text = (DOCS / name).read_text(encoding="utf-8")
            if fragment:
                headings = re.findall(r"^#+ (.+)$", text, re.MULTILINE)
                if fragment not in {re.sub(r"[^\w -]", "", h.lower()).replace(" ", "-") for h in headings}:
                    raise ValueError(f"{key} verweist auf einen fehlenden Abschnitt in {link}")
        states[state] += 1
    if pending:
        raise ValueError(f"Fehlende Kennungen: {', '.join(sorted(pending))}")
    return states, cited


if __name__ == "__main__":
    table = (DOCS / "abnahme-kriterien.md").read_text(encoding="utf-8")
    states, cited = check(table, sys.stdin.read())
    print(f"{states.total()} Kriterien, {len(cited)} eindeutige Testnamen")
    for state, count in states.items():
        print(f"{state}: {count}")
