"""Check both local Linux backports in addition to the complete cargo audit.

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
REVIEWED = {
    "zbus": "7901dceb0f08075cce283b6df0f1075f9b0313db380a8d889729d944123d505f",
    "accesskit_atspi_common": "cf82405e8c912bd78f269bde5ddea457c20a052c6c2f8ded5a72828f59619160",
}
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
"""


def check_source() -> None:
    lock = tomllib.loads((ROOT / "Cargo.lock").read_text("utf-8"))
    versions = {p["name"]: p["version"] for p in tomllib.loads(BASE)["package"]}
    local = {p["name"] for p in lock["package"] if "source" not in p and p["name"] != "jobfinder"}
    if local != set(REVIEWED) or local != set(versions):
        raise RuntimeError(f"Review all local dependencies: {local}")
    for name in sorted(local):
        copies = [(p["version"], p.get("source")) for p in lock["package"] if p["name"] == name]
        if copies != [(versions[name] + "+jobfinder.1", None)]:
            raise RuntimeError(f"Reassess the Linux backport. Locked {name} versions: {copies}")
        package = ROOT / "vendor" / name
        digest = hashlib.sha256()
        for path in sorted(p for p in package.rglob("*") if p.is_file()):
            digest.update(path.relative_to(package).as_posix().encode() + b"\0")
            digest.update(hashlib.sha256(path.read_bytes()).digest())
        if digest.hexdigest() != REVIEWED[name]:
            raise RuntimeError(f"The reviewed {name} source changed. Check the registry diff.")


def check_report(code: int, report: dict, diagnostics: str = "") -> None:
    # cargo-audit can log an index error and still return a vulnerability report.
    if "error:" in diagnostics.lower() or report["warnings"].get("yanked"):
        raise RuntimeError("The registry must confirm that the original crates are still available.")
    findings = report["vulnerabilities"]
    entries = [
        (v["package"]["name"], v["package"]["version"], v["advisory"]["id"])
        for v in findings["list"]
    ]
    if report["warnings"]:
        print("Additional upstream warnings:", report["warnings"])
    if code != 1 or findings["count"] != 1 or entries != [("zbus", "4.4.0", "RUSTSEC-2026-0724")]:
        raise RuntimeError(f"Reassess the Linux backports. Upstream findings: {entries}")
    print("Upstream zbus 4.4.0 has RUSTSEC-2026-0724. Verified both reviewed backports.")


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
