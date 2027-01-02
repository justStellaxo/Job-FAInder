"""Isolated foreground, shutdown, background and takeover test under Xvfb."""
import fcntl
import json
import os
from pathlib import Path
import tempfile
import time
import sys

from Xlib import display
from smoke import window, create_profile


def locked(path):
    with path.open("rb") as handle:
        try:
            fcntl.flock(handle, fcntl.LOCK_EX | fcntl.LOCK_NB)
        except BlockingIOError:
            return True
        return False


def until(predicate, seconds=10):
    deadline = time.monotonic() + seconds
    while not predicate():
        if time.monotonic() > deadline:
            raise TimeoutError("JobFINDER did not reach the expected state")
        time.sleep(0.1)


def exercise(root, exe):
    d = display.Display()
    if d.screen().root.query_tree().children or not os.getenv("XAUTHORITY", "").endswith("/Xauthority"):
        raise RuntimeError("Use a new private display with xvfb-run -a")
    data = root / "data" / "jobfainder"
    lock = data / "workspace.lock"
    file = data / "automation.json"
    with window(d, exe, root) as w:
        create_profile(d, w, False)
    assert not locked(lock)
    assert not file.exists()

    mail = root / "inbox"
    mail.mkdir()
    # The first scan is due five seconds from now, after the window has closed.
    config = {"background": True, "profiles": {"1": {"mailbox": {
        "dir": str(mail), "checked": int(time.time()) - 295}}}}
    file.write_text(json.dumps(config))
    with window(d, exe, root):
        assert locked(lock)
    until(lambda: locked(lock))
    assert not locked(data / "foreground.lock")
    (mail / "example.eml").write_text(
        "From: Beispiel <kontakt@example.org>\r\n"
        "Subject: Einladung zum Vorstellungsgespräch\r\n\r\nWir laden Sie ein."
    )

    def scanned():
        return json.loads(file.read_text())["profiles"]["1"]["mailbox"].get("messages")

    until(scanned, seconds=45)
    assert len(scanned()) == 1 and scanned()[0]["category"] == "Einladung"
    # Set the next window's preference in the synthetic workspace only.
    config = json.loads(file.read_text())
    config["background"] = False
    file.write_text(json.dumps(config))
    with window(d, exe, root):
        assert locked(lock) and locked(data / "foreground.lock")
    assert not locked(lock)
    assert len(scanned()) == 1
    print("GUI closed, background mail received once, GUI resumed and stopped cleanly")


if __name__ == "__main__":
    with tempfile.TemporaryDirectory(prefix="JobFINDER Automation ") as folder:
        exercise(Path(folder), Path(sys.argv[1]).resolve())
