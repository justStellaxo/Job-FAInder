"""Copy a synthetic profile from a GTK text view into the native client in Xvfb."""

from contextlib import closing
import json
import os
from pathlib import Path
import sqlite3
import sys
import tarfile
import tempfile
import time

from Xlib import X, XK, display
from Xlib.ext import xtest
from smoke import window

SAMPLE = """LinkedIn
Zur Suche
Zum Hauptinhalt
Ada Beispiel
Softwareentwicklerin bei Testfirma
Köln, Deutschland · Kontaktinfo
ada@example.invalid
Berufserfahrung
Testfirma
• Programmierung in Rust
• Tests mit SQL
Weitere Profile für dich
Andere Person
Kenntnisse
Docker"""


def exercise(root, exe):
    d = display.Display()
    if d.screen().root.query_tree().children or not os.getenv("XAUTHORITY", "").endswith("/Xauthority"):
        raise RuntimeError("Requires a fresh, private Xvfb display")

    import gi
    gi.require_version("Gtk", "3.0")
    gi.require_version("Gdk", "3.0")
    from gi.repository import Gdk, GLib, Gtk

    def pump(delay=0.25):
        context = GLib.MainContext.default()
        deadline = time.monotonic() + delay
        while time.monotonic() < deadline:
            context.iteration(False)
            time.sleep(0.002)

    def press(*keys):
        codes = [d.keysym_to_keycode(key) for key in keys]
        for code in codes:
            xtest.fake_input(d, X.KeyPress, code)
        for code in reversed(codes):
            xtest.fake_input(d, X.KeyRelease, code)
        d.sync()
        pump()

    source = Gtk.Window()
    view = Gtk.TextView()
    view.get_buffer().set_text(SAMPLE)
    source.add(view)
    source.show_all()
    view.grab_focus()
    pump()
    keyboard = d.create_resource_object("window", source.get_window().get_xid())
    keyboard.set_input_focus(X.RevertToParent, X.CurrentTime)
    d.sync()
    pump()
    press(XK.XK_Control_L, XK.XK_a)
    press(XK.XK_Control_L, XK.XK_c)
    if Gtk.Clipboard.get(Gdk.SELECTION_CLIPBOARD).wait_for_text() != SAMPLE:
        raise RuntimeError("Copy from the source window failed")
    source.hide()
    pump()
    database = root / "data/jobfainder/workspace.sqlite3"
    with window(d, exe, root) as app, closing(sqlite3.connect(database)) as db:
        pump(0.45)
        if d.get_input_focus().focus != app:
            raise RuntimeError("The test window lost focus")
        press(XK.XK_Control_L, XK.XK_1)
        press(XK.XK_Tab)
        press(XK.XK_Tab)
        press(XK.XK_Return)
        pump(0.5)
        press(XK.XK_Control_L, XK.XK_v)
        pump(1.5)
        if db.execute("SELECT COUNT(*) FROM profiles").fetchone()[0]:
            raise RuntimeError("The preview was saved without confirmation")
        press(XK.XK_Tab)  # Name
        for _ in range(3):  # Contact, role and town
            press(XK.XK_Tab)
            press(XK.XK_space)
        press(XK.XK_Tab)
        press(XK.XK_Return)
        pump(0.6)
        row = db.execute("SELECT data FROM profiles WHERE name='Ada Beispiel'").fetchone()
        if row is None:
            raise RuntimeError("No profile created from pasted text")
        data = json.loads(row[0])
        if (data["query"], data["region"], data["contact"]["email"]) != (
            "Softwareentwicklerin", "Köln", "ada@example.invalid"
        ):
            raise RuntimeError("The selected fields did not reach the profile")
        if "• Tests mit SQL" not in data["cv"] or "Docker" in data["cv"] or "Zur Suche" in data["cv"]:
            raise RuntimeError("The imported profile has lost formatting or includes suggestions")
        if data["sources"] or db.execute("SELECT COUNT(*) FROM runs").fetchone()[0]:
            raise RuntimeError("Import started an unrequested search")
    source.destroy()
    d.close()
    print("Linux clipboard and keyboard: pasted, reviewed and saved own CV, role, town and contact")


if __name__ == "__main__":
    with tempfile.TemporaryDirectory(prefix="jobfinder-clipboard-") as folder:
        root = Path(folder)
        if len(sys.argv) == 1:
            archive, = Path("dist").glob("JobFINDER-*-Linux-*.tar.gz")
            with tarfile.open(archive) as package:
                package.extractall(root, filter="data")
            exercise(root, root / "JobFINDER" / "jobfinder")
        else:
            exercise(root, Path(sys.argv[1]).resolve())
