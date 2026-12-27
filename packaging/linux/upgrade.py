"""Exercise an upgrade from 0.1.0 in a private Xvfb display and disposable HOME."""

import argparse
from contextlib import closing
import json
from pathlib import Path
import sqlite3
import tempfile
import time

from Xlib import X, XK, display
from Xlib.ext import xtest

from smoke import exercise, window


def seed(db):
    profile, raw = db.execute("SELECT id, data FROM profiles WHERE name='linux'").fetchone()
    data = json.loads(raw)
    name = "Anlage München.pdf"
    content = b"%PDF-1.6 synthetic upgrade test"
    attachment = db.execute("INSERT INTO files(profile,name,data) VALUES(?,?,?)",
                            (profile, name, content)).lastrowid
    data.update(cv="Muster-Lebenslauf", confirmed=["Rust", "Linux"],
                documents=[dict(id=attachment, name=name, bytes=len(content))])
    db.execute("UPDATE profiles SET data=? WHERE id=?", (json.dumps(data), profile))
    rows = db.execute("SELECT key,data FROM entries ORDER BY key").fetchall()
    for i, (key, raw) in enumerate(rows):
        entry = json.loads(raw)
        entry.update(status=["Merkliste", "Beworben", "Ignoriert"][i],
                     notes=f"Prüfung Köln {i}", draft="Entwurf α", documents=[attachment])
        if i == 1:
            entry.update(applied_job=entry["job"], applied_on="2026-12-26", channel="E-Mail",
                         follow_up="2027-01-05", letter="Entwurf über Düsseldorf")
        db.execute("UPDATE entries SET data=? WHERE profile=? AND key=?",
                   (json.dumps(entry), profile, key))
    db.execute("INSERT INTO attempts(target) VALUES('https://example.org/stelle')")
    db.commit()


def snapshot(db):
    if db.execute("PRAGMA integrity_check").fetchall() != [("ok",)] or db.execute(
            "PRAGMA foreign_key_check").fetchone():
        raise RuntimeError("SQLite integrity check failed")
    (profile,) = db.execute("SELECT data FROM profiles").fetchall()
    data = json.loads(profile[0])
    data.pop("ranked", None)
    entries = {}
    for key, raw in db.execute("SELECT key,data FROM entries"):
        entry = json.loads(raw)
        # A rules change can legitimately alter computed scores and reasons.
        entry.pop("score", None)
        entry.pop("reasons", None)
        entries[key] = entry
    runs = [json.loads(row[0]) for row in db.execute("SELECT data FROM runs")]
    files = db.execute("SELECT id,profile,name,data FROM files").fetchall()
    locks = db.execute("SELECT target FROM attempts").fetchall()
    if (len(entries), len(runs), len(files), len(locks)) != (3, 1, 1, 1):
        raise RuntimeError("Unexpected job, run, attachment or lock count")
    return data, entries, runs, files, locks


def applications(d, exe, root):
    with window(d, exe, root):
        ctrl, three = (d.keysym_to_keycode(k) for k in (XK.XK_Control_L, XK.XK_3))
        for event, code in [(X.KeyPress, ctrl), (X.KeyPress, three),
                            (X.KeyRelease, three), (X.KeyRelease, ctrl)]:
            xtest.fake_input(d, event, code)
        d.sync()
        time.sleep(0.6)


def upgrade(d, root, old, new):
    # Keep one connection open across exercise() so Xvfb does not reset
    # between closing its last client and starting the next version.
    exercise(root, old, legacy=True)
    path = root / "data" / "jobfainder" / "workspace.sqlite3"
    with closing(sqlite3.connect(path)) as db:
        seed(db)
        applications(d, old, root)
        before = snapshot(db)
        for phase in ("upgrade", "restart"):
            # Require the new app to actually read, rerank and save the old profile.
            db.execute("UPDATE profiles SET data=json_set(data,'$.ranked',0)")
            db.commit()
            applications(d, new, root)
            data = db.execute("SELECT data FROM profiles").fetchone()[0]
            if not json.loads(data)["ranked"]:
                raise RuntimeError(f"No profile update during {phase}")
            if snapshot(db) != before:
                raise RuntimeError(f"Stored user data changed during {phase}")
    print("Upgrade and restart preserved profile, jobs, notes, application, file and send lock")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("previous", type=Path)
    parser.add_argument("candidate", type=Path)
    args = parser.parse_args()
    previous, candidate = args.previous.resolve(strict=True), args.candidate.resolve(strict=True)
    if previous.samefile(candidate):
        parser.error("Provide the old and new executables")
    with tempfile.TemporaryDirectory(prefix="JobFINDER Prüfung ") as tmp, closing(display.Display()) as x11:
        upgrade(x11, Path(tmp), previous, candidate)
