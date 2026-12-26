"""Generate JobFINDER's fictitious draft and optionally open it in a fresh Thunderbird profile."""

import argparse
import os
import subprocess
import sys
import tempfile
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
TEST = "documents::tests::external_documents"


def export(directory: Path, binary: Path | None) -> Path:
    # Let the Rust test create and validate a new sample. Never accept a path to an existing mail.
    command = [str(binary.resolve())] if binary else ["cargo", "test", "--offline", "--locked", "--"]
    env = dict(os.environ, JOBFINDER_KEEP_DOCUMENTS="1")
    env.update(dict.fromkeys(("TMP", "TEMP", "TMPDIR"), str(directory)))
    env["PATH"] = str(Path(sys.executable).parent) + os.pathsep + env["PATH"]
    subprocess.run([*command, "--ignored", "--exact", TEST, "--nocapture"], cwd=ROOT, env=env, check=True)
    drafts = list(directory.glob("*/Bewerbung.eml"))
    if len(drafts) != 1:
        raise RuntimeError("Kein eindeutiger Testexport. Bitte das aktuelle Testprogramm verwenden.")
    return drafts[0]


def thunderbird(program: Path, draft: Path, directory: Path) -> None:
    profile = directory / "Thunderbird"
    profile.mkdir()
    (profile / "user.js").write_text(
        'user_pref("mail.shell.checkDefaultClient", false);\n'
        'user_pref("mailnews.start_page.enabled", false);\n'
        'user_pref("mail.offline.startup_state", 3);\n',
        encoding="utf-8",
    )
    subprocess.run(
        [str(program), "-no-remote", "-offline", "-profile", str(profile), str(draft)],
        check=True,
    )


def main() -> None:
    parser = argparse.ArgumentParser(description="Lokaler EML-Test mit fiktiven Daten ohne Versand")
    parser.add_argument("--test-binary", type=Path, help="Bereits kompilierte Rust-Testdatei")
    mode = parser.add_mutually_exclusive_group()
    mode.add_argument("--check-only", action="store_true", help="Nur Dateiprüfung, kein Fenster")
    mode.add_argument("--thunderbird", type=Path, help="Vollständiger Pfad zu thunderbird.exe")
    args = parser.parse_args()
    program = args.thunderbird
    if program and (
        sys.platform != "win32"
        or not program.is_absolute()
        or program.name.lower() != "thunderbird.exe"
        or not program.is_file()
    ):
        parser.error("Bitte unter Windows den vollständigen Pfad zur installierten thunderbird.exe angeben.")
    with tempfile.TemporaryDirectory(prefix="jobfinder-mail-") as temp:
        directory = Path(temp).resolve()
        draft = export(directory, args.test_binary)
        if args.check_only:
            return

        print(f"Testentwurf in {draft}")
        print(
            "Nur offline prüfen. Keine Konten einrichten. Weder senden noch später senden.\n"
            "Bearbeitbar? Empfänger team@example.org, Betreff mit Köln und Düsseldorf,\n"
            "Grußformel Viele Grüße, eine Anlage Bewerbung_Mueller.pdf mit vier Seiten.\n"
            "Nach der Sichtprüfung alle Testfenster schließen und Änderungen verwerfen.",
            flush=True,
        )
        if program:
            thunderbird(program, draft, directory)
        else:
            input("Manuell über „Öffnen mit“ prüfen. Erst danach mit Enter die Testdateien löschen. ")


if __name__ == "__main__":
    main()
