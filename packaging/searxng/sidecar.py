# SPDX-License-Identifier: AGPL-3.0-or-later
"""JobFINDER's local SearXNG process. The parent owns the stdin writer."""

import asyncio
import os
import secrets
import socket
import sys
import tempfile
import threading
from pathlib import Path


def watch_parent(stop: threading.Event) -> None:
    try:
        while os.read(0, 4096):
            pass
    except OSError:
        # A broken pipe is equivalent to EOF.
        pass
    finally:
        stop.set()


def serve(listener: socket.socket, stop: threading.Event) -> None:
    port = listener.getsockname()[1]
    # SearXNG initializes its caches, settings, engines and event loop on import.
    for key in list(os.environ):
        if key.startswith("SEARXNG_"):
            del os.environ[key]
    os.environ.setdefault("PATH", "")
    os.environ["SEARXNG_SETTINGS_PATH"] = str(Path(__file__).resolve().parent / "config")
    os.environ["SEARXNG_SECRET"] = secrets.token_hex(32)
    os.environ["SEARXNG_PORT"] = str(port)
    if sys.platform == "win32":
        # curl_cffi needs an event loop with add_reader/add_writer.
        asyncio.set_event_loop_policy(asyncio.WindowsSelectorEventLoopPolicy())

    from searx.search.processors import PROCESSORS
    from searx.sqlitedb import THREAD_LOCAL
    from searx.webapp import app
    from waitress import create_server, wasyncore
    from werkzeug.wrappers import Response

    # Drop startup SQLite handles on the main thread. Request threads get
    # their own sessions; Windows cannot delete files with outstanding handles.
    getattr(THREAD_LOCAL, "DBSession_map", {}).clear()
    if not {"duckduckgo", "bing", "brave"} <= PROCESSORS.keys():
        raise RuntimeError(f"Incomplete SearXNG engine registration: {list(PROCESSORS)}")
    if stop.is_set():
        return

    hosts = {f"127.0.0.1:{port}"}
    if port == 80:
        hosts.add("127.0.0.1")

    def local_api(environ, start_response):
        if (
            environ.get("HTTP_HOST") not in hosts
            or environ.get("HTTP_ORIGIN")
            or environ.get("HTTP_SEC_FETCH_SITE") == "cross-site"
        ):
            return Response(status=403)(environ, start_response)
        if environ["REQUEST_METHOD"] != "GET" or environ["PATH_INFO"] not in (
            "/search",
            "/healthz",
        ):
            return Response(status=404)(environ, start_response)
        # Supply SearXNG's proxy middleware with the actual local peer.
        environ["HTTP_X_REAL_IP"] = environ["REMOTE_ADDR"]
        return app(environ, start_response)

    channels = {}
    server = create_server(local_api, sockets=[listener], map=channels, connection_limit=32)
    try:
        # Keep all socket operations on this thread, including teardown.
        while channels and not stop.is_set():
            wasyncore.loop(timeout=0.2, map=channels, count=1)
    finally:
        server.task_dispatcher.shutdown(timeout=2)
        wasyncore.close_all(channels)


def main() -> None:
    args = sys.argv[1:]
    if len(args) != 1 or not (
        len(args[0]) <= 5 and args[0].isascii() and args[0].isdigit() and 0 < int(args[0]) <= 65535
    ):
        raise SystemExit("Usage: jobfinder-searxng <port> (1-65535)")
    stop = threading.Event()
    threading.Thread(target=watch_parent, args=(stop,), daemon=True).start()
    with (
        socket.socket(socket.AF_INET, socket.SOCK_STREAM) as listener,
        tempfile.TemporaryDirectory(
            prefix="jobfinder-searxng-", ignore_cleanup_errors=True
        ) as cache,
    ):
        # Bind before Waitress enables SO_REUSEADDR, which would permit two
        # listeners to claim the same address on Windows.
        if sys.platform == "win32":
            listener.setsockopt(socket.SOL_SOCKET, socket.SO_EXCLUSIVEADDRUSE, 1)
        listener.bind(("127.0.0.1", int(args[0])))
        tempfile.tempdir = cache
        serve(listener, stop)


if __name__ == "__main__":
    main()
