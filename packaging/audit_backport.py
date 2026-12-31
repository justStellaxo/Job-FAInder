"""Check the local Linux backports in addition to the complete cargo audit.

RustSec skips path dependencies. Check their pinned upstream packages and
all future advisories here. Any affected registry copy in the application's
dependency tree still fails the main audit. See vendor/*/NOTICE for provenance.
"""

import hashlib
import json
import subprocess
import tomllib
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
# The local version and the hash of the source of each package in vendor.
REVIEWED = {
    "accesskit_atspi_common": (
        "0.10.1+jobfinder.2",
        "3da1d9252740ca3c61b2e69e9a7ebc40ff1e5034b5931925b6f64b6332c2419f",
    ),
    "zbus": ("4.4.0+jobfinder.2", "61ace0e80aedbb1c5cc1c7a6e044ed217d7bd18c154d506c24f1d96280a3fa90"),
    "zvariant": ("4.2.0+jobfinder.1", "1cc860e32bcf677ba57e15da6f1329471e8b41118e68870255139a436b19d8c4"),
    "zvariant_derive": ("4.2.0+jobfinder.1", "316f0bcb8e1077c103d997075dc7ca958aae863c1cd90ff57f700921de88e84c"),
}
# The advisories whose fixes the NOTICE files describe.
COVERED = [
    ("zbus", "4.4.0", "RUSTSEC-2026-0724"),
    ("zbus", "4.4.0", "RUSTSEC-2026-0740"),
    ("zvariant", "4.2.0", "RUSTSEC-2026-0741"),
]
BASE = """version = 4

[[package]]
name = "accesskit_atspi_common"
version = "0.10.1"
source = "registry+https://github.com/rust-lang/crates.io-index"
checksum = "7c5dd55e6e94949498698daf4d48fb5659e824d7abec0d394089656ceaf99d4f"

[[package]]
name = "zbus"
version = "4.4.0"
source = "registry+https://github.com/rust-lang/crates.io-index"
checksum = "bb97012beadd29e654708a0fdb4c84bc046f537aecfde2c3ee0a9e4b4d48c725"

[[package]]
name = "zvariant"
version = "4.2.0"
source = "registry+https://github.com/rust-lang/crates.io-index"
checksum = "2084290ab9a1c471c38fc524945837734fbf124487e105daec2bb57fd48c81fe"

[[package]]
name = "zvariant_derive"
version = "4.2.0"
source = "registry+https://github.com/rust-lang/crates.io-index"
checksum = "73e2ba546bda683a90652bac4a279bc146adad1386f25379cf73200d2002c449"
"""


def check_source() -> None:
    lock = tomllib.loads((ROOT / "Cargo.lock").read_text("utf-8"))
    versions = {p["name"]: p["version"] for p in tomllib.loads(BASE)["package"]}
    local = {p["name"] for p in lock["package"] if "source" not in p and p["name"] != "jobfinder"}
    if local != set(REVIEWED) or local != set(versions):
        raise RuntimeError(f"Review all local dependencies: {local}")
    for name in sorted(local):
        copies = [(p["version"], p.get("source")) for p in lock["package"] if p["name"] == name]
        version, reviewed = REVIEWED[name]
        if copies != [(version, None)] or version.split("+")[0] != versions[name]:
            raise RuntimeError(f"Reassess the Linux backport. Locked {name} versions: {copies}")
        package = ROOT / "vendor" / name
        digest = hashlib.sha256()
        for path in sorted(p for p in package.rglob("*") if p.is_file()):
            digest.update(path.relative_to(package).as_posix().encode() + b"\0")
            digest.update(hashlib.sha256(path.read_bytes()).digest())
        if digest.hexdigest() != reviewed:
            raise RuntimeError(f"The reviewed {name} source changed. Check the registry diff.")


def check_report(code: int, report: dict, diagnostics: str = "") -> None:
    # cargo-audit can log an index error and still return a vulnerability report.
    if "error:" in diagnostics.lower() or report["warnings"].get("yanked"):
        raise RuntimeError("The registry must confirm that the original crates are still available.")
    findings = report["vulnerabilities"]
    entries = sorted(
        (v["package"]["name"], v["package"]["version"], v["advisory"]["id"])
        for v in findings["list"]
    )
    # Without a maintainer there is no fix to adapt. Anything else needs a decision.
    if other := set(report["warnings"]) - {"unmaintained"}:
        raise RuntimeError(f"Reassess the Linux backports. Upstream warnings: {sorted(other)}")
    if report["warnings"]:
        print("Additional upstream warnings:", report["warnings"])
    if code != 1 or findings["count"] != len(COVERED) or entries != COVERED:
        raise RuntimeError(f"Reassess the Linux backports. Upstream findings: {entries}")
    print(f"Upstream has {COVERED}. Verified all {len(REVIEWED)} reviewed backports.")


if __name__ == "__main__":
    check_source()
    # The sparse index populated by the main audit omits the local dependencies.
    # Let the second audit fetch the registry information for these crates as well.
    result = subprocess.run(
        ["cargo", "audit", "--file", "-", "--json"],
        input=BASE, capture_output=True, text=True, cwd=ROOT, check=False,
    )
    if result.stderr:
        print(result.stderr, end="")
    if result.returncode not in (0, 1):
        result.check_returncode()
    check_report(result.returncode, json.loads(result.stdout), result.stderr)
