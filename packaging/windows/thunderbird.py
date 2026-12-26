"""Check an actual JobFINDER EML in Thunderbird on a disposable Windows CI runner."""

import base64
import hashlib
import json
import os
from pathlib import Path
import socket
import subprocess
import tempfile
import time
import urllib.request

from check_mail import ROOT, export

# win64/de entry in https://archive.mozilla.org/pub/thunderbird/releases/162.0/SHA512SUMS
SETUP = ("https://download-installer.cdn.mozilla.net/pub/thunderbird/releases/162.0/"
         "win64/de/Thunderbird%20Setup%20162.0.exe")
SHA512 = ("41d6fc799622e1b8a2fe307c1b14ee5cead0010a41974d9e4ef8e685fe5ee160"
          "72082f46bebc6be00585e3e1eb325ed999f839f9ff7f293720f8cbb11b09e627")


def unpack(directory: Path) -> Path:
    archive = directory / "setup.exe"
    with urllib.request.urlopen(SETUP, timeout=90) as response:
        archive.write_bytes(response.read())
    with archive.open("rb") as stream:
        if hashlib.file_digest(stream, "sha512").hexdigest() != SHA512:
            raise RuntimeError("Unexpected Thunderbird installer")
    subprocess.run(["7z", "x", str(archive), "core/*", "-r"], cwd=directory, check=True)
    return directory / "core" / "thunderbird.exe"


def make_profile(directory: Path) -> Path:
    profile = directory / "profile"
    profile.mkdir()
    # Synthetic local identity for the compose window. No credentials or outbound server.
    prefs = {
        "marionette.port": 0,
        "mail.shell.checkDefaultClient": False,
        "mailnews.start_page.enabled": False,
        "mail.offline.startup_state": 3,
        "mail.accountmanager.accounts": "account1,account2",
        "mail.accountmanager.localfoldersserver": "server1",
        "mail.accountmanager.defaultaccount": "account2",
        "mail.account.account1.server": "server1",
        "mail.server.server1.hostname": "Local Folders",
        "mail.server.server1.type": "none",
        "mail.server.server1.userName": "nobody",
        "mail.account.account2.server": "server2",
        "mail.account.account2.identities": "id1",
        "mail.server.server2.hostname": "localhost",
        "mail.server.server2.type": "pop3",
        "mail.server.server2.userName": "lea",
        "mail.server.server2.login_at_startup": False,
        "mail.server.server2.check_new_mail": False,
        "mail.identity.id1.fullName": "Lea Müller",
        "mail.identity.id1.useremail": "lea@example.org",
        "network.proxy.type": 1,
        "network.proxy.http": "127.0.0.1",
        "network.proxy.http_port": 9,
        "network.proxy.ssl": "127.0.0.1",
        "network.proxy.ssl_port": 9,
        "app.update.auto": False,
        "datareporting.policy.dataSubmissionEnabled": False,
        "toolkit.telemetry.enabled": False,
    }
    (profile / "user.js").write_text(
        "".join(f'user_pref("{key}", {json.dumps(value)});\n' for key, value in prefs.items()),
        encoding="utf-8",
    )
    return profile


# Read only the compose window. Thunderbird initializes the editor asynchronously.
READ = """
const w = Services.wm.getMostRecentWindow("msgcompose");
if (!w?.gMsgCompose?.editor?.document?.body) return null;
const d = w.document;
return [
    Services.io.offline,
    w.gMsgCompose.compFields.to,
    d.getElementById("msgSubject").value,
    w.gMsgCompose.editor.document.body.innerText.trim(),
    Array.from(d.getElementById("attachmentBucket").children, item => item.attachment?.name)
];
"""
CAPTURE = """
const done = arguments[arguments.length - 1];
const w = Services.wm.getMostRecentWindow("msgcompose");
w.browsingContext.currentWindowGlobal.drawSnapshot(null, 1, "white").then(image => {
    const canvas = w.document.createElementNS("http://www.w3.org/1999/xhtml", "canvas");
    canvas.width = image.width;
    canvas.height = image.height;
    canvas.getContext("2d").drawImage(image, 0, 0);
    done(canvas.toDataURL());
}).catch(() => done(null));
"""


def inspect_window(connection: socket.socket, profile: Path) -> bytes:
    # Marionette v3 uses length-prefixed UTF-8 JSON with one response per command.
    reader = connection.makefile("rb")

    def read():
        size = b""
        while (byte := reader.read(1)) != b":":
            if not byte.isdigit() or len(size) >= 8:
                raise RuntimeError("Invalid Marionette frame")
            size += byte
        return json.loads(reader.read(int(size)))

    def command(name, **params):
        payload = json.dumps([0, 1, name, params]).encode()
        connection.sendall(str(len(payload)).encode() + b":" + payload)
        kind, number, error, result = read()
        if (kind, number) != (1, 1) or error:
            raise RuntimeError(f"{name} failed: {error}")
        return result

    if read().get("marionetteProtocol") != 3:
        raise RuntimeError("Unexpected Marionette protocol")
    session = command("WebDriver:NewSession", capabilities={"alwaysMatch": {}})
    caps = session["capabilities"]
    if caps["browserName"] != "thunderbird" or not profile.samefile(caps["moz:profile"]):
        raise RuntimeError("Not the disposable Thunderbird profile")
    command("Marionette:SetContext", value="chrome")
    expected = [
        True,
        "team@example.org",
        "Bewerbung für die Prüftechnik in Köln und Düsseldorf – Lea Müller",
        "Guten Tag,\n\nanbei meine Unterlagen.\n\nViele Grüße\nLea Müller",
        ["Bewerbung_Mueller.pdf"],
    ]
    for _ in range(120):
        actual = command("WebDriver:ExecuteScript", script=READ, args=[])["value"]
        if actual == expected:
            break
        time.sleep(0.5)
    else:
        raise RuntimeError("The offline compose window did not show the expected message")
    data = command("WebDriver:ExecuteAsyncScript", script=CAPTURE, args=[])["value"]
    command("Marionette:Quit", flags=["eForceQuit"])
    image = base64.b64decode(data.removeprefix("data:image/png;base64,"), validate=True)
    if not image.startswith(b"\x89PNG\r\n\x1a\n") or len(image) < 5000:
        raise RuntimeError("Missing or blank Thunderbird screenshot")
    print(f"Thunderbird {caps['browserVersion']} showed the complete offline draft")
    return image


def exercise(program: Path, profile: Path, draft: Path) -> bytes:
    # The privileged UI test interface is limited to loopback in this throwaway VM.
    env = dict(os.environ, MOZ_HEADLESS="1", MOZ_REMOTE_ALLOW_SYSTEM_ACCESS="1")
    args = [program, "-headless", "-no-remote", "-offline", "-profile", profile, "--marionette", draft]
    with subprocess.Popen(args, env=env) as process:
        try:
            active = profile / "MarionetteActivePort"
            for _ in range(120):
                if active.exists() and active.read_text().strip().isdigit():
                    break
                time.sleep(0.25)
            else:
                raise RuntimeError("Thunderbird did not start Marionette")
            with socket.create_connection(("127.0.0.1", int(active.read_text())), timeout=45) as sock:
                image = inspect_window(sock, profile)
            process.wait(timeout=20)
            return image
        finally:
            if process.poll() is None:
                process.kill()


def main() -> None:
    if os.name != "nt" or os.environ.get("RUNNER_ENVIRONMENT") != "github-hosted":
        raise RuntimeError("Requires a clean GitHub-hosted Windows runner")
    with tempfile.TemporaryDirectory(prefix="jobfinder-tb-") as root:
        directory = Path(root)
        draft = export(directory, None)
        program = unpack(directory)
        image = exercise(program, make_profile(directory), draft)
        (ROOT / "target" / "thunderbird.png").write_bytes(image)


if __name__ == "__main__":
    main()
