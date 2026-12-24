# SPDX-License-Identifier: AGPL-3.0-or-later
"""Build a native onedir SearXNG sidecar using a private CPython 3.12 venv."""

import hashlib
import os
import shutil
import subprocess
import sys
import tarfile
import venv
from pathlib import Path
from sysconfig import get_path
from urllib.request import urlopen

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[1]
WORK = ROOT / "build" / "searxng"
DIST = ROOT / "dist" / "searxng"
COMMIT = "83df62b08fba75f8bc54de31e44a105291cbd125"
SHA256 = "c4ba14fb953c2bebf4510afe2ad4c8ef00c6287251be435799f72943f4170a18"
VERSION = "2026.12.23+" + COMMIT[:8]
ARCHIVE = WORK / f"searxng-{COMMIT}.tar.gz"
SOURCE = WORK / f"searxng-{COMMIT}"
NAME = "jobfinder-searxng"


def prepare_source() -> None:
    if not ARCHIVE.exists():
        url = f"https://codeload.github.com/searxng/searxng/tar.gz/{COMMIT}"
        with urlopen(url, timeout=90) as response:
            data = response.read()
        if hashlib.sha256(data).hexdigest() != SHA256:
            raise ValueError(f"Wrong SHA-256 for {url}")
        ARCHIVE.write_bytes(data)
    elif hashlib.sha256(ARCHIVE.read_bytes()).hexdigest() != SHA256:
        raise ValueError(f"Invalid cache: remove {ARCHIVE} before retrying")

    if SOURCE.exists():
        shutil.rmtree(SOURCE)
    with tarfile.open(ARCHIVE) as tar:
        for member in tar:
            if member.name.startswith(f"{SOURCE.name}/searx/") or member.name in {
                f"{SOURCE.name}/LICENSE",
                f"{SOURCE.name}/requirements.txt",
            }:
                tar.extract(member, WORK, filter="data")

    # Use upstream's frozen-version mechanism; never run Git in the user's cwd.
    searx = SOURCE / "searx"
    (searx / "version_frozen.py").write_text(
        f"VERSION_STRING = VERSION_TAG = {VERSION!r}\n"
        "DOCKER_TAG = VERSION_TAG.replace('+', '-')\n"
        "GIT_URL = 'https://github.com/searxng/searxng'\n"
        f"GIT_BRANCH = {COMMIT!r}\n",
        encoding="utf-8",
    )
    if sys.platform == "win32":
        # Upstream imports POSIX-only pwd just for a Valkey error message.
        path = searx / "valkeydb.py"
        text = path.read_text(encoding="utf-8")
        text = text.replace("import pwd\n", "# JobFINDER: omit POSIX account lookup on Windows.\n")
        text = text.replace("        _pw = pwd.getpwuid(os.getuid())\n", "")
        text = text.replace(
            """"[%s (%s)] can't connect valkey DB ...", _pw.pw_name, _pw.pw_uid""",
            '''"can't connect valkey DB ..."''',
        )
        if "pwd." in text or "_pw." in text or "import pwd" in text:
            raise RuntimeError("Review the Windows Valkey compatibility patch")
        path.write_text(text, encoding="utf-8")


def copy_licenses(env: Path, bundle: Path) -> None:
    target = bundle / "licenses"
    target.mkdir()
    site = env / ("Lib/site-packages" if os.name == "nt" else "lib/python3.12/site-packages")
    for metadata in site.glob("*.dist-info"):
        for item in metadata.rglob("*"):
            if item.is_file() and item.name.lower().startswith(("license", "copying", "notice")):
                dest = target / item.relative_to(site)
                dest.parent.mkdir(parents=True, exist_ok=True)
                shutil.copy2(item, dest)
    for path in (Path(sys.base_prefix) / "LICENSE.txt", Path(get_path("stdlib")) / "LICENSE.txt"):
        if path.is_file():
            shutil.copy2(path, target / "CPython.txt")
            break
    else:
        raise RuntimeError("The license of this Python installation is missing")


def build() -> None:
    if sys.version_info[:2] != (3, 12):
        raise SystemExit("Use CPython 3.12 to build the SearXNG sidecar")
    WORK.mkdir(parents=True, exist_ok=True)
    print(f"Preparing SearXNG {COMMIT}", flush=True)
    prepare_source()
    env = WORK / "venv"
    print(f"Installing locked wheels in {env}", flush=True)
    venv.create(env, clear=True, with_pip=True)
    python = env / ("Scripts/python.exe" if os.name == "nt" else "bin/python")
    subprocess.run(
        [
            python,
            "-I",
            "-m",
            "pip",
            "--isolated",
            "--disable-pip-version-check",
            "install",
            "--quiet",
            "--only-binary=:all:",
            "--require-hashes",
            "-c",
            SOURCE / "requirements.txt",
            "-c",
            HERE / "requirements.in",
            "-r",
            HERE / "requirements.lock",
        ],
        cwd=WORK,
        check=True,
    )
    searx = SOURCE / "searx"
    # SearXNG discovers answerers and loads engine .py files by filesystem path.
    # Include the package tree alongside the modules analyzed by PyInstaller.
    args = [
        python,
        "-I",
        "-m",
        "PyInstaller",
        "--log-level=WARN",
        "--noconfirm",
        "--clean",
        "--noupx",
        "--onedir",
        "--name",
        NAME,
        "--distpath",
        WORK / "out",
        "--workpath",
        WORK / "freeze",
        "--paths",
        SOURCE,
        "--add-data",
        f"{searx}:searx",
        "--add-data",
        f"{HERE / 'settings.yml'}:config",
        "--add-data",
        f"{searx / 'limiter.toml'}:config",
        "--copy-metadata",
        "curl_cffi",
        "--hidden-import",
        "searx.version_frozen",
    ]
    for folder in ("answerers", "plugins", "engines"):
        for path in sorted((searx / folder).glob("*.py")):
            if path.stem != "__init__" and (
                folder != "engines" or path.stem in {"bing", "brave", "duckduckgo"}
            ):
                args.extend(["--hidden-import", f"searx.{folder}.{path.stem}"])
    if os.name == "nt":
        args.extend(
            ["--add-binary", f"{env / 'Lib/site-packages/curl_cffi.libs/*.dll'}:curl_cffi.libs"]
        )
    print("Freezing native onedir bundle", flush=True)
    subprocess.run(
        [*args, HERE / "sidecar.py"],
        check=True,
        cwd=WORK,
        env={**os.environ, "PYINSTALLER_CONFIG_DIR": str(WORK / "pyinstaller")},
    )

    bundle = WORK / "out" / NAME
    copy_licenses(env, bundle)
    shutil.copy2(SOURCE / "LICENSE", bundle / "LICENSE-SearXNG")
    sources = bundle / "sources"
    sources.mkdir()
    shutil.copy2(ARCHIVE, sources)
    for name in (
        "build.py",
        "sidecar.py",
        "smoke.py",
        "settings.yml",
        "requirements.in",
        "requirements.lock",
        "README.md",
    ):
        shutil.copy2(HERE / name, sources)
    DIST.parent.mkdir(exist_ok=True)
    if DIST.exists():
        shutil.rmtree(DIST)
    # A Windows scanner may hold a newly built DLL open during directory
    # rename. shutil.move can fall back to copying, preserving Unix symlinks.
    shutil.move(bundle, DIST)
    print(f"Built {DIST} (SearXNG {VERSION})")


if __name__ == "__main__":
    build()
