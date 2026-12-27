"""In addition to cargo audit, check the exact base of the local Linux backport.

RustSec skips path dependencies. Check the upstream package independently,
including future advisories. A registry copy anywhere in the real dependency
tree still fails the main audit. See vendor/zbus/NOTICE for the patch scope.
"""

import hashlib
import json
import subprocess
import tomllib
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
PACKAGE = ROOT / "vendor/zbus"
REVIEWED = "7901dceb0f08075cce283b6df0f1075f9b0313db380a8d889729d944123d505f"
BASE = """version = 4

[[package]]
name = "zbus"
version = "4.4.0"
source = "registry+https://github.com/rust-lang/crates.io-index"
checksum = "bb97012beadd29e654708a0fdb4c84bc046f537aecfde2c3ee0a9e4b4d48c725"
"""


def check_source() -> None:
    lock = tomllib.loads((ROOT / "Cargo.lock").read_text("utf-8"))
    copies = [(p["version"], p.get("source")) for p in lock["package"] if p["name"] == "zbus"]
    if copies != [("4.4.0+jobfinder.1", None)]:
        raise RuntimeError(f"Reassess the Linux backport. Locked zbus versions: {copies}")
    digest = hashlib.sha256()
    for path in sorted(p for p in PACKAGE.rglob("*") if p.is_file()):
        digest.update(path.relative_to(PACKAGE).as_posix().encode() + b"\0")
        digest.update(hashlib.sha256(path.read_bytes()).digest())
    if digest.hexdigest() != REVIEWED:
        raise RuntimeError("The reviewed zbus source changed. Check the diff against the registry.")


def check_report(code: int, report: dict, diagnostics: str = "") -> None:
    # cargo-audit can log an index error and still return a vulnerability report.
    if "error:" in diagnostics.lower() or report["warnings"].get("yanked"):
        raise RuntimeError("The registry must confirm that the original crate is still available.")
    findings = report["vulnerabilities"]
    entries = [
        (v["package"]["name"], v["package"]["version"], v["advisory"]["id"])
        for v in findings["list"]
    ]
    if report["warnings"]:
        print("Additional upstream warnings:", report["warnings"])
    if code != 1 or findings["count"] != 1 or entries != [("zbus", "4.4.0", "RUSTSEC-2026-0724")]:
        raise RuntimeError(f"Reassess the zbus backport. Upstream findings: {entries}")
    print("Upstream zbus 4.4.0 has RUSTSEC-2026-0724. Verified the reviewed local backport.")


if __name__ == "__main__":
    check_source()
    # The sparse index populated by the main audit omits the local dependency.
    # Let the second audit fetch the registry information for that crate as well.
    result = subprocess.run(
        ["cargo", "audit", "--file", "-", "--json"],
        input=BASE, capture_output=True, text=True, cwd=ROOT, check=False,
    )
    if result.stderr:
        print(result.stderr, end="")
    if result.returncode not in (0, 1):
        result.check_returncode()
    check_report(result.returncode, json.loads(result.stdout), result.stderr)
