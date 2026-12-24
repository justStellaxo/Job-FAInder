"""Assemble an already built native executable and the local search distribution."""

import hashlib
import platform
import plistlib
import shutil
import subprocess
import sys
import tarfile
import tempfile
import zipfile
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
DIST = ROOT / "dist"
WINDOWS = sys.platform == "win32"
MAC = sys.platform == "darwin"
EXE = "jobfinder.exe" if WINDOWS else "jobfinder"


def assemble(stage: Path) -> Path:
    product = stage / ("JobFINDER.app" if MAC else "JobFINDER")
    folder = product / "Contents" / "MacOS" if MAC else product
    folder.mkdir(parents=True)
    if MAC:
        with (folder.parent / "Info.plist").open("wb") as stream:
            plistlib.dump({
                "CFBundleName": "JobFINDER",
                "CFBundleExecutable": EXE,
                "CFBundleIdentifier": "dev.jobfainder.desktop",
                "CFBundlePackageType": "APPL",
                "CFBundleVersion": "1",
                "CFBundleShortVersionString": "0.1.0",
                "NSHighResolutionCapable": True,
            }, stream)
    shutil.copy2(ROOT / "target" / "release" / EXE, folder / EXE)
    shutil.copytree(DIST / "searxng", folder / "searxng", symlinks=True)
    shutil.copy2(ROOT / "docs" / "rust-desktop.md", folder / "README.md")
    subprocess.run([str(folder / EXE), "--check-searxng"], cwd=stage, check=True, timeout=90)
    return product


def main():
    stem = f"JobFINDER-{platform.system()}-{platform.machine()}"
    archive = DIST / (stem + (".zip" if WINDOWS else ".tar.gz"))
    with tempfile.TemporaryDirectory(prefix="jobfinder build ") as stage:
        product = assemble(Path(stage))
        if WINDOWS:
            with zipfile.ZipFile(archive, "w", compression=zipfile.ZIP_DEFLATED) as out:
                for item in product.rglob("*"):
                    out.write(item, item.relative_to(stage))
        else:
            with tarfile.open(archive, "w:gz") as out:
                out.add(product, arcname=product.name)
    with archive.open("rb") as stream:
        checksum = hashlib.file_digest(stream, "sha256").hexdigest()
    archive.with_name(archive.name + ".sha256").write_text(
        f"{checksum}  {archive.name}\n", encoding="ascii"
    )
    print(archive)


if __name__ == "__main__":
    main()
