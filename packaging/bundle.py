"""Assemble an already built native executable and the local search distribution."""

import hashlib
import json
import os
import platform
import plistlib
import posixpath
import re
import shutil
import struct
import subprocess
import sys
import tarfile
import tempfile
import tomllib
import zipfile
from functools import partial
from pathlib import Path

import signing

ROOT = Path(__file__).resolve().parents[1]
ICONS = ROOT / "packaging" / "windows"
FONT_LICENSE = ROOT / "native" / "documents" / "pdf" / "OFL.txt"
DEFAULT_FONT_NOTICES = ("Hack-Regular.txt", "emoji-icon-font-mit-license.txt", "OFL.txt", "UFL.txt")
PACKAGE = tomllib.loads((ROOT / "Cargo.toml").read_text("utf-8"))["package"]
VERSION = PACKAGE["version"]
GUIDES = ("rust-desktop.md", "rust-browser.md", "adzuna.md", "feeds.md", "arbeitgeber.md", "boards.md")
# The optional local AI service runs on Linux only. Its own five modules are
# included as source. Runtime and model weights stay a separate, manual setup.
SERVICE = "tools/glimmer"
SERVICE_FILES = ("inference.py", "llamacpp.py", "prepare.py", "serve.py", "service.py")
DIST = ROOT / "dist"
WINDOWS = sys.platform == "win32"
MAC = sys.platform == "darwin"
EXE = "jobfinder.exe" if WINDOWS else "jobfinder"
LICENSE = re.compile(r"(licen[cs]e|copying|copyright|notice|unlicense|ofl|ufl)", re.IGNORECASE)


def rust(*args: str) -> str:
    return subprocess.run(
        args, cwd=ROOT, check=True, stdout=subprocess.PIPE, encoding="utf-8"
    ).stdout


def revision() -> str:
    sha = os.environ.get("GITHUB_SHA", "")
    return sha if re.fullmatch(r"[a-f0-9]{40}", sha) else "master"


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
        if crate["id"] not in linked or crate["id"] == data["resolve"]["root"]:
            continue
        name = f"{crate['name']} {crate['version']}"
        root = Path(crate["manifest_path"]).parent
        files = {
            item
            for item in root.rglob("*")
            if item.is_file()
            and LICENSE.match(item.name)
            and item.suffix.lower() not in {".rs", ".toml", ".json"}
        }
        if crate["name"] == "epaint_default_fonts":
            # Hack and emoji notices start with the font name. Require the
            # complete set even if a future package moves or drops a notice.
            files.update(root / "fonts" / filename for filename in DEFAULT_FONT_NOTICES)
        for item in sorted(files):
            text = "\n".join(item.read_text("utf-8", "replace").strip().splitlines())
            texts.setdefault(text, []).append(name)
        if crate["source"] is None:
            relative = root.resolve().relative_to((ROOT / "vendor").resolve())
            if not any(item.name == "LICENSE" for item in files):
                raise RuntimeError(f"Missing local license for {name}")
            source = f"{PACKAGE['repository']}/tree/{revision()}/vendor/{relative.as_posix()}"
        else:
            source = f"https://crates.io/crates/{crate['name']}/{crate['version']}"
        index.append(
            f"{name}: {crate['license']}, {source}"
            f"{'' if files else ' (no license file in the package)'}"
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


def linux() -> bool:
    return not WINDOWS and not MAC


def guides(data: Path) -> None:
    """Keep bundled guides offline. Pin other repository links to the build revision."""
    base = f"{PACKAGE['repository']}/blob/{revision()}"
    root = ROOT.resolve()
    pages = {f"docs/{name}": "README.md" if name == "rust-desktop.md" else name for name in GUIDES}
    if linux():
        pages[f"{SERVICE}/README.md"] = f"{SERVICE}/README.md"

    def relative_link(match: re.Match, source: str, output: str) -> str:
        target = match.group(1)
        page = (root / source).parent.joinpath(target).resolve()
        if not page.is_relative_to(root) or not page.is_file():
            raise RuntimeError(f"Missing documentation: {target}")
        name = page.relative_to(root).as_posix()
        if name in pages:
            return "](" + posixpath.relpath(pages[name], posixpath.dirname(output) or ".")
        return f"]({base}/{name}"

    pattern = re.compile(r"\]\(((?:[\w.-]+/)*[\w.-]+\.md)(?=[)#])")
    for source, output in pages.items():
        text = (root / source).read_text("utf-8")
        text = pattern.sub(partial(relative_link, source=source, output=output), text)
        (data / output).parent.mkdir(parents=True, exist_ok=True)
        (data / output).write_text(text, encoding="utf-8")


def local_service(data: Path) -> None:
    """Add the readable service modules. Nothing here is started or installed."""
    folder = data / SERVICE
    folder.mkdir(parents=True, exist_ok=True)
    for name in SERVICE_FILES:
        shutil.copyfile(ROOT / SERVICE / name, folder / name)


def assemble(stage: Path, config: signing.Signing) -> Path:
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
    guides(data)
    if linux():
        local_service(data)
    shutil.copy2(ROOT / "LICENSE", data / "LICENSE")
    rust_licenses(data / "licenses")
    shutil.copy2(ROOT / "packaging" / "geonames.txt", data / "licenses" / "geonames.txt")
    shutil.copy2(FONT_LICENSE, data / "licenses" / "Carlito-OFL.txt")
    if MAC:
        (data / "jobfinder.icns").write_bytes(icns((ICONS / "jobfinder.png").read_bytes()))
    elif WINDOWS:
        check_resources(folder / EXE)
        shutil.copy2(ICONS / "jobfinder.ico", data / "jobfinder.ico")
    else:
        shutil.copy2(ICONS / "jobfinder.png", data / "jobfinder.png")
    if config.windows:
        signing.windows(product, config.windows)
    if MAC:
        signing.sign_mac(product, config.mac)
    if not WINDOWS:
        check_search(folder / EXE, stage)
    if MAC:
        signing.verify_mac(product, config.mac)
        if config.profile:
            signing.notarize(product, config.profile)
    return product


def check_search(executable: Path, cwd: Path) -> None:
    # Start outside the program directory so paths must resolve relative to the executable.
    subprocess.run([str(executable), "--check-searxng"], cwd=cwd, check=True, timeout=90)


def check_windows_zip(archive: Path, config: signing.Signing) -> None:
    """Test the actual distribution after extracting it to a new location."""
    with tempfile.TemporaryDirectory(prefix="jobfinder test ") as folder:
        with zipfile.ZipFile(archive) as package:
            package.extractall(folder)
        product = Path(folder) / "JobFINDER"
        for name in ("README.md", *GUIDES[1:], "LICENSE", "licenses/rust-crates.txt", "licenses/Carlito-OFL.txt"):
            if not (product / name).is_file():
                raise RuntimeError(f"{archive.name}: missing {name}")
        if config.windows:
            signing.windows(product, config.windows, verify_only=True)
        check_search(product / EXE, Path(folder))


def anonymous(info: tarfile.TarInfo) -> tarfile.TarInfo:
    info.uid = info.gid = 0
    info.uname = info.gname = ""
    return info


def main():
    config = signing.configuration()
    stem = f"JobFINDER-{VERSION}-{platform.system()}-{platform.machine()}"
    if config.windows or config.mac:
        stem += "-notarized" if config.profile else "-signed"
    name = stem + (".zip" if WINDOWS or config.mac else ".tar.gz")
    # Keep incomplete archives out of the release glob until all checks succeed.
    with (
        tempfile.TemporaryDirectory(prefix="jobfinder build ") as stage,
        tempfile.TemporaryDirectory(prefix="archive-", dir=DIST) as output,
    ):
        archive = Path(output) / name
        product = assemble(Path(stage), config)
        if WINDOWS:
            with zipfile.ZipFile(archive, "w", compression=zipfile.ZIP_DEFLATED) as out:
                for item in sorted(product.rglob("*")):
                    out.write(item, item.relative_to(stage))
            check_windows_zip(archive, config)
        elif config.mac:
            signing.mac_zip(product, archive)
            extracted = Path(stage) / "check"
            signing.run("Extract application", "ditto", "-x", "-k", archive, extracted)
            signing.verify_mac(extracted / product.name, config.mac)
            if config.profile:
                signing.run("Verify archived ticket", "xcrun", "stapler", "validate", extracted / product.name)
        else:
            with tarfile.open(archive, "w:gz") as out:
                out.add(product, arcname=product.name, filter=anonymous)
        with archive.open("rb") as stream:
            checksum = hashlib.file_digest(stream, "sha256").hexdigest()
        digest = archive.with_name(archive.name + ".sha256")
        digest.write_text(f"{checksum}  {archive.name}\n", encoding="ascii", newline="\n")
        archive.replace(DIST / name)
        digest.replace(DIST / digest.name)
    print(DIST / name)


if __name__ == "__main__":
    main()
