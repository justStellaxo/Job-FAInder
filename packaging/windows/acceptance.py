"""Visual acceptance of the published 0.1.0 ZIP on a fresh GitHub-hosted desktop."""

import ctypes
import hashlib
import os
from pathlib import Path
import time
import urllib.request

from PIL import ImageChops, ImageGrab

import smoke

ARCHIVE = "JobFINDER-0.1.0-Windows-AMD64.zip"
URL = "https://github.com/justStellaxo/Job-FAInder/releases/download/v0.1.0/" + ARCHIVE
SHA256 = "ff056d0abc9bfecd9a4afbbb493d725d6f4a17dd9e6f3cf1ab66496c707dc041"


def inspect(handle, scheduled):
    user = ctypes.windll.user32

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
    # Open Treffer from the sidebar after the scheduled search.
    dpi = user.GetDpiForWindow(handle)
    x, y = round(80 * dpi / 96), round(209 * dpi / 96)
    for msg, buttons in [(0x0200, 0), (0x0201, 1), (0x0202, 0)]:
        if not user.PostMessageW(handle, msg, buttons, x | (y << 16)):
            raise RuntimeError("Could not click the sidebar")
        time.sleep(0.12)
    time.sleep(0.65)
    results = capture("results")
    if ImageChops.difference(initial, results).getbbox() is None:
        raise RuntimeError("Window did not change after clicking Treffer")


if __name__ == "__main__":
    if os.name != "nt" or os.environ.get("RUNNER_ENVIRONMENT") != "github-hosted":
        raise RuntimeError("Requires a clean GitHub-hosted Windows runner")
    Path("target").mkdir(exist_ok=True)
    Path("dist").mkdir()
    archive = Path("dist") / ARCHIVE
    urllib.request.urlretrieve(URL, archive)
    with archive.open("rb") as stream:
        if hashlib.file_digest(stream, "sha256").hexdigest() != SHA256:
            raise RuntimeError("Unexpected release archive")
    smoke.main(inspect)
