"""Optional code signing with installed identities. No private keys or passwords here."""

import json
import os
import re
import subprocess
import sys
from dataclasses import dataclass
from pathlib import Path

WINDOWS = "JOBFINDER_WINDOWS_CERT_SHA1"
MAC = "JOBFINDER_MACOS_CERT_SHA1"
NOTARY = "JOBFINDER_NOTARY_PROFILE"
# Apple TN3127: Developer ID intermediate CA and Developer ID Application leaf.
DEVELOPER_ID = (
    "=anchor apple generic and certificate 1[field.1.2.840.113635.100.6.2.6] "
    "and certificate leaf[field.1.2.840.113635.100.6.1.13]"
)


@dataclass(frozen=True)
class Signing:
    windows: str | None = None
    mac: str | None = None
    profile: str | None = None


def configuration() -> Signing:
    for key, platform in ((WINDOWS, "win32"), (MAC, "darwin"), (NOTARY, "darwin")):
        if key in os.environ and sys.platform != platform:
            raise ValueError(f"{key} is not valid on this platform")
    for key in (WINDOWS, MAC):
        if key in os.environ and not re.fullmatch(r"[a-fA-F0-9]{40}", os.environ[key]):
            raise ValueError(f"{key} requires a 40-digit hexadecimal certificate fingerprint")
    profile = os.getenv(NOTARY)
    if profile is not None:
        if MAC not in os.environ or not re.fullmatch(r"[A-Za-z0-9][A-Za-z0-9_.-]*", profile):
            raise ValueError(f"{NOTARY} requires {MAC} and a valid keychain profile name")
    return Signing(os.getenv(WINDOWS), os.getenv(MAC), profile)


def run(step: str, *args: str | Path) -> bytes:
    # Do not echo arguments or tool output, even on failure.
    try:
        result = subprocess.run(args, capture_output=True, stdin=subprocess.DEVNULL)
    except OSError:
        raise RuntimeError(f"{step}: cannot start {args[0]}") from None
    if result.returncode:
        raise RuntimeError(f"{step}: {args[0]} exited with code {result.returncode}")
    return result.stdout


def windows(product: Path, fingerprint: str, *, verify_only: bool = False) -> None:
    for exe in (product / "jobfinder.exe", product / "searxng" / "jobfinder-searxng.exe"):
        if exe.is_symlink() or not exe.is_file() or not exe.resolve().is_relative_to(product.resolve()):
            raise RuntimeError(f"Missing or unsafe executable: {exe.name}")
        if not verify_only:
            run(
                f"Sign {exe.name}", "signtool.exe", "sign", "/sha1", fingerprint,
                "/fd", "SHA256", "/tr", "http://timestamp.digicert.com", "/td", "SHA256", exe,
            )
        run(f"Verify {exe.name}", "signtool.exe", "verify", "/pa", "/tw", exe)


def nested_code(app: Path) -> list[Path]:
    """PyInstaller puts Mach-O files, including extensionless binaries, under Resources."""
    root = app / "Contents" / "Resources" / "searxng"
    sidecar = root / "jobfinder-searxng"
    code = []
    for path in root.rglob("*"):
        if path.is_symlink():
            if not path.resolve(strict=True).is_relative_to(root.resolve()):
                raise RuntimeError("External link in SearXNG distribution")
            continue
        if path.is_dir() and path.suffix in {".framework", ".app", ".xpc"}:
            code.append(path)
        elif path.is_file():
            with path.open("rb") as stream:
                magic = stream.read(4).hex()
            # Thin and universal 32/64-bit Mach-O in either byte order.
            if magic in {
                "feedface", "cefaedfe", "feedfacf", "cffaedfe",
                "cafebabe", "bebafeca", "cafebabf", "bfbafeca",
            }:
                code.append(path)
    if sidecar not in code:
        raise RuntimeError("Missing native SearXNG program")
    return sorted(code, key=lambda p: (-len(p.parts), p))


def sign_mac(app: Path, fingerprint: str | None) -> None:
    if fingerprint is None:
        # Keep the existing ad-hoc signature for local builds without Developer ID.
        run("Ad-hoc signing", "codesign", "--force", "--sign", "-", app)
        return
    for path in [*nested_code(app), app]:
        run(
            f"Sign {path.name}", "codesign", "--force", "--sign", fingerprint,
            "--options", "runtime", "--timestamp", path,
        )


def verify_mac(app: Path, fingerprint: str | None) -> None:
    if fingerprint is None:
        run("Verify ad-hoc signature", "codesign", "--verify", "--strict", app)
        return
    requirement = f'{DEVELOPER_ID} and certificate leaf = H"{fingerprint}"'
    for path in [*nested_code(app), app]:
        recurse = ["--deep"] if path == app else []
        run(
            f"Verify {path.name}", "codesign", "--verify", "--strict", *recurse,
            "--test-requirement", requirement, path,
        )


def mac_zip(app: Path, archive: Path) -> None:
    run("Archive application", "ditto", "-c", "-k", "--keepParent", app, archive)


def notarize(app: Path, profile: str) -> None:
    upload = app.parent / "submission.zip"
    mac_zip(app, upload)
    response = run(
        "Notarization", "xcrun", "notarytool", "submit", upload,
        "--keychain-profile", profile, "--wait", "--output-format", "json",
    )
    try:
        result = json.loads(response)
    except ValueError:
        raise RuntimeError("Unreadable notarization response") from None
    if not isinstance(result, dict) or result.get("status") != "Accepted":
        raise RuntimeError("Notarization not accepted. Check notarytool history and log.")
    run("Staple ticket", "xcrun", "stapler", "staple", app)
    run("Verify ticket", "xcrun", "stapler", "validate", app)
