"""Black-box checks of the native bundle using only the Python standard library."""

import argparse
import json
import os
import socket
import subprocess
import tempfile
import time
from http.client import HTTPConnection
from pathlib import Path
from urllib.parse import urlencode

ROOT = Path(__file__).resolve().parents[2]
EXE = (
    ROOT
    / "dist"
    / "searxng"
    / ("jobfinder-searxng.exe" if os.name == "nt" else "jobfinder-searxng")
)
HOST = "127.0.0.1"
# The first start after a build can be slow, malware scanners read every library.
START_TIMEOUT = 60


def check(online: bool) -> None:
    with socket.socket() as sock:
        sock.bind((HOST, 0))
        port = sock.getsockname()[1]

    def search(query):
        conn.request("GET", "/search?" + urlencode({"q": query, "format": "json"}))
        response = conn.getresponse()
        data = response.read()
        if response.status != 200 or response.headers.get_content_type() != "application/json":
            raise RuntimeError(f"Search failed: {response.status} {data[:500]!r}")
        body = json.loads(data)
        if body["query"] != query or not isinstance(body["results"], list):
            raise RuntimeError(f"Unexpected response: {body!r}")
        return body

    with (
        tempfile.TemporaryDirectory(prefix="jobfinder smoke ") as cwd,
        socket.create_server((HOST, 0)) as proxy,
    ):
        proxy.setblocking(False)
        # No Python or Git on PATH, no repository as working directory. Ignore
        # inherited SearXNG server settings (e.g. from a system installation).
        env = dict(
            os.environ,
            PATH=cwd,
            TMPDIR=cwd,
            TMP=cwd,
            TEMP=cwd,
            SEARXNG_PUBLIC_INSTANCE="true",
            SEARXNG_SETTINGS_PATH="missing",
        )
        if not online:
            env["HTTPS_PROXY"] = env["HTTP_PROXY"] = f"http://{HOST}:{proxy.getsockname()[1]}"
        for args in ([], ["0"], ["65536"], ["1234", "extra"]):
            result = subprocess.run(
                [EXE, *args],
                env=env,
                cwd=cwd,
                stdin=subprocess.DEVNULL,
                capture_output=True,
                timeout=START_TIMEOUT,
            )
            if not result.returncode or b"Usage:" not in result.stderr:
                raise RuntimeError(f"Invalid CLI arguments {args} produced {result!r}")
        conn = HTTPConnection(HOST, port, timeout=15)
        with subprocess.Popen([EXE, str(port)], cwd=cwd, env=env, stdin=subprocess.PIPE) as child:
            try:
                deadline = time.monotonic() + START_TIMEOUT
                while True:
                    if child.poll() is not None:
                        raise RuntimeError(f"Sidecar exited during startup ({child.returncode})")
                    try:
                        conn.request("GET", "/healthz")
                        break
                    except ConnectionRefusedError:
                        conn.close()
                        if time.monotonic() >= deadline:
                            raise TimeoutError("Sidecar did not start") from None
                        time.sleep(0.1)
                response = conn.getresponse()
                if response.status != 200 or response.read() != b"OK":
                    raise RuntimeError("SearXNG health check failed")
                data = search("sum 17 25")
                if not any(
                    item.get("engine") == "answerer: sum"
                    and item["answer"].strip().endswith("= 42")
                    for item in data["answers"]
                ):
                    raise RuntimeError(f"Built-in SearXNG answerer failed: {data!r}")
                try:
                    proxy.accept()[0].close()
                    raise RuntimeError("Internet access without a web search")
                except BlockingIOError:
                    pass
                conn.request("GET", "/healthz", headers={"Host": "example.org"})
                response = conn.getresponse()
                response.read()
                if response.status != 403:
                    raise RuntimeError("Foreign Host header accepted")
                if online:
                    data = search("Python programming language")
                    hits = data["results"]
                    print(f"{len(hits)} results; unresponsive: {data['unresponsive_engines']}")
                    if not any(hit.get("url") and hit.get("title") for hit in hits):
                        raise RuntimeError("No live web results")
            finally:
                # Keep the HTTP connection alive while closing only the parent pipe.
                child.stdin.close()
                try:
                    child.wait(timeout=10)
                except subprocess.TimeoutExpired:
                    child.kill()
                    raise
                finally:
                    conn.close()
            if child.returncode:
                raise RuntimeError(f"Bad exit status after EOF: {child.returncode}")
        if any(Path(cwd).glob("jobfinder-searxng-*")):
            raise RuntimeError("Sidecar left a cache directory behind")
    print("SearXNG: CLI, health, JSON search, Host check and stdin EOF passed")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument(
        "--online", action="store_true", help="also require at least one live web result"
    )
    check(parser.parse_args().online)
