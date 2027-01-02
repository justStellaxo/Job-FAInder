"""Exercise the unpacked Windows program on a disposable GitHub-hosted desktop."""

import ctypes
import hashlib
import json
import os
from pathlib import Path
import sqlite3
import subprocess
import tempfile
import time
import urllib.request
import zipfile

# Software OpenGL for the test machine only. Never copy these DLLs into a package.
MESA = "https://github.com/pal1000/mesa-dist-win/releases/download/26.3.3/mesa3d-26.3.3-release-msvc.7z"
SHA256 = "13e1eac06eae95235d9fc539479e76249aae620073db2a9f3724c25a4d92f48c"


def prepare(folder: Path) -> Path:
    archive, = Path("dist").glob("JobFINDER-*-Windows-*.zip")
    with zipfile.ZipFile(archive) as package:
        package.extractall(folder)
    product = folder / "JobFINDER"
    driver = folder / "mesa.7z"
    urllib.request.urlretrieve(MESA, driver)
    with driver.open("rb") as stream:
        if hashlib.file_digest(stream, "sha256").hexdigest() != SHA256:
            raise RuntimeError("Unexpected Mesa archive")
    subprocess.run(
        ["7z", "e", str(driver), "x64/opengl32.dll", "x64/libgallium_wgl.dll",
         "x64/libEGL.dll", "x64/libGLESv2.dll"],
        cwd=product, check=True,
    )
    return product / "jobfinder.exe"


def window(process):
    user = ctypes.windll.user32
    user.FindWindowW.restype = ctypes.c_void_p
    pid = ctypes.c_ulong()
    for _ in range(150):
        if process.poll() is not None:
            raise RuntimeError(f"Program exited with {process.returncode}")
        handle = ctypes.c_void_p(user.FindWindowW(None, "JobFINDER"))
        if handle and user.IsWindowVisible(handle):
            user.GetWindowThreadProcessId(handle, ctypes.byref(pid))
            if pid.value == process.pid:
                cls = ctypes.create_unicode_buffer(256)
                user.GetClassNameW(handle, cls, len(cls))
                print(f"Window class: {cls.value}", flush=True)
                if cls.value == "#32770":
                    message = ctypes.create_unicode_buffer(4096)
                    user.GetDlgItemTextW(handle, 0xffff, message, len(message))
                    raise RuntimeError(f"Unexpected dialog: {message.value}")
                return handle
        time.sleep(0.1)
    raise RuntimeError("JobFINDER did not open a window")


def exercise(exe: Path, database: Path, scheduled: bool, inspect=None) -> None:
    user = ctypes.windll.user32
    env = dict(os.environ, GALLIUM_DRIVER="llvmpipe",
               GLUTIN_WGL_OPENGL_DLL=str(exe.parent / "opengl32.dll"), RUST_BACKTRACE="1")
    with subprocess.Popen([exe], cwd=exe.parent.parent, env=env, stderr=subprocess.STDOUT) as process:
        try:
            handle = window(process)
            time.sleep(0.6)
            if scheduled:
                user.ShowWindow(handle, 6)  # SW_MINIMIZE
                with sqlite3.connect(database) as db:
                    for _ in range(180):
                        if not user.IsIconic(handle):
                            raise RuntimeError("The test window is not minimized")
                        rows = db.execute("SELECT data FROM runs").fetchall()
                        if rows:
                            break
                        time.sleep(0.25)
                    if len(rows) != 1:
                        raise RuntimeError(f"Expected one scheduled run, got {len(rows)}")
                    run = json.loads(rows[0][0])
                    if not run["scheduled"] or len(run["fresh"]) != 3 or run["failed"]:
                        raise RuntimeError("Incomplete offline demo")
                    print("Three new demo jobs saved while minimized", flush=True)
                user.ShowWindow(handle, 9)  # SW_RESTORE
                time.sleep(0.6)
            if inspect:
                inspect(handle, scheduled)
            user.PostMessageW(handle, 0x0010, 0, 0)  # WM_CLOSE
            if process.wait(timeout=12):
                raise RuntimeError(f"Window closed with exit code {process.returncode:#x}")
        finally:
            if process.poll() is None:
                process.kill()


def main(inspect=None) -> None:
    if os.name != "nt" or os.environ.get("RUNNER_ENVIRONMENT") != "github-hosted":
        raise RuntimeError("Requires a clean GitHub-hosted Windows runner")
    workspace = Path(os.environ["LOCALAPPDATA"]) / "JobFAInder" / "JobFAInder" / "data"
    if workspace.exists():
        raise RuntimeError("Refusing to use an existing workspace")
    with tempfile.TemporaryDirectory(prefix="JobFINDER desktop ") as root:
        exe = prepare(Path(root))
        database = workspace / "workspace.sqlite3"
        if inspect is not None:
            # UI Automation exercises the German control names.
            workspace.mkdir(parents=True, exist_ok=True)
            (workspace / "language.txt").write_text("de", encoding="utf-8")
        exercise(exe, database, False, inspect)
        # Reuse the schema created by the actual exe. No internet source can run.
        with sqlite3.connect(database, uri=False) as db:
            profile = {
                "name": "CI", "query": "Rust", "region": "Berlin",
                "sources": [{"name": "Demo", "board": ""}],
                "schedule": {"hours": 6, "last": int(time.time()) - 6 * 3600 + 10},
            }
            db.execute("INSERT INTO profiles(name,data) VALUES ('CI',?)", (json.dumps(profile),))
        exercise(exe, database, True, inspect)
        with sqlite3.connect(database) as db:
            jobs = [json.loads(row[0]) for row in db.execute("SELECT data FROM entries")]
            if len(jobs) != 3 or any(e["job"]["source"] != "Demo" for e in jobs):
                raise RuntimeError("Demo entries missing after shutdown")
            if db.execute("SELECT count(*) FROM runs").fetchone()[0] != 1:
                raise RuntimeError("Restoring the window started a second search")


if __name__ == "__main__":
    main()
