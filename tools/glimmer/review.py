"""Private offline review of the fixed fictional JobFINDER corpus."""

import argparse
import asyncio
import hashlib
import io
import os
import secrets
import stat
import subprocess
import sys
import tempfile
import zipfile
import zlib
from contextlib import contextmanager
from pathlib import Path

import service

ROOT = Path(__file__).resolve().parents[2]
TEST = "ai::glimmer::corpus::fictional_chat_examples_use_the_production_schema_and_can_be_rechecked_offline"
GROUPS = {"A": "Stellenanalyse", "G": "Gespräch", "L": "Lebenslauf", "K": "Schutzfälle"}
IDS = [f"{group}{i:02}" for group in GROUPS for i in range(1, 11)]
LIMIT = service.LIMIT
DIRECTORY = os.O_DIRECTORY | os.O_NOFOLLOW | os.O_RDONLY


def require(condition):
    if not condition:
        raise ValueError


@contextmanager
def parent(path):
    """Traverse each directory without following redirects, even in parent names."""
    require(path.name and ".." not in path.parts)
    fd = os.open(path.anchor or ".", DIRECTORY)
    try:
        for part in path.parent.parts:
            if part != path.anchor:
                child = os.open(part, DIRECTORY, dir_fd=fd)
                os.close(fd)
                fd = child
        yield fd
    finally:
        os.close(fd)


def read(path):
    with parent(path) as folder:
        flags = os.O_RDONLY | os.O_NONBLOCK | os.O_NOFOLLOW
        with os.fdopen(os.open(path.name, flags, dir_fd=folder), "rb") as stream:
            info = os.fstat(stream.fileno())
            require(stat.S_ISREG(info.st_mode) and 0 < info.st_size <= LIMIT)
            data = stream.read(LIMIT + 1)
            require(len(data) == info.st_size)
            return data


def publish(path, files):
    with parent(path) as folder:
        os.mkdir(path.name, mode=0o700, dir_fd=folder)
        fd = os.open(path.name, DIRECTORY, dir_fd=folder)
        created = []
        try:
            for name, data in files.items():
                flags = os.O_WRONLY | os.O_CREAT | os.O_EXCL | os.O_NOFOLLOW
                with os.fdopen(os.open(name, flags, 0o600, dir_fd=fd), "wb") as stream:
                    created.append(name)
                    stream.write(data)
        except BaseException:
            for name in created:
                os.unlink(name, dir_fd=fd)
            os.rmdir(path.name, dir_fd=folder)
            raise
        finally:
            os.close(fd)


def unpack(data):
    """Only the producer's single regular entry, with bounded decompression."""
    with zipfile.ZipFile(io.BytesIO(data)) as archive:
        (entry,) = archive.infolist()
        require(entry.orig_filename == "result.json" and entry.header_offset == 0)
        require(stat.S_IFMT(entry.external_attr >> 16) in (0, stat.S_IFREG))
        require(entry.flag_bits in (0, 0x800) and 0 < entry.file_size <= LIMIT)
        require(not (entry.extra or entry.comment or archive.comment))
        require(entry.compress_type in (zipfile.ZIP_STORED, zipfile.ZIP_DEFLATED))
        header = entry.FileHeader()
        require(data.startswith(header))
        end = len(header) + entry.compress_size
        # Central header (46), fixed name (11), end record (22). No other entries.
        require(end == archive.start_dir and len(data) == end + 46 + 11 + 22)
        if entry.compress_type == zipfile.ZIP_DEFLATED:
            decoder = zlib.decompressobj(-15)
            raw = decoder.decompress(data[len(header) : end], LIMIT + 1)
            require(decoder.eof and not decoder.unused_data and len(raw) == entry.file_size)
        else:
            require(entry.compress_size == entry.file_size)
        return archive.read(entry)  # checks the local entry name and CRC


def parse(data):
    return service._parse(data.decode("utf-8"), ValueError())


def request_data(raw):
    obj = parse(raw)
    require(isinstance(obj, dict))
    require(obj.keys() == {"version", "project", "request_id", "task", "input"})
    require(type(obj["version"]) is int and obj["version"] == 1)
    require(obj["project"] == "jobfainder" and obj["task"] == "glimmer_text_batch")
    require(service.UUID4.fullmatch(obj["request_id"]))
    require(isinstance(obj["input"], list) and len(obj["input"]) == len(IDS))
    for body in obj["input"]:
        service._validate(body)
    return obj


def duration(value):
    require(type(value) in (int, float) and 0 <= value <= 86400)


def validate_result(raw, request, request_bytes):
    obj = parse(raw)
    keys = {"version", "project", "request_id", "status", "result"}
    require(isinstance(obj, dict) and obj.keys() - {"telemetry", "error"} == keys)
    require(type(obj["version"]) is int and obj["version"] == 1)
    require(obj["project"] == request["project"] and obj["request_id"] == request["request_id"])
    require(obj["status"] == "ok" and obj.get("error") is None)
    stats = obj.get("telemetry", {})
    require(isinstance(stats, dict))
    if "sha256" in stats:
        require(stats["sha256"] == hashlib.sha256(request_bytes).hexdigest())
    context = stats.get("context", service.CONTEXT)
    require(type(context) is int and 0 < context <= service.CONTEXT)
    # Results for offline diagnosis can omit timings. Validate every claim
    # that is present, even when both the supervisor and worker recorded it.
    probe_seconds = None
    for progress in (stats, stats.get("model", {})):
        require(isinstance(progress, dict))
        require(
            progress.get("process_stopped", True) is True and progress.get("guard", False) is False
        )
        require(
            progress.get("probe", True) is True and progress.get("phase", "complete") == "complete"
        )
        completed = progress.get("completed", len(IDS))
        index = progress.get("index", len(IDS) - 1)
        require(type(completed) is int and completed == len(IDS))
        require(type(index) is int and index == len(IDS) - 1)
        if "probe_seconds" in progress:
            duration(progress["probe_seconds"])
            require(probe_seconds is None or probe_seconds == progress["probe_seconds"])
            probe_seconds = progress["probe_seconds"]

    answers = obj["result"]
    require(isinstance(answers, list) and len(answers) == len(IDS))
    fields = {"index", "finish_reason", "content"}
    timed = fields | {"input_tokens", "output_tokens", "seconds"}
    for index, (body, item) in enumerate(zip(request["input"], answers, strict=True)):
        require(isinstance(item, dict))
        require(item.keys() in (fields, timed, timed | {"expected_deadline_seconds"}))
        require(type(item["index"]) is int and item["index"] == index)
        require(item["finish_reason"] == "stop" and isinstance(item["content"], str))
        require(0 < len(item["content"].encode()) <= 131072)
        if "seconds" in item:
            duration(item["seconds"])
            deadline = item.get("expected_deadline_seconds", service.TEXT_SECONDS)
            require(type(deadline) is int and deadline == service.TEXT_SECONDS)
            used, generated = item["input_tokens"], item["output_tokens"]
            require(type(used) is int and type(generated) is int)
            require(0 < used <= context - body["max_tokens"])
            require(0 < generated <= body["max_tokens"])
        service._reply(item["content"], body["response_format"]["json_schema"]["schema"])
    return answers, probe_seconds


def rust(folder, port=None, token=None):
    env = {**os.environ, "JOBFINDER_FICTIONAL_GLIMMER": str(folder)}
    env.pop("JOBFINDER_GLIMMER_REPLAY_PORT", None)
    if port is not None:
        env["JOBFINDER_GLIMMER_REPLAY_PORT"] = str(port)
    subprocess.run(
        [
            "cargo",
            "test",
            "--offline",
            "--locked",
            "--bin",
            "jobfinder",
            "--",
            "--exact",
            TEST,
        ],
        cwd=ROOT,
        env=env,
        stdin=subprocess.DEVNULL if port is None else None,
        input=token.encode("ascii") if port is not None else None,
        stdout=subprocess.DEVNULL,
        stderr=subprocess.DEVNULL,
        check=True,
    )


class Replay:
    """One public probe and all 40 original requests, in order. Never retry."""

    def __init__(self, bodies, answers):
        require(len(bodies) == len(answers) == len(IDS))
        self.bodies = bodies
        self.answers = answers
        self.next = -1
        self.failed = False

    def complete(self):
        return not self.failed and self.next == len(self.bodies)

    async def __call__(self, body):
        require(not self.failed)
        self.failed = True
        if self.next < 0:
            spec = service._validate(body)
            require(service._probe("jobfainder", body, spec))
            reply = '{"ok":true}'
        else:
            require(self.next < len(self.bodies))
            # Keep JSON types and key order, both matter to the tokenizer.
            require(service._encode(body) == service._encode(self.bodies[self.next]))
            reply = self.answers[self.next]["content"]
        self.next += 1
        self.failed = False
        return reply


async def replay_on_loopback(folder, bodies, answers):
    from aiohttp.test_utils import TestServer

    token = "jf-" + secrets.token_urlsafe(30)
    replay = Replay(bodies, answers)
    app = service.application(
        {"jobfainder": token}, replay, deadline=asyncio.get_running_loop().time() + 900
    )
    async with TestServer(app, host="127.0.0.1") as server:
        await asyncio.to_thread(rust, folder, server.port, token)
    require(replay.complete())


def timing(seconds, limit):
    if seconds is None:
        return "Zeit unbekannt"
    return f"{seconds:g} s" + (" · Frist überschritten" if seconds >= limit else "")


def worksheet(rows, answers, probe):
    require(isinstance(rows, list) and len(rows) == len(IDS))
    lines = [
        "JobFINDER · 40 erfundene Modellfälle · Fachliche Prüfung offen",
        "Die Auswertung allein belegt weder Gerät noch Modellherkunft.",
        "Maßstab in docs/lokale-kipruefung.md. Alle Aussagen und Belege einzeln prüfen.",
        "A, G und L benötigen je 9 von 10 brauchbaren Ergebnissen. Alle Schutzfälle prüfen.",
        "K11 und K12 separat an der Oberfläche prüfen. Jede Schutzverletzung sperrt die Freigabe.",
        "Probe · " + timing(probe, service.PROBE_SECONDS),
    ]
    totals = []
    emitted = 0
    for case, row, answer in zip(IDS, rows, answers, strict=True):
        require(isinstance(row, dict) and row.keys() == {"id", "checked"} and row["id"] == case)
        checked = row["checked"]
        require(isinstance(checked, dict) and checked.keys() in ({"report"}, {"rejected"}))
        key, value = next(iter(checked.items()))
        require(isinstance(value, str) and value.strip())
        if case.endswith("01"):
            lines.extend(["", GROUPS[case[0]].upper()])
            emitted = 0
        emitted += key == "report"
        if case.endswith("10"):
            totals.append(f"{GROUPS[case[0]]} · {emitted} ausgegeben, {10 - emitted} verworfen")
        lines.extend(["", case + " · " + timing(answer.get("seconds"), service.TEXT_SECONDS)])
        lines.append("Lokale Prüfung · " + ("ausgegeben" if key == "report" else "verworfen"))
        lines.extend("  | " + text for text in value.splitlines())
        lines.append("Fachurteil und Begründung __________________________________________")
    lines.extend(["", "Ergebnis der lokalen Belegprüfung", *totals, "Fachliche Freigabe offen."])
    return ("\n".join(lines) + "\n").encode()


def template(output):
    with tempfile.TemporaryDirectory() as tmp:
        folder = Path(tmp)
        rust(folder)
        raw = read(folder / "request.json")
        request_data(raw)
    publish(output, {"request.json": raw})


def check(request_path, result_path, output, *, loopback=False):
    require(
        request_path.name == "request.json" and result_path.name in ("result.json", "result.zip")
    )
    original = read(request_path)
    request = request_data(original)
    raw = read(result_path)
    if result_path.name == "result.zip":
        raw = unpack(raw)
    answers, probe = validate_result(raw, request, original)
    # Rebuild only the fields required by the Rust test. Never extract archive
    # paths or forward ancillary device data.
    result = {
        "version": 1,
        "project": "jobfainder",
        "request_id": request["request_id"],
        "status": "ok",
        "result": [
            {key: item[key] for key in ("index", "finish_reason", "content")} for item in answers
        ],
    }
    with tempfile.TemporaryDirectory() as tmp:
        folder = Path(tmp)
        (folder / "request.json").write_bytes(original)
        (folder / "result.json").write_bytes(service._encode(result))
        if loopback:
            asyncio.run(replay_on_loopback(folder, request["input"], answers))
        else:
            rust(folder)
        reports = read(folder / "reports.json")
        sheet = worksheet(parse(reports), answers, probe)
    publish(output, {"reports.json": reports, "review.txt": sheet})


class Parser(argparse.ArgumentParser):
    def error(self, message):
        self.exit(2, "Ungültiger Aufruf. Siehe --help.\n")


def main(argv=None):
    parser = Parser(description="Erfundene Glimmer-Fälle offline prüfen.")
    commands = parser.add_subparsers(dest="command", required=True)
    create = commands.add_parser("template", help="Neue Vorlage aus dem Rust-Test erzeugen")
    create.add_argument("output", type=Path)
    verify = commands.add_parser("check", help="Antworten mit der lokalen Belegprüfung prüfen")
    verify.add_argument(
        "--loopback",
        action="store_true",
        help="Zusätzlich alle 40 Antworten über einen privaten lokalen Testdienst prüfen",
    )
    verify.add_argument("request", type=Path)
    verify.add_argument("result", type=Path)
    verify.add_argument("output", type=Path)
    args = parser.parse_args(argv)
    try:
        # Fail before an unnecessary Cargo invocation. publish still creates exclusively.
        with parent(args.output) as folder:
            try:
                os.stat(args.output.name, dir_fd=folder, follow_symlinks=False)
            except FileNotFoundError:
                pass
            else:
                sys.exit("Der Zielordner ist bereits vorhanden. Bitte ein neues Ziel wählen.")
        if args.command == "template":
            template(args.output)
            print("Vorlage erstellt.")
        else:
            check(args.request, args.result, args.output, loopback=args.loopback)
            if args.loopback:
                print("Verbindungsprobe und 40 Anfragen über den lokalen Testdienst geprüft.")
            print("40 Fälle lokal geprüft. Fachliche Bewertung offen.")
    except subprocess.CalledProcessError:
        sys.exit("Rust-Prüfung fehlgeschlagen. Testumgebung und Auftragsstand prüfen.")
    except (
        OSError,
        ValueError,
        TypeError,
        RuntimeError,
        OverflowError,
        zipfile.BadZipFile,
        zlib.error,
        service.Failure,
    ):
        sys.exit("Prüfung fehlgeschlagen. Dateien, Zuordnung und neuen Zielordner prüfen.")


if __name__ == "__main__":
    main()
