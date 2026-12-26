"""Visual acceptance of the published 0.1.0 ZIP on a fresh GitHub-hosted desktop."""

import ctypes
import hashlib
import os
from pathlib import Path
import time
import urllib.request

from PIL import Image, ImageGrab, ImageChops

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

    if not scheduled:
        capture("profile")
        return
    initial = capture("scheduled")
    # Locate the selected blue row in the light theme, then click the next
    # row. The position of the profile selector depends on the window DPI.
    dpi = user.GetDpiForWindow(handle)
    x = round(80 * dpi / 96)

    def selected(frame, y):
        red, green, blue = frame.getpixel((x, y))
        return blue - red > 70 and green - red > 35

    active = [y for y in range(round(230 * dpi / 96)) if selected(initial, y)]
    if not active:
        raise RuntimeError("Could not locate selected Suche row")
    current = (active[0] + active[-1]) // 2
    y = current + round(39 * dpi / 96)
    for msg, buttons in [(0x0200, 0), (0x0201, 1), (0x0202, 0)]:
        if not user.PostMessageW(handle, msg, buttons, x | (y << 16)):
            raise RuntimeError("Could not click the sidebar")
        time.sleep(0.12)
    for _ in range(12):
        time.sleep(0.25)
        results = capture("results")
        if selected(results, y) and not selected(results, current):
            # Wait for the main panel as well as the sidebar to change.
            diff = ImageChops.difference(initial, results)
            if diff.crop((results.width // 3, 0, results.width, results.height)).getbbox():
                with Image.open("target/jobfinder-results.png") as saved:
                    if not selected(saved, y) or selected(saved, current):
                        raise RuntimeError("Saved screenshot does not show Treffer")
                print(f"Treffer selected at {x},{y}, changed region {diff.getbbox()}")
                return
    raise RuntimeError("Treffer did not become the selected row")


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
