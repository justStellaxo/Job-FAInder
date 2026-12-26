"""Assemble an already built native executable and the local search distribution."""

import hashlib
import json
import platform
import plistlib
import re
import shutil
import struct
import subprocess
import sys
import tarfile
import tempfile
import tomllib
import zipfile
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
ICONS = ROOT / "packaging" / "windows"
VERSION = tomllib.loads((ROOT / "Cargo.toml").read_text("utf-8"))["package"]["version"]
DIST = ROOT / "dist"
WINDOWS = sys.platform == "win32"
MAC = sys.platform == "darwin"
EXE = "jobfinder.exe" if WINDOWS else "jobfinder"
LICENSE = re.compile(r"(licen[cs]e|copying|copyright|notice|unlicense|ofl|ufl)", re.IGNORECASE)


def rust(*args: str) -> str:
    return subprocess.run(
        args, cwd=ROOT, check=True, stdout=subprocess.PIPE, encoding="utf-8"
    ).stdout


def rust_licenses(target: Path) -> None:
    """Write the notices of all crates linked into the native executable."""
    host = re.search(r"^host: (\S+)$", rust("rustc", "-vV"), re.MULTILINE).group(1)
    data = json.loads(
        rust("cargo", "metadata", "--format-version=1", "--locked", "--filter-platform", host)
    )
    nodes = {node["id"]: node["deps"] for node in data["resolve"]["nodes"]}
    linked, todo = set(), [data["resolve"]["root"]]
    while todo:
        if (crate := todo.pop()) not in linked:
            linked.add(crate)
            todo += [
                dep["pkg"]
                for dep in nodes[crate]
                if any(kind["kind"] is None for kind in dep["dep_kinds"])
            ]
    texts, index = {}, []
    for crate in sorted(data["packages"], key=lambda item: (item["name"], item["version"])):
        if crate["id"] not in linked or crate["source"] is None:
            continue
        name = f"{crate['name']} {crate['version']}"
        files = [
            item
            for item in sorted(Path(crate["manifest_path"]).parent.rglob("*"))
            if item.is_file()
            and LICENSE.match(item.name)
            and item.suffix.lower() not in {".rs", ".toml", ".json"}
        ]
        for item in files:
            text = "\n".join(item.read_text("utf-8", "replace").strip().splitlines())
            texts.setdefault(text, []).append(name)
        index.append(
            f"{name}: {crate['license']}, https://crates.io/crates/{crate['name']}/"
            f"{crate['version']}{'' if files else ' (no license file in the package)'}"
        )
    if not index:
        raise RuntimeError("No Rust dependencies found")
    parts = ["Rust crates in JobFINDER\n\n" + "\n".join(index)]
    parts += [", ".join(dict.fromkeys(names)) + "\n\n" + text for text, names in texts.items()]
    target.mkdir()
    (target / "rust-crates.txt").write_text(
        ("\n\n" + "=" * 78 + "\n\n").join(parts) + "\n", encoding="utf-8"
    )
    std = Path(rust("rustc", "--print", "sysroot").strip()) / "share" / "doc" / "rust"
    shutil.copy2(std / "COPYRIGHT-library.html", target / "rust-standard-library.html")


def icns(png: bytes) -> bytes:
    """Apple's icon container around the 256 pixel image."""
    return struct.pack(">4sI4sI", b"icns", len(png) + 16, b"ic08", len(png) + 8) + png


def check_resources(exe: Path) -> None:
    """The build only warns when icon and version information could not be embedded."""
    content = exe.read_bytes()
    for text in ("ProductName", VERSION):
        if text.encode("utf-16-le") not in content:
            raise RuntimeError(f"{exe.name} has no Windows resources: {text} is missing")


def assemble(stage: Path) -> Path:
    product = stage / ("JobFINDER.app" if MAC else "JobFINDER")
    folder = product / "Contents" / "MacOS" if MAC else product
    folder.mkdir(parents=True)
    # Only code belongs in Contents/MacOS, otherwise the bundle cannot be signed.
    data = product / "Contents" / "Resources" if MAC else product
    if MAC:
        data.mkdir()
        (folder / "searxng").symlink_to("../Resources/searxng")
        with (folder.parent / "Info.plist").open("wb") as stream:
            plistlib.dump(
                {
                    "CFBundleName": "JobFINDER",
                    "CFBundleExecutable": EXE,
                    "CFBundleIdentifier": "dev.jobfainder.desktop",
                    "CFBundlePackageType": "APPL",
                    "CFBundleIconFile": "jobfinder.icns",
                    "CFBundleVersion": VERSION,
                    "CFBundleShortVersionString": VERSION,
                    "NSHighResolutionCapable": True,
                },
                stream,
            )
    shutil.copy2(ROOT / "target" / "release" / EXE, folder / EXE)
    shutil.copytree(DIST / "searxng", data / "searxng", symlinks=True)
    shutil.copy2(ROOT / "docs" / "rust-desktop.md", data / "README.md")
    shutil.copy2(ROOT / "docs" / "rust-browser.md", data / "rust-browser.md")
    shutil.copy2(ROOT / "LICENSE", data / "LICENSE")
    rust_licenses(data / "licenses")
    shutil.copy2(ROOT / "packaging" / "geonames.txt", data / "licenses" / "geonames.txt")
    if MAC:
        (data / "jobfinder.icns").write_bytes(icns((ICONS / "jobfinder.png").read_bytes()))
    elif WINDOWS:
        check_resources(folder / EXE)
        shutil.copy2(ICONS / "jobfinder.ico", data / "jobfinder.ico")
    else:
        shutil.copy2(ICONS / "jobfinder.png", data / "jobfinder.png")
    if MAC:
        # Ad hoc, without an identity: macOS reports a downloaded app with an
        # incomplete signature as damaged and offers no way to open it.
        subprocess.run(["codesign", "--force", "--sign", "-", str(product)], check=True)
    if not WINDOWS:
        check_search(folder / EXE, stage)
    if MAC:
        subprocess.run(["codesign", "--verify", "--strict", str(product)], check=True)
    return product


def check_search(executable: Path, cwd: Path) -> None:
    # Start outside the program directory so paths must resolve relative to the executable.
    subprocess.run([str(executable), "--check-searxng"], cwd=cwd, check=True, timeout=90)


def check_windows_zip(archive: Path) -> None:
    """Test the actual distribution after extracting it to a new location."""
    with tempfile.TemporaryDirectory(prefix="jobfinder test ") as folder:
        with zipfile.ZipFile(archive) as package:
            package.extractall(folder)
        product = Path(folder) / "JobFINDER"
        for name in ("README.md", "rust-browser.md", "LICENSE", "licenses/rust-crates.txt"):
            if not (product / name).is_file():
                raise RuntimeError(f"{archive.name}: missing {name}")
        check_search(product / EXE, Path(folder))


def anonymous(info: tarfile.TarInfo) -> tarfile.TarInfo:
    info.uid = info.gid = 0
    info.uname = info.gname = ""
    return info


def main():
    stem = f"JobFINDER-{VERSION}-{platform.system()}-{platform.machine()}"
    archive = DIST / (stem + (".zip" if WINDOWS else ".tar.gz"))
    with tempfile.TemporaryDirectory(prefix="jobfinder build ") as stage:
        product = assemble(Path(stage))
        if WINDOWS:
            with zipfile.ZipFile(archive, "w", compression=zipfile.ZIP_DEFLATED) as out:
                for item in sorted(product.rglob("*")):
                    out.write(item, item.relative_to(stage))
        else:
            with tarfile.open(archive, "w:gz") as out:
                out.add(product, arcname=product.name, filter=anonymous)
    if WINDOWS:
        check_windows_zip(archive)
    with archive.open("rb") as stream:
        checksum = hashlib.file_digest(stream, "sha256").hexdigest()
    archive.with_name(archive.name + ".sha256").write_text(
        f"{checksum}  {archive.name}\n", encoding="ascii", newline="\n"
    )
    print(archive)


if __name__ == "__main__":
    main()
