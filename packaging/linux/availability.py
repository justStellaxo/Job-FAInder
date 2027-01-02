"""Verify enabled states and the paid action on a private X11 and AT-SPI session."""

from contextlib import closing
import json
import os
from pathlib import Path
import sqlite3
import subprocess
import sys
import tarfile
import tempfile
import time

from Xlib import X, XK, display
from Xlib.ext import xtest
from smoke import create_profile, window


def exercise(root, exe):
    if (root != Path.home() or not root.name.startswith("jobfinder-states-")
            or not os.getenv("XAUTHORITY", "").endswith("/Xauthority")):
        raise RuntimeError("Requires a temporary home and private Xvfb display")
    d = display.Display()
    if d.screen().root.query_tree().children:
        raise RuntimeError("Expected a fresh Xvfb display")
    subprocess.run([
        "gdbus", "call", "--session", "--dest", "org.a11y.Bus",
        "--object-path", "/org/a11y/bus", "--method", "org.freedesktop.DBus.Properties.Set",
        "org.a11y.Status", "IsEnabled", "<true>",
    ], check=True)

    import gi
    gi.require_version("Atspi", "2.0")
    from gi.repository import Atspi, GLib

    def pump(seconds):
        end = time.monotonic() + seconds
        while time.monotonic() < end:
            GLib.MainContext.default().iteration(False)
            time.sleep(0.005)

    def visit(node):
        yield node
        for i in range(node.get_child_count()):
            child = node.get_child_at_index(i)
            if child:
                yield from visit(child)

    def find(name, enabled):
        for _ in range(50):
            pump(0.1)
            for node in visit(Atspi.get_desktop(0)):
                if node.get_name() == name:
                    states = node.get_state_set()
                    for state in (Atspi.StateType.ENABLED, Atspi.StateType.SENSITIVE):
                        if states.contains(state) != enabled:
                            raise RuntimeError(f"{name}: expected {state} = {enabled}")
                    return node
        raise RuntimeError(f"Missing control: {name}")

    def click(name, enabled=True):
        node = find(name, enabled)
        rect = node.get_extents(Atspi.CoordType.SCREEN)
        x, y = rect.x + rect.width // 2, rect.y + rect.height // 2
        if not (0 <= x < 1180 and 0 <= y < 800 and d.get_input_focus().focus == app):
            raise RuntimeError(f"{name} outside the focused program window")
        xtest.fake_input(d, X.MotionNotify, x=x, y=y)
        xtest.fake_input(d, X.ButtonPress, 1)
        xtest.fake_input(d, X.ButtonRelease, 1)
        d.sync()
        pump(0.65)

    with window(d, exe, root) as app:
        find("Suche", True)
        for label in ("Treffer", "Bewerbungen", "Lebenslauf"):
            find(label, False)
        create_profile(d, app, False)
        find("Treffer", True)

    database = root / "data/jobfainder/workspace.sqlite3"
    cv = "Ich habe mit Rust Tests automatisiert."
    with closing(sqlite3.connect(database)) as db:
        profile, raw = db.execute("SELECT id, data FROM profiles WHERE name='linux'").fetchone()
        data = json.loads(raw)
        data.update(cv=cv, sources=[])
        db.execute("UPDATE profiles SET data=?", (json.dumps(data),))
        url = "https://example.invalid/job/test"
        job = dict(id="test", remote=False, title="Rust Developer", company="Beispiel", location="Berlin",
                   source="Manuell", url=url, description="Tests für Rust automatisieren.")
        db.execute("INSERT INTO entries(profile,key,data) VALUES(?,?,?)",
                   (profile, url, json.dumps(dict(job=job, status="Neu"))))
        db.commit()

    with window(d, exe, root) as app:
        ctrl, two = (d.keysym_to_keycode(k) for k in (XK.XK_Control_L, XK.XK_2))
        for kind, key in [(X.KeyPress, ctrl), (X.KeyPress, two),
                          (X.KeyRelease, two), (X.KeyRelease, ctrl)]:
            xtest.fake_input(d, kind, key)
        d.sync()
        pump(0.4)
        click("Rust Developer")
        click("Bewerbung vorbereiten")
        click("Lebenslauf mit KI anpassen")
        allow = find("Für diese Anfrage beide Texte an OpenAI senden", False)
        if allow.get_state_set().contains(Atspi.StateType.CHECKED):
            raise RuntimeError("Consent cannot be preselected")
        click("Kostenpflichtig anpassen", False)
        find("Kostenpflichtig anpassen", False)
        click("Abbrechen")

    with closing(sqlite3.connect(database)) as db:
        profile, = db.execute("SELECT data FROM profiles").fetchone()
        entry, = db.execute("SELECT data FROM entries").fetchone()
        if json.loads(profile)["cv"] != cv or json.loads(entry).get("draft"):
            raise RuntimeError("Opening the dialog changed the CV or created a draft")
        if db.execute("SELECT COUNT(*) FROM attempts").fetchone()[0]:
            raise RuntimeError("Unexpected application attempt")
    d.close()
    print("AT-SPI: disabled pages, available results and blocked paid action verified")


if __name__ == "__main__":
    if len(sys.argv) == 3 and sys.argv[1] == "--session":
        exercise(Path.cwd(), Path(sys.argv[2]))
    else:
        with tempfile.TemporaryDirectory(prefix="jobfinder-states-") as folder:
            root = Path(folder)
            if len(sys.argv) == 1:
                archive, = Path("dist").glob("JobFINDER-*-Linux-*.tar.gz")
                with tarfile.open(archive) as package:
                    package.extractall(root, filter="data")
                exe = root / "JobFINDER/jobfinder"
            else:
                exe = Path(sys.argv[1]).resolve()
            env = dict(PATH=os.environ["PATH"], HOME=folder, XDG_RUNTIME_DIR=folder,
                       LANG="C.UTF-8", LANGUAGE="de", XDG_SESSION_TYPE="x11", GSETTINGS_BACKEND="memory")
            subprocess.run(["xvfb-run", "-a", "dbus-run-session", "--", sys.executable,
                            Path(__file__).resolve(), "--session", exe],
                           env=env, cwd=root, check=True, timeout=60)
