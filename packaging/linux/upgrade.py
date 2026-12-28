"""Exercise an upgrade from schema 2, 3 or 4.

A format change must create a backup and lock out the older executable.
Releases that share a format open the same workspace without either."""

import argparse
from contextlib import closing
import json
import os
from pathlib import Path
import sqlite3
import subprocess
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
    if db.execute("PRAGMA user_version").fetchone() >= (3,):
        data["saved_searches"] = {"Köln und Umgebung": dict(
            query="Python, Rust", region="Köln", require_region=True, radius=25,
            sources=[dict(name="Demo", board="")], result_text="Entwicklung")}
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


def check_old_writer(root, old, path):
    # Older releases suppress the error dialog for arguments beginning with
    # "--". An unknown option still opens the normal, disposable workspace.
    env = dict(os.environ, HOME=str(root), XDG_DATA_HOME=str(root / "data"),
               WINIT_X11_SCALE_FACTOR="1", LIBGL_ALWAYS_SOFTWARE="1", LP_NUM_THREADS="1")
    env.pop("WAYLAND_DISPLAY", None)
    before = path.read_bytes()
    result = subprocess.run([old, "--upgrade-check"], cwd=root, env=env,
                            capture_output=True, timeout=15)
    if result.returncode != 1 or b"Neuere Datenbankversion" not in result.stderr:
        raise RuntimeError("The old app did not reject the upgraded database")
    if path.read_bytes() != before:
        raise RuntimeError("The old app changed the upgraded database")


def upgrade(d, root, old, new, previous_schema):
    # Keep one connection open across exercise() so Xvfb does not reset
    # between closing its last client and starting the next version.
    exercise(root, old, legacy=previous_schema == 2)
    path = root / "data" / "jobfainder" / "workspace.sqlite3"
    with closing(sqlite3.connect(path)) as db:
        if db.execute("PRAGMA user_version").fetchone() != (previous_schema,):
            raise RuntimeError(f"Expected a previous release with database version {previous_schema}")
        seed(db)
        applications(d, old, root)
        before = snapshot(db)
        if previous_schema >= 3:
            saved = before[0]["saved_searches"]["Köln und Umgebung"]
            if saved["radius"] != 25 or not saved["require_region"] or saved.get("targeted"):
                raise RuntimeError("Missing or altered original saved search")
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
        version, = db.execute("PRAGMA user_version").fetchone()
        if version < 4:
            raise RuntimeError("The new app left the old database version in place")
        backups = list((path.parent / "backups").glob("*"))
        if version == previous_schema:
            if backups:
                raise RuntimeError("Unexpected backup without a format change")
            print(f"Database version {version} kept without an automatic backup, all test data preserved")
            return
        saved, = backups
        if not saved.match(f"workspace-*-vor-schema-{version}.sqlite3"):
            raise RuntimeError("Unexpected name of the pre-upgrade backup")
        with closing(sqlite3.connect(saved.as_uri() + "?mode=ro", uri=True)) as backup:
            if (backup.execute("PRAGMA user_version").fetchone() != (previous_schema,)
                    or snapshot(backup) != before):
                raise RuntimeError("Incorrect pre-upgrade backup")
        db.execute("UPDATE entries SET data=json_set(data,'$.next_task','Test',"
                   "'$.mail_draft',json_object('body','Entwurf')) WHERE json_extract(data,'$.status')='Beworben'")
        db.commit()
        if db.execute("SELECT changes()").fetchone() != (1,):
            raise RuntimeError("Missing test application")
    check_old_writer(root, old, path)
    print("Upgrade, backup, restart and refusal by the old program preserved all test data")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("previous", type=Path)
    parser.add_argument("candidate", type=Path)
    parser.add_argument("--previous-schema", type=int, choices=(2, 3, 4), default=2)
    args = parser.parse_args()
    previous, candidate = args.previous.resolve(strict=True), args.candidate.resolve(strict=True)
    if previous.samefile(candidate):
        parser.error("Provide the old and new executables")
    with tempfile.TemporaryDirectory(prefix="JobFINDER Prüfung ") as tmp, closing(display.Display()) as x11:
        upgrade(x11, Path(tmp), previous, candidate, args.previous_schema)
