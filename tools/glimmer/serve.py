"""Start a private, time-limited, loopback-only Glimmer text service."""

import argparse
import asyncio
import errno
import getpass
import os
import signal
import socket
import sys
import warnings
from contextlib import contextmanager

import inference
import llamacpp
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
            except KeyboardInterrupt:
                raise SystemExit("\nEingabe abgebrochen. Kein Modell geladen.") from None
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
                "Für jedes Projekt einen eigenen lokalen Zugang verwenden. Erlaubt sind 24 bis 512 "
                "druckbare ASCII-Zeichen ohne Leerzeichen und Umlaute, nicht mit sk- am Anfang."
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


# Fixed ways to run Glimmer. Neither replaces the other without the user's choice.
ENGINES = {
    "vllm": "vLLM mit der NVFP4-Fassung",
    "llama": "llama.cpp mit der INT4-Fassung",
}


def llama_setup(dflash):
    """Use one selection for both commands, including repairs of a partial download."""
    flags = "--engine llama" if dflash else "--engine llama --no-dflash"
    return (
        f"Einrichten mit „python tools/glimmer/prepare.py {flags} --download“, "
        f"starten mit „python tools/glimmer/serve.py {flags}“."
    )


async def handle(engine, body, generate=None):
    try:
        text, _, _ = await (generate or inference.generate)(engine, body)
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


class Generation:
    """Track only the one call admitted by the service's exclusive slot."""

    def __init__(self, engine, generate=None, release_seconds=None):
        self.engine, self.generate = engine, generate
        self.release_seconds = release_seconds
        self.active = None

    async def __call__(self, body):
        self.active = asyncio.current_task()
        try:
            return await handle(self.engine, body, self.generate)
        finally:
            self.active = None

    async def drain(self, _app):
        # The listener has stopped. Give an admitted reply a chance to
        # finish, then wait for abort and cache cleanup before shutdown.
        # Never cancel a second time during the worker's own cleanup.
        task = self.active
        if task is None:
            return
        if not task.cancelling():
            await asyncio.wait({task}, timeout=1)
        if self.active is not task:
            return
        if not task.cancelling():
            task.cancel()
        release = (
            inference.RELEASE_SECONDS if self.release_seconds is None else self.release_seconds
        )
        await asyncio.wait({task}, timeout=release + 1)
        if self.active is task:
            self.engine._glimmer_release_failed = True


@contextmanager
def loopback(port=8000):
    # Reserve the one local endpoint before allocating model memory.
    with socket.socket(socket.AF_INET, socket.SOCK_STREAM) as listener:
        try:
            try:
                listener.bind(("127.0.0.1", port))
            except OSError as error:
                if error.errno != errno.EADDRINUSE:
                    raise
                # A connection that the previous session closed first occupies
                # the address for another minute. An active listener or another
                # reservation still conflicts, also while this model is loading.
                listener.setsockopt(socket.SOL_SOCKET, socket.SO_REUSEADDR, 1)
                listener.bind(("127.0.0.1", port))
                listener.setsockopt(socket.SOL_SOCKET, socket.SO_REUSEADDR, 0)
        except OSError:
            raise inference.InferenceError("address_unavailable") from None
        yield listener


async def serve(tokens, minutes, long_context, notify, *, way="vllm", dflash=llamacpp.DFLASH):
    if "GPU_GLIMMER_CONFIG" in os.environ:
        raise inference.InferenceError("local_only")
    with loopback() as listener:
        await serve_bound(listener, tokens, minutes, long_context, notify, way=way, dflash=dflash)


async def serve_bound(
    listener, tokens, minutes, long_context, notify, *, way="vllm", dflash=llamacpp.DFLASH
):
    if service.CHECKPOINT != inference.MODEL or (long_context and len(tokens) != 1):
        raise inference.InferenceError("unsupported_profile")
    stop = asyncio.Event()
    if way == "llama":
        if long_context:
            raise inference.InferenceError("unsupported_profile")
        session = llamacpp.worker(dflash=dflash, stop=stop)
        generate = llamacpp.generate
        release_seconds = llamacpp.RELEASE_SECONDS
        identity = {
            "checkpoint": llamacpp.MODEL,
            "profile": llamacpp.PROFILE,
            "speculative": llamacpp.SPECULATIVE if dflash else 0,
        }
        label = f"{ENGINES[way]}, DFlash-2 {'an' if dflash else 'aus'}"
    else:
        session = inference.worker(inference.standard_profile(), local_long=long_context)
        generate, release_seconds, identity, label = None, None, {}, ENGINES[way]
    loop = asyncio.get_running_loop()
    loop.add_signal_handler(signal.SIGTERM, stop.set)
    try:
        notify(
            "Glimmer wird mit den vorhandenen Modelldateien auf diesem Rechner geladen. "
            f"Betriebsweg {label}."
        )
        async with session as engine:
            # Startup is synchronous. Dispatch pending stop callbacks before
            # opening the socket and check again after asynchronous setup.
            await asyncio.sleep(0)
            if stop.is_set():
                return
            if not inference.available(engine):
                raise inference.InferenceError("unavailable")
            if way == "llama":
                context = engine.context
            else:
                context = engine.vllm_config.model_config.max_model_len
            until = loop.time() + minutes * 60
            generation = Generation(engine, generate, release_seconds)
            app = service.application(
                tokens,
                generation,
                context=context,
                deadline=until,
                stop=stop,
                **identity,
            )
            app.on_shutdown.append(generation.drain)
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
                # Accepted connections inherit this. Their remains must not
                # block the next start. Listening keeps the address exclusive.
                listener.setsockopt(socket.SOL_SOCKET, socket.SO_REUSEADDR, 1)
                site = web.SockSite(runner, listener)
                await site.start()
                if stop.is_set():
                    return
                if not inference.available(engine):
                    raise inference.InferenceError("unavailable")
                notify(
                    f"Glimmer ist für {minutes} Minuten bereit. Betriebsweg {label}. "
                    f"Kontext inklusive Antwort {context} Token. Beenden mit Strg+C."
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
                if not inference.available(engine):
                    raise inference.InferenceError("unavailable")
    finally:
        loop.remove_signal_handler(signal.SIGTERM)


def alternative(options, code):
    """Name the other way when this card suits it. It is only a hint, nothing is switched."""
    if options.long_context or code not in (
        "unsupported_device",
        "unsupported_runtime",
        "unsupported_system",
        "insufficient_vram",
    ):
        return ""
    try:
        if options.engine == "llama":
            if code == "insufficient_vram" and options.dflash:
                try:
                    llamacpp.device_profile(False)
                    return (
                        " Ohne DFlash-2 reicht der freie Speicher auf dieser Karte (--no-dflash)."
                    )
                except inference.InferenceError:
                    pass
            _, _, capability, total, free = llamacpp.query()
            total, free = total * llamacpp.MIB, free * llamacpp.MIB
            if not inference.supported(capability):
                return ""
            budget = min(30 * inference.GIB, free - inference.memory_reserve(total))
            inference.memory_guard(free, total, budget / total, inference.STANDARD)
            return f" Nach Kartenfamilie und Speicher kommt der Weg {ENGINES['vllm']} infrage (--engine vllm)."
        try:
            name, _, _ = llamacpp.device_profile(llamacpp.DFLASH)
            return f" Zu dieser Karte ({name}) passt der Weg {ENGINES['llama']}. {llama_setup(llamacpp.DFLASH)}"
        except inference.InferenceError as error:
            if str(error) != "insufficient_vram" or not llamacpp.DFLASH:
                return ""
        name, _, _ = llamacpp.device_profile(False)
    except inference.InferenceError:
        return ""
    return (
        f" Zu dieser Karte ({name}) passt der Weg {ENGINES['llama']} ohne DFlash-2. "
        f"{llama_setup(False)}"
    )


def check_device(options, notify):
    if "GPU_GLIMMER_CONFIG" in os.environ:
        raise inference.InferenceError("local_only")
    if options.engine == "llama":
        name, _, free = llamacpp.device_profile(options.dflash)
        notify(
            f"Vorprüfung für {ENGINES['llama']} bestanden, DFlash-2 {'an' if options.dflash else 'aus'}. "
            f"{name}, {free / 1024:.2f} GiB frei. Kontext {llamacpp.CONTEXT} Token. "
            "Kein Modell geladen. Der tatsächliche Bedarf wird beim Start geprüft."
        )
        return
    inference.offline()
    context = inference.LONG if options.long_context else inference.STANDARD
    free, total, fraction = inference.device_profile(inference.standard_profile(), context)
    notify(
        f"Vorprüfung für {ENGINES['vllm']} und {context} Token bestanden. "
        f"{free / inference.GIB:.2f} GiB frei, "
        f"{total * fraction / inference.GIB:.2f} GiB vorgesehen. Kein Modell geladen. "
        "Der tatsächliche Bedarf wird beim Start geprüft."
    )


MESSAGES = {
    "unsupported_device": "Für dieses Profil wird eine NVIDIA-Karte mit Compute Capability 10.x, 12.0 oder 12.1 benötigt.",
    "address_unavailable": "Der lokale Anschluss ist belegt oder nicht erreichbar.",
    "unavailable": "Das lokale Glimmer-Modell ist ausgefallen. Bitte den Dienst neu starten.",
    "missing_model": "Bitte die vorhandenen Glimmer-Dateien mit prepare.py prüfen.",
    "unsupported_runtime": "Bitte die Versionen der Laufzeit und die Rechenkerne aus „vllm download-kernels“ prüfen.",
    "unsupported_profile": "Modell oder Speicherprofil stimmt nicht.",
    "shutdown_failed": "Das reguläre Beenden des Modellprozesses ist nicht bestätigt. Bitte Prozesse und Grafikspeicher prüfen.",
    "insufficient_vram": "Zu wenig freier Grafikspeicher für dieses Profil.",
    "local_only": "Der Dienst darf nur auf dem lokalen Zielrechner gestartet werden.",
}
LLAMA_MESSAGES = {
    "unsupported_system": (
        "Das System ist zu alt für die feste llama.cpp-Laufzeit. "
        f"Nötig sind mindestens glibc {llamacpp.GLIBC[0]}.{llamacpp.GLIBC[1]} "
        f"und {llamacpp.GLIBCXX} (zum Beispiel ab Ubuntu 24.04 oder Debian 13)."
    ),
    "unsupported_device": "Für diesen Weg wird eine NVIDIA-Karte mit Compute Capability ab 7.5 und das Programm nvidia-smi benötigt.",
    "unsupported_driver": f"Der NVIDIA-Treiber ist zu alt. Nötig ist Version {llamacpp.DRIVER} oder neuer.",
    "multiple_devices": "Mehrere Grafikkarten gefunden. Bitte eine mit CUDA_VISIBLE_DEVICES und ihrer Nummer aus nvidia-smi auswählen.",
    "unsupported_profile": "Modell oder DFlash-2 ließ sich nicht wie vorgesehen laden. Ist DFlash-2 an, versuch es mit „--no-dflash“.",
    "missing_model": "Modell oder Laufzeit fehlt oder ist verändert.",
    "startup_failed": (
        "llama-server konnte nicht gestartet werden. "
        "Bitte Systembibliotheken (glibc, libstdc++, OpenSSL 3, zlib, zstd, libgomp) "
        "und NVIDIA-Treiber prüfen."
    ),
}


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
    parser.add_argument(
        "--check-device",
        action="store_true",
        help="Nur den lokalen Grafikprozessor und den verfügbaren Speicher prüfen.",
    )
    parser.add_argument(
        "--engine",
        choices=tuple(ENGINES),
        default="vllm",
        help="Betriebsweg. vllm braucht eine Blackwell-Karte mit mehr als 24 GB, llama läuft auch auf älteren Karten (Vorgabe vllm).",
    )
    parser.add_argument(
        "--dflash",
        action=argparse.BooleanOptionalAction,
        help="Nur mit --engine llama. DFlash-2 zum Beschleunigen an- oder abschalten (Vorgabe an).",
    )
    options = parser.parse_args()
    if options.engine == "llama" and options.long_context:
        parser.error("Der lange Kontext ist nur mit --engine vllm möglich.")
    if options.engine != "llama" and options.dflash is not None:
        parser.error("--dflash gilt nur mit --engine llama. Mit vLLM ist DFlash-2 immer an.")
    if options.dflash is None:
        options.dflash = llamacpp.DFLASH if options.engine == "llama" else False
    projects = dict.fromkeys(options.project or ["jobfainder"])
    if options.long_context and len(projects) != 1:
        parser.error("Für den Langkontext genau ein Projekt auswählen.")
    if options.minutes * 60 < service.MIN_PROBE_SECONDS or options.minutes > 60:
        parser.error("Für die Verbindungsprobe und erste Auswertung 4 bis 60 Minuten wählen.")
    tokens = None if options.check_device else credentials(projects)
    with private_output() as notify:
        try:
            if options.check_device:
                check_device(options, notify)
                return 0
            asyncio.run(
                serve(
                    tokens,
                    options.minutes,
                    options.long_context,
                    notify,
                    way=options.engine,
                    dflash=options.dflash,
                )
            )
        except KeyboardInterrupt:
            if options.check_device:
                notify("Vorprüfung abgebrochen. Kein Modell geladen.")
                return 130
        except inference.InferenceError as error:
            messages = MESSAGES | (LLAMA_MESSAGES if options.engine == "llama" else {})
            code = str(error)
            tip = (
                " " + llama_setup(options.dflash)
                if options.engine == "llama" and code == "missing_model"
                else alternative(options, code)
            )
            notify(messages.get(code, "Glimmer konnte nicht geladen werden.") + tip)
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
