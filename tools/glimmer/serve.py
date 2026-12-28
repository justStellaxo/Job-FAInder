"""Start a private, time-limited, loopback-only Glimmer text service."""

import argparse
import asyncio
import getpass
import os
import signal
import socket
import sys
import warnings
from contextlib import contextmanager

import inference
import service
from aiohttp import web


def credentials(projects):
    if not sys.stdin.isatty():
        raise SystemExit("Den lokalen Zugang bitte direkt am Terminal eingeben.")
    tokens = {}
    for project in projects:
        with warnings.catch_warnings():
            warnings.simplefilter("error", getpass.GetPassWarning)
            try:
                token = getpass.getpass(
                    f"Lokaler Zugang für {project} (24 bis 512 Zeichen, verdeckt) "
                )
            except (OSError, EOFError, getpass.GetPassWarning):
                raise SystemExit(
                    "Keine verdeckte Eingabe möglich. Bitte ein Terminal nutzen."
                ) from None
        if (
            not 24 <= len(token) <= 512
            or not token.isascii()
            or not token.isprintable()
            or " " in token
            or token.startswith("sk-")
            or token in tokens.values()
        ):
            raise SystemExit(
                "Für jedes Projekt einen eigenen lokalen Zugang ohne Leerzeichen verwenden."
            )
        tokens[project] = token
    return tokens


@contextmanager
def private_output():
    # Keep one private handle for fixed status messages. Library exceptions
    # (including stderr from subprocesses) must not print prompts or replies.
    with (
        os.fdopen(os.dup(2), "w", encoding="utf-8", buffering=1) as status,
        open(os.devnull, "wb") as silent,
    ):
        saved = [os.dup(1), os.dup(2)]
        try:
            for fd in (1, 2):
                os.dup2(silent.fileno(), fd)
            yield lambda text: print(text, file=status, flush=True)
        finally:
            sys.stdout.flush()
            sys.stderr.flush()
            for fd, original in enumerate(saved, 1):
                os.dup2(original, fd)
                os.close(original)


async def handle(engine, body):
    try:
        text, _, _ = await inference.generate(engine, body)
        if not inference.available(engine):
            raise service.Failure(503, "model_unavailable")
        return text
    except inference.InferenceError as error:
        # A foreign result or unconfirmed cancellation invalidates the
        # whole engine. Tell clients to discard their verified sessions.
        if not inference.available(engine):
            raise service.Failure(503, "model_unavailable") from None
        status = {
            "invalid_response": 502,
            "output_length_exceeded": 502,
            "content_filtered": 502,
            "context_length_exceeded": 413,
            "insufficient_vram": 503,
        }.get(str(error), 503)
        raise service.Failure(status, str(error)) from None


@contextmanager
def loopback(port=8000):
    # Reserve the one local endpoint before allocating model memory.
    with socket.socket(socket.AF_INET, socket.SOCK_STREAM) as listener:
        try:
            listener.bind(("127.0.0.1", port))
        except OSError:
            raise inference.InferenceError("address_unavailable") from None
        yield listener


async def serve(tokens, minutes, long_context, notify):
    if "GPU_GLIMMER_CONFIG" in os.environ:
        raise inference.InferenceError("local_only")
    with loopback() as listener:
        await serve_bound(listener, tokens, minutes, long_context, notify)


async def serve_bound(listener, tokens, minutes, long_context, notify):
    if service.CHECKPOINT != inference.MODEL or (long_context and len(tokens) != 1):
        raise inference.InferenceError("unsupported_profile")
    stop = asyncio.Event()
    loop = asyncio.get_running_loop()
    loop.add_signal_handler(signal.SIGTERM, stop.set)
    try:
        notify("Glimmer wird mit den vorhandenen Modelldateien auf diesem Rechner geladen.")
        async with inference.worker(
            inference.standard_profile(), local_long=long_context
        ) as engine:
            # Startup is synchronous. Dispatch pending stop callbacks before
            # opening the socket and check again after asynchronous setup.
            await asyncio.sleep(0)
            if stop.is_set():
                return
            if not inference.available(engine):
                raise inference.InferenceError("unavailable")
            context = engine.vllm_config.model_config.max_model_len
            until = loop.time() + minutes * 60
            app = service.application(
                tokens,
                lambda body: handle(engine, body),
                context=context,
                deadline=until,
                stop=stop,
            )
            runner = web.AppRunner(
                app,
                access_log=None,
                handler_cancellation=True,
                auto_decompress=False,
                shutdown_timeout=3,
            )
            await runner.setup()
            try:
                if stop.is_set():
                    return
                site = web.SockSite(runner, listener)
                await site.start()
                if stop.is_set():
                    return
                if not inference.available(engine):
                    raise inference.InferenceError("unavailable")
                notify(
                    f"Glimmer ist für {minutes} Minuten bereit. Kontext inklusive Antwort {context} Token. Beenden mit Strg+C."
                )
                while not stop.is_set() and (remaining := until - loop.time()) > 0:
                    if not inference.available(engine):
                        raise inference.InferenceError("unavailable")
                    try:
                        await asyncio.wait_for(stop.wait(), timeout=min(remaining, 1))
                    except TimeoutError:
                        continue
            finally:
                stop.set()
                await runner.cleanup()
    finally:
        loop.remove_signal_handler(signal.SIGTERM)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument(
        "--project",
        action="append",
        choices=sorted(service.PROJECTS),
        help="Erlaubtes Projekt. Für mehrere Anwendungen wiederholen.",
    )
    parser.add_argument(
        "--minutes",
        default=15,
        type=int,
        metavar="4..60",
        help="Bereitschaft für Probe und Text in Minuten (4 bis 60).",
    )
    parser.add_argument(
        "--long-context",
        action="store_true",
        help="524288 statt 32768 Token. Erfordert eine eigene Speicherprüfung.",
    )
    options = parser.parse_args()
    projects = dict.fromkeys(options.project or ["jobfainder"])
    if options.long_context and len(projects) != 1:
        parser.error("Für den Langkontext genau ein Projekt auswählen.")
    if options.minutes * 60 < service.MIN_PROBE_SECONDS or options.minutes > 60:
        parser.error("Für die Verbindungsprobe und erste Auswertung 4 bis 60 Minuten wählen.")
    tokens = credentials(projects)
    with private_output() as notify:
        try:
            asyncio.run(serve(tokens, options.minutes, options.long_context, notify))
        except KeyboardInterrupt:
            pass
        except inference.InferenceError as error:
            notify(
                {
                    "unsupported_device": "Eine geeignete lokale NVIDIA-Grafikkarte fehlt.",
                    "address_unavailable": "Der lokale Anschluss ist belegt oder nicht erreichbar.",
                    "unavailable": "Das lokale Glimmer-Modell ist ausgefallen. Bitte den Dienst neu starten.",
                    "missing_model": "Bitte die vorhandenen Glimmer-Dateien mit prepare.py prüfen.",
                    "unsupported_runtime": "Bitte die Versionen der Laufzeit prüfen.",
                    "unsupported_profile": "Modell oder Speicherprofil stimmt nicht.",
                    "insufficient_vram": "Zu wenig freier Grafikspeicher für dieses Profil.",
                    "local_only": "Der Dienst darf nur auf dem lokalen Zielrechner gestartet werden.",
                }.get(str(error), "Glimmer konnte nicht geladen werden.")
            )
            return 1
        except Exception:  # noqa: BLE001 - prevent tracebacks containing user text or credentials
            notify(
                "Glimmer ist nicht verfügbar. Bitte lokale Dateien, Laufzeit und freien Anschluss prüfen."
            )
            return 1
        notify("Der lokale Glimmer-Dienst wurde beendet.")
    return 0


if __name__ == "__main__":
    sys.exit(main())
