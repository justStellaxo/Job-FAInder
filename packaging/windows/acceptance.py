"""Visual acceptance of the published or freshly built ZIP on a fresh GitHub-hosted desktop."""

import ctypes
import hashlib
import os
from pathlib import Path
import subprocess
import time
import urllib.request

from PIL import ImageChops, ImageGrab

import smoke

ARCHIVE = "JobFINDER-0.1.0-Windows-AMD64.zip"
URL = "https://github.com/justStellaxo/Job-FAInder/releases/download/v0.1.0/" + ARCHIVE
SHA256 = "ff056d0abc9bfecd9a4afbbb493d725d6f4a17dd9e6f3cf1ab66496c707dc041"


def inspect(handle, scheduled):
    user = ctypes.windll.user32
    user.ShowWindow(handle, 3)  # SW_MAXIMIZE on the small test desktop
    time.sleep(0.6)

    def capture(name):
        # The handle was checked against the process ID. Never capture the desktop.
        for _ in range(10):
            frame = ImageGrab.grab(window=handle.value).convert("RGB")
            if frame.width >= 640 and len(frame.resize((240, 150)).getcolors(36000)) > 64:
                frame.save(Path("target") / f"jobfinder-{name}.png")
                return frame
            time.sleep(0.25)
        raise RuntimeError(f"No rendered window for {name}")

    # UI Automation works on the non-interactive Windows runner. A posted
    # mouse message can lose its hover target before the click reaches egui.
    automation = [
        "powershell.exe", "-NoProfile", "-NonInteractive", "-File",
        str(Path(__file__).with_name("open_results.ps1")), "-WindowHandle", str(handle.value),
    ]
    if not scheduled:
        capture("profile")
        if os.environ.get("JOBFINDER_TEST_BUILT_ZIP") == "1":
            subprocess.run([*automation, "-ProfileSetup"], check=True, timeout=30)
        return
    initial = capture("scheduled")
    subprocess.run(automation, check=True, timeout=30)
    for _ in range(12):
        time.sleep(0.25)
        results = capture("results")
        diff = ImageChops.difference(initial, results)
        # Exclude the changed navigation state and require a new main panel.
        if diff.crop((results.width // 3, 0, results.width, results.height)).getbbox():
            print(f"Rendered Treffer, changed region {diff.getbbox()}")
            return
    raise RuntimeError("The main panel did not change after selecting Treffer")


if __name__ == "__main__":
    if os.name != "nt" or os.environ.get("RUNNER_ENVIRONMENT") != "github-hosted":
        raise RuntimeError("Requires a clean GitHub-hosted Windows runner")
    Path("target").mkdir(exist_ok=True)
    if os.environ.get("JOBFINDER_TEST_BUILT_ZIP") == "1":
        smoke.main(inspect)
        raise SystemExit
    Path("dist").mkdir()
    archive = Path("dist") / ARCHIVE
    urllib.request.urlretrieve(URL, archive)
    with archive.open("rb") as stream:
        if hashlib.file_digest(stream, "sha256").hexdigest() != SHA256:
            raise RuntimeError("Unexpected release archive")
    smoke.main(inspect)
