"""Run inside a fresh Xvfb display. Requires python3-xlib and Python 3.12+."""

from contextlib import contextmanager, closing
import json
import os
from pathlib import Path
import sqlite3
import subprocess
import sys
import tarfile
import tempfile
import time

from Xlib import X, XK, display, protocol
from Xlib.ext import xtest


@contextmanager
def window(d, exe, root):
    env = dict(os.environ, HOME=str(root), XDG_DATA_HOME=str(root / "data"),
               WINIT_X11_SCALE_FACTOR="1", LIBGL_ALWAYS_SOFTWARE="1", LP_NUM_THREADS="1")
    env.pop("WAYLAND_DISPLAY", None)
    with subprocess.Popen([exe], cwd=root, env=env) as app:
        try:
            for _ in range(150):
                if app.poll() is not None:
                    raise RuntimeError(f"Program exited early ({app.returncode})")
                for w in d.screen().root.query_tree().children:
                    if w.get_wm_name() == "JobFINDER" and w.get_attributes().map_state == X.IsViewable:
                        w.set_input_focus(X.RevertToParent, X.CurrentTime)
                        d.sync()
                        time.sleep(0.6)
                        yield w
                        w.send_event(protocol.event.ClientMessage(
                            window=w, client_type=d.intern_atom("WM_PROTOCOLS"),
                            data=(32, [d.intern_atom("WM_DELETE_WINDOW"), X.CurrentTime, 0, 0, 0]),
                        ))
                        d.sync()
                        if app.wait(timeout=12):
                            raise RuntimeError("Program exited with an error")
                        return
                time.sleep(0.1)
            raise RuntimeError("No visible JobFINDER window")
        finally:
            if app.poll() is None:
                app.kill()


def create_profile(d, w, legacy):
    def click(x, y):
        pos = d.screen().root.translate_coords(w, x, y)
        xtest.fake_input(d, X.MotionNotify, x=pos.x, y=pos.y)
        xtest.fake_input(d, X.ButtonPress, 1)
        xtest.fake_input(d, X.ButtonRelease, 1)
        d.sync()
        time.sleep(0.25)

    # 0.1.0 uses the original fixed positions. In current builds exercise
    # keyboard focus and form submission, independent of the window size.
    if legacy:
        click(270, 120)
    else:
        ctrl, one = (d.keysym_to_keycode(k) for k in (XK.XK_Control_L, XK.XK_1))
        for event, code in [(X.KeyPress, ctrl), (X.KeyPress, one),
                            (X.KeyRelease, one), (X.KeyRelease, ctrl)]:
            xtest.fake_input(d, event, code)
        d.sync()
        time.sleep(0.25)
    for letter in "linux":
        code = d.keysym_to_keycode(ord(letter))
        xtest.fake_input(d, X.KeyPress, code)
        xtest.fake_input(d, X.KeyRelease, code)
    d.sync()
    time.sleep(0.25)
    if legacy:
        click(280, 155)
    else:
        code = d.keysym_to_keycode(XK.XK_Return)
        xtest.fake_input(d, X.KeyPress, code)
        xtest.fake_input(d, X.KeyRelease, code)
        d.sync()
        time.sleep(0.25)


def exercise(root, exe, *, legacy=False):
    d = display.Display()
    if d.screen().root.query_tree().children or not os.getenv("XAUTHORITY", "").endswith("/Xauthority"):
        raise RuntimeError("Use a new private display with xvfb-run -a")
    db_path = root / "data" / "jobfainder" / "workspace.sqlite3"
    with window(d, exe, root) as w:
        create_profile(d, w, legacy)
    with closing(sqlite3.connect(db_path)) as db:
        profile = db.execute("SELECT data FROM profiles WHERE name='linux'").fetchone()
        if not profile:
            raise RuntimeError("Could not save the test profile in the native window")
        data = json.loads(profile[0])
        data.update(query="Rust", region="Berlin", sources=[dict(name="Demo", board="")],
                    schedule=dict(hours=6, last=int(time.time()) - 6 * 3600 + 5))
        db.execute("UPDATE profiles SET data=? WHERE name='linux'", (json.dumps(data),))
        db.commit()
        with window(d, exe, root):
            for _ in range(120):
                if db.execute("SELECT count(*) FROM runs").fetchone()[0]:
                    break
                time.sleep(0.25)
        with window(d, exe, root):
            time.sleep(1)
        rows = db.execute("SELECT data FROM runs").fetchall()
        jobs = [json.loads(row[0]) for row in db.execute("SELECT data FROM entries")]
        if len(rows) != 1 or len(jobs) != 3 or any(e["job"]["source"] != "Demo" for e in jobs):
            raise RuntimeError("Expected one search and three demo jobs after restart")
        run = json.loads(rows[0][0])
        if not run["scheduled"] or run["failed"] or len(run["fresh"]) != 3:
            raise RuntimeError("Incomplete scheduled demo")
        print("Linux archive: created profile, scheduled demo, three jobs persisted across restart")
    d.close()


def local_service(product):
    """Only readable sources, identical to this checkout and usable without it."""
    source = Path(__file__).resolve().parents[2] / "tools/glimmer"
    packaged = product / "tools/glimmer"
    names = {path.name for path in packaged.iterdir()}
    if names != {"README.md", "inference.py", "llamacpp.py", "prepare.py", "serve.py", "service.py"}:
        raise RuntimeError(f"Unexpected local service files: {sorted(names)}")
    for name in names - {"README.md"}:
        if (packaged / name).read_bytes() != (source / name).read_bytes():
            raise RuntimeError(f"Packaged {name} differs from this source")
    # Needs only the standard library. Prints the options, downloads nothing.
    result = subprocess.run([sys.executable, "-B", "tools/glimmer/prepare.py", "--help"], cwd=product,
                            check=True, capture_output=True, text=True, timeout=30)
    if "--download" not in result.stdout:
        raise RuntimeError("The packaged model check does not start")


if __name__ == "__main__":
    archive, = Path("dist").glob("JobFINDER-*-Linux-*.tar.gz")
    with tempfile.TemporaryDirectory(prefix="JobFINDER Linux ") as folder:
        root = Path(folder)
        with tarfile.open(archive) as package:
            package.extractall(root, filter="data")
        exe = root / "JobFINDER" / "jobfinder"
        subprocess.run([exe, "--check-searxng"], cwd=root, check=True, timeout=90)
        local_service(root / "JobFINDER")
        exercise(root, exe)
