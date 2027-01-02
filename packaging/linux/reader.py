"""Check keyboard navigation and Orca speech in a disposable X11 session."""

import os
import subprocess
import sys
import tempfile
import time
from contextlib import contextmanager
from pathlib import Path

from smoke import window
from Xlib import display

# A busy machine presses the next key before Orca has spoken. Longer pauses
# help there, the expected speech stays the same.
PACE = float(os.environ.get("READER_PACE", "1"))


@contextmanager
def service(*command):
    with subprocess.Popen(command, stdout=subprocess.DEVNULL) as proc:
        try:
            yield
            if proc.poll() is not None:
                raise RuntimeError(f"{command[0]} exited during the test")
        finally:
            proc.terminate()
            try:
                proc.wait(timeout=5)
            except subprocess.TimeoutExpired:
                proc.kill()


def exercise(d, exe, root):
    import gi
    gi.require_version("Atspi", "2.0")
    from gi.repository import Atspi, GLib

    def pump(seconds):
        context = GLib.MainContext.default()
        deadline = time.monotonic() + seconds * PACE
        while time.monotonic() < deadline:
            context.iteration(False)
            time.sleep(0.002)

    def focus(event):
        nonlocal active
        if event.detail1:
            active = (event.source.get_name(), event.source.get_role_name())

    def press(*keys):
        if d.get_input_focus().focus != app:
            raise RuntimeError("JobFINDER lost keyboard focus")
        subprocess.run(["xdotool", "key", *keys], check=True)
        # Give Orca time to switch accessibility trees on page shortcuts.
        pump(1.25 if keys[0].startswith("ctrl+") else 0.7)

    def reach(name, role):
        for _ in range(60):
            if active == (name, role):
                return
            press("Tab")
        raise RuntimeError(f"AT-SPI focus did not reach {name} ({role})")

    active = None
    listener = Atspi.EventListener.new(focus)
    listener.register("object:state-changed:focused")
    with window(d, exe, root) as app:
        pump(0.5)
        reach("Profil anlegen", "button")
        press("Return")
        pump(0.7)
        reach("Schließen", "button")
        press("Return")
        reach("Profilname", "entry")
        press(*"test")
        reach("Profil anlegen", "button")
        press("Return")
        pump(0.6)
        # With the import tools folded the empty form fits at 850 × 590.
        # Give Xvfb a short viewport so Orca must still announce the scroll
        # view. Restore the normal minimum once both fields are reached.
        app.configure(width=850, height=340)
        d.sync()
        pump(0.7)
        reach("Ort oder Region", "entry")
        app.configure(width=850, height=590)
        d.sync()
        pump(0.7)
        # Compare the complete demo with a real place and role input.
        reach("Offline-Demo starten", "button")
        press("Return")
        pump(1.5)
        reach("Statusfilter", "combo box")
        press("ctrl+1")
        reach("Rolle oder Stichwörter", "entry")
        press("Tab")
        reach("Ort oder Region", "entry")
        press("shift+Tab")
        reach("Rolle oder Stichwörter", "entry")
        press(*"rust")
        reach("Ort oder Region", "entry")
        press(*"berlin")
        reach("Suchoptionen", "toggle button")
        press("Return")
        reach("Alle Suchwörter im Titel", "check box")
        reach("Zielregion erforderlich", "check box")
        reach("Quellen und Importe", "toggle button")
        press("Return")
        reach("Arbeitgeber hinzufügen", "button")
        press("Return")
        # Source selection follows the primary action. Check its active
        # value, then use the page shortcut to return to the search.
        reach("Plattform", "combo box")
        press("ctrl+1")
        reach("Rolle oder Stichwörter", "entry")
        reach("Offline-Demo starten", "button")
        press("Return")
        pump(1.5)
        reach("Statusfilter", "combo box")
        reach("Rust Developer", "link")
        press("Return")
        pump(0.65)
        reach("Status", "combo box")
        reach("Merken →", "button")
        press("Return")
        pump(0.8)
        press("ctrl+z")
        pump(0.8)
        reach("Notizen", "entry")
        press(*"test")
        press("Tab")
        pump(0.6)


def session(exe):
    root = Path.cwd()
    if root != Path.home() or not root.name.startswith("jobfinder-orca-"):
        raise RuntimeError("Expected a disposable home directory")
    d = display.Display()
    if d.screen().root.query_tree().children or not os.getenv("XAUTHORITY", "").endswith("/Xauthority"):
        raise RuntimeError("Expected a fresh Xvfb display")
    (root / "modules").mkdir()
    (root / "modules/dummy.conf").touch()
    (root / "speechd.conf").write_text(
        'AddModule "dummy" "sd_dummy" "dummy.conf"\nDefaultModule "dummy"\n'
        'AudioOutputMethod "alsa"\nAudioALSADevice "null"\n'
    )
    log = root / "orca.log"
    with service("speech-dispatcher", "-s", "-C", root, "-L", root, "-t", "0"):
        time.sleep(0.5)
        with service("orca", "--debug-file", log):
            time.sleep(3 * PACE)
            exercise(d, exe, root)
    d.close()
    # Read only actual speech, never match text in Orca's accessibility tree dumps.
    speech = (line.split("SPEECH OUTPUT: ", 1)[1] for line in log.read_text().splitlines()
              if "SPEECH OUTPUT: " in line)
    for expected in (
        "JobFINDER", "Suche", "toggle button pressed.", "Profilname", "entry.",
        "Profil anlegen", "button.",
        "Fehler: Profilname fehlt.", "Schließen", "Bereit", "Suchprofil", "combo box.",
        "test.", "Seiteninhalt", "Rolle oder Stichwörter", "Ort oder Region",
        "Offline-Demo starten", "3 Treffer · 3 neu · 0 Quellenfehler · 0 gekürzt",
        # Require both visits. Shift+Tab and typing must not mask a silent return.
        "Statusfilter", "Rolle oder Stichwörter", "Ort oder Region",
        "Rolle oder Stichwörter", "Ort oder Region", "Nur Ortsname.", "Offline-Demo starten",
        "Suchoptionen", "Alle Suchwörter im Titel", "check box not checked.",
        "Zielregion erforderlich", "check box checked.", "Quellen und Importe",
        "Arbeitgeber hinzufügen", "Greenhouse.",
        "Rolle oder Stichwörter", "Ort oder Region", "Offline-Demo starten",
        "1 Treffer · 0 neu · 0 Quellenfehler · 0 gekürzt",
        "Treffer", "toggle button pressed.", "Statusfilter", "combo box.", "Alle Status.",
        "Rust Developer", "link.", "Status", "Neu.", "Rust Developer: Merkliste",
        "Zurückgenommen: Rust Developer ist wieder „Neu“", "Notizen", "entry.",
    ):
        if not any(item.startswith(repr(expected)) for item in speech):
            raise RuntimeError(f"Missing or out-of-order Orca speech: {expected}")
    print("Orca and AT-SPI: profile error, demo, result, bookmark, undo and notes passed")


if __name__ == "__main__":
    if len(sys.argv) == 3 and sys.argv[1] == "--session":
        session(Path(sys.argv[2]))
    elif len(sys.argv) == 2:
        with tempfile.TemporaryDirectory(prefix="jobfinder-orca-") as tmp:
            env = {key: os.environ[key] for key in (
                "PATH", "LD_LIBRARY_PATH", "PYTHONPATH", "GI_TYPELIB_PATH", "XDG_DATA_DIRS",
                "GSETTINGS_SCHEMA_DIR", "LIBGL_DRIVERS_PATH", "__EGL_VENDOR_LIBRARY_DIRS",
                "READER_PACE",
            ) if key in os.environ}
            env.update(HOME=tmp, XDG_RUNTIME_DIR=tmp, XDG_SESSION_TYPE="x11",
                       GSETTINGS_BACKEND="memory", LANG="C.UTF-8", LANGUAGE="de")
            command = ["xvfb-run", "-a", "dbus-run-session", "--", sys.executable,
                       Path(__file__).resolve(), "--session", Path(sys.argv[1]).resolve()]
            sys.exit(subprocess.run(command, check=False, cwd=tmp, env=env).returncode)
    else:
        sys.exit("Usage: reader.py path/to/jobfinder")
