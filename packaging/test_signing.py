"""Offline tests. No real signing tools, identities or network access."""

import ast
import hashlib
import json
import os
import re
import shutil
import subprocess
import tempfile
import unittest
from pathlib import Path
from unittest.mock import patch

import audit_backport
import bundle
import signing

CERT = "ab" * 20


class SigningTests(unittest.TestCase):
    def setUp(self):
        temp = tempfile.TemporaryDirectory()
        self.addCleanup(temp.cleanup)
        self.root = Path(temp.name)
        self.dist = self.root / "dist"
        self.dist.mkdir()
        self.enterContext(patch.dict(os.environ, {}, clear=True))

    def test_explicit_config_never_falls_back(self):
        self.assertEqual(signing.configuration(), signing.Signing())
        for platform, env in (
            ("linux", {signing.WINDOWS: CERT}),
            ("win32", {signing.WINDOWS: ""}),
            ("win32", {signing.WINDOWS: "file.pfx"}),
            ("darwin", {signing.MAC: "-"}),
            ("darwin", {signing.NOTARY: "local"}),
            ("darwin", {signing.MAC: CERT, signing.NOTARY: "--help"}),
        ):
            with patch.object(signing.sys, "platform", platform), patch.dict(os.environ, env):
                with self.assertRaises(ValueError):
                    signing.configuration()

    def test_tool_error_does_not_log_command_or_output(self):
        failure = subprocess.CompletedProcess([], 1, b"private", b"private")
        with patch("subprocess.run", return_value=failure), self.assertRaises(RuntimeError) as err:
            signing.run("Notarize", "xcrun", "private")
        self.assertNotIn("private", str(err.exception))

    def test_ad_hoc_without_upload(self):
        with patch("signing.run") as run:
            signing.sign_mac(self.root, None)
            signing.verify_mac(self.root, None)
        self.assertEqual(len(run.call_args_list), 2)
        self.assertIn("-", run.call_args_list[0].args)
        self.assertIn("--strict", run.call_args_list[1].args)

    def test_notary_must_accept_before_stapling(self):
        for result in (b'{"status":"Invalid"}', b'{"status":"In Progress"}', b"bad"):
            with patch("signing.run", return_value=result) as run, self.assertRaises(RuntimeError):
                signing.notarize(self.root, "local")
            self.assertEqual(len(run.call_args_list), 2)

    def prepare(self, windows):
        exe = "jobfinder.exe" if windows else "jobfinder"
        sidecar = "jobfinder-searxng.exe" if windows else "jobfinder-searxng"
        for path in (self.root / "target/release" / exe, self.dist / "searxng" / sidecar):
            path.parent.mkdir(parents=True)
            path.write_bytes(bytes.fromhex("cffaedfe"))
        service = (f"{bundle.SERVICE}/{name}" for name in ("README.md", *bundle.SERVICE_FILES))
        for name in ("LICENSE", "packaging/geonames.txt", *(f"docs/{name}" for name in bundle.GUIDES), *service):
            (self.root / name).parent.mkdir(parents=True, exist_ok=True)
            (self.root / name).touch()
        self.enterContext(patch.multiple(
            bundle, WINDOWS=windows, MAC=not windows, EXE=exe, DIST=self.dist, ROOT=self.root,
        ))
        self.enterContext(patch.object(bundle, "check_search"))
        self.enterContext(patch.object(bundle, "check_resources"))
        self.enterContext(patch.object(bundle.platform, "system", return_value="Windows" if windows else "Darwin"))
        self.enterContext(patch.object(bundle.platform, "machine", return_value="Test"))

        def licenses(path):
            path.mkdir()
            (path / "rust-crates.txt").touch()

        self.enterContext(patch.object(bundle, "rust_licenses", licenses))
        self.enterContext(patch.object(signing.sys, "platform", "win32" if windows else "darwin"))
        os.environ[signing.WINDOWS if windows else signing.MAC] = CERT

    def test_pdf_font_license_in_all_packages(self):
        self.prepare(False)
        license_text = bundle.FONT_LICENSE.read_bytes()
        self.assertIn(b"The Carlito Project Authors", license_text)
        self.assertIn(b"SIL OPEN FONT LICENSE Version 1.1", license_text)
        for platform in ("linux", "windows", "mac"):
            with self.subTest(platform=platform), patch.multiple(
                bundle, WINDOWS=platform == "windows", MAC=platform == "mac",
            ), patch("signing.run"), patch.object(Path, "symlink_to"):
                product = bundle.assemble(self.root / platform, signing.Signing())
                data = product / "Contents/Resources" if platform == "mac" else product
                self.assertEqual((data / "licenses/Carlito-OFL.txt").read_bytes(), license_text)

    def test_only_the_reviewed_upstream_findings_are_covered_by_the_linux_patches(self):
        def report(*entries):
            return {
                "warnings": {},
                "vulnerabilities": {
                    "count": len(entries),
                    "list": [
                        {"package": {"name": name, "version": version}, "advisory": {"id": item}}
                        for name, version, item in entries
                    ],
                },
            }

        known = [
            ("zbus", "4.4.0", "RUSTSEC-2026-0724"),
            ("zbus", "4.4.0", "RUSTSEC-2026-0740"),
            ("zvariant", "4.2.0", "RUSTSEC-2026-0741"),
        ]
        audit_backport.check_report(1, report(*known))
        audit_backport.check_report(1, report(*reversed(known)))
        withdrawn = report(*known)
        withdrawn["warnings"]["yanked"] = [{"package": {"name": "zbus"}}]
        with self.assertRaises(RuntimeError):
            audit_backport.check_report(1, withdrawn)
        unsound, unmaintained = report(*known), report(*known)
        unsound["warnings"]["unsound"] = [{"package": {"name": "zvariant"}}]
        unmaintained["warnings"]["unmaintained"] = [{"package": {"name": "zvariant"}}]
        audit_backport.check_report(1, unmaintained)
        with self.assertRaises(RuntimeError):
            audit_backport.check_report(1, unsound)
        with self.assertRaises(RuntimeError):
            audit_backport.check_report(1, report(*known), "error: couldn't check if the package is yanked")
        new = ("zbus", "4.4.0", "new")
        miscounted = report(*known)
        miscounted["vulnerabilities"]["count"] += 1
        with self.assertRaises(RuntimeError):
            audit_backport.check_report(1, miscounted)
        cases = [(0, []), (0, known), (2, known), (1, [new]), (1, [*known, new])]
        # Each of them has to be there, once, and for the reviewed package and version.
        for index, (name, version, item) in enumerate(known):
            others = known[:index] + known[index + 1:]
            cases += [(1, others), (1, [*others, new]), (1, [*known, known[index]])]
            cases += [(1, [*others, (name, "9.9.9", item)]), (1, [*others, ("other", version, item)])]
        for status, findings in cases:
            with self.subTest(status=status, findings=findings), self.assertRaises(RuntimeError):
                audit_backport.check_report(status, report(*findings))

    def test_changed_versions_or_sources_of_local_libraries_need_a_review(self):
        audit_backport.check_source()
        for name, (version, digest) in audit_backport.REVIEWED.items():
            base, suffix = version.split("+")
            for changed in [
                {name: (version, "0" * 64)}, {name: (f"{base}+{suffix}0", digest)}, {"other": ("1", digest)},
            ]:
                with (
                    self.subTest(name=name, changed=changed),
                    patch.dict(audit_backport.REVIEWED, changed),
                    self.assertRaises(RuntimeError),
                ):
                    audit_backport.check_source()

    def test_local_library_keeps_its_notice_license_and_build_revision(self):
        for name, (version, _) in audit_backport.REVIEWED.items():
            with self.subTest(name=name):
                self.check_local_license(name, version)

    def check_local_license(self, name, version):
        crate = bundle.ROOT / "vendor" / name
        app = {"id": "app", "name": "jobfinder", "version": "0", "source": None}
        local = {
            "id": "backport", "name": name, "version": version,
            "source": None, "license": "MIT", "manifest_path": str(crate / "Cargo.toml"),
        }
        metadata = {
            "resolve": {"root": "app", "nodes": [
                {"id": "app", "deps": [{"pkg": "backport", "dep_kinds": [{"kind": None}]}]},
                {"id": "backport", "deps": []},
            ]},
            "packages": [app, local],
        }
        std = self.root / "share/doc/rust"
        std.mkdir(parents=True, exist_ok=True)
        (std / "COPYRIGHT-library.html").touch()
        os.environ["GITHUB_SHA"] = "ab" * 20
        responses = ["host: test", json.dumps(metadata), str(self.root)]
        with patch.object(bundle, "rust", side_effect=responses):
            bundle.rust_licenses(self.dist / name)
        packaged = (self.dist / name / "rust-crates.txt").read_text("utf-8")
        self.assertIn(f"/tree/{os.environ['GITHUB_SHA']}/vendor/{name}", packaged)
        self.assertNotIn(f"crates.io/crates/{name}/{version}", packaged)
        self.assertNotIn(str(bundle.ROOT), packaged)
        for notice in ("LICENSE", "NOTICE"):
            self.assertIn((crate / notice).read_text("utf-8").strip(), packaged)

    def test_ui_font_notices_in_rust_licenses(self):
        crate = self.root / "epaint_default_fonts"
        fonts = crate / "fonts"
        fonts.mkdir(parents=True)
        notices = {
            "Hack-Regular.txt": "Source Foundry Authors\nBitstream Vera License",
            "emoji-icon-font-mit-license.txt": "MIT License\nJohn Slegers",
            "OFL.txt": "SIL Open Font License",
            "UFL.txt": "Ubuntu Font Licence",
        }
        for filename, text in notices.items():
            (fonts / filename).write_text(text, encoding="utf-8")
        (fonts / "Hack-Regular.ttf").write_bytes(b"binary font")
        (crate / "LICENSE").write_text("crate notice", encoding="utf-8")
        metadata = {
            "resolve": {"root": "app", "nodes": [
                {"id": "app", "deps": [{"pkg": "fonts", "dep_kinds": [{"kind": None}]}]},
                {"id": "fonts", "deps": []},
            ]},
            "packages": [{
                "id": "fonts", "name": crate.name, "version": "0.0.0", "source": "registry",
                "manifest_path": str(crate / "Cargo.toml"), "license": "MIT",
            }],
        }
        std = self.root / "share/doc/rust"
        std.mkdir(parents=True)
        (std / "COPYRIGHT-library.html").touch()
        responses = ["host: test", json.dumps(metadata), str(self.root)]
        with patch.object(bundle, "rust", side_effect=responses):
            bundle.rust_licenses(self.dist / "licenses")
        packaged = (self.dist / "licenses/rust-crates.txt").read_text("utf-8")
        self.assertIn("crate notice", packaged)
        self.assertNotIn("binary font", packaged)
        for filename, text in notices.items():
            with self.subTest(filename=filename):
                self.assertEqual(packaged.count(text), 1)

        (fonts / "Hack-Regular.txt").unlink()
        with patch.object(bundle, "rust", side_effect=responses), self.assertRaises(FileNotFoundError):
            bundle.rust_licenses(self.dist / "incomplete")
        self.assertFalse((self.dist / "incomplete/rust-crates.txt").exists())

    def test_windows_verifies_both_executables_after_extraction(self):
        self.prepare(True)
        with patch("signing.run") as run:
            bundle.main()
        commands = [c.args for c in run.call_args_list]
        self.assertEqual([c[2] for c in commands], ["sign", "verify"] * 2 + ["verify"] * 2)
        self.assertEqual([c[-1].name for c in commands[-2:]], ["jobfinder.exe", "jobfinder-searxng.exe"])
        self.assertNotEqual(commands[-1][-1], commands[3][-1])
        archive, = self.dist.glob("*-signed.zip")
        self.assertEqual(
            Path(str(archive) + ".sha256").read_text().split()[0],
            hashlib.sha256(archive.read_bytes()).hexdigest(),
        )

    def test_packaged_guides_have_working_relative_links(self):
        os.environ["GITHUB_SHA"] = "a" * 40
        pinned = f"https://github.com/justStellaxo/Job-FAInder/blob/{'a' * 40}/"
        for platform in ("linux", "windows", "mac"):
            data = self.dist / platform
            data.mkdir()
            with self.subTest(platform=platform), patch.multiple(
                bundle, WINDOWS=platform == "windows", MAC=platform == "mac",
            ):
                bundle.guides(data)
                if platform == "linux":
                    bundle.local_service(data)
                start = (data / "README.md").read_text("utf-8")
                self.assertIn("](feeds.md)", start)
                self.assertIn(f"]({pinned}docs/jobalarmpruefung.md", start)
                # Only the Linux package contains the service and its guide.
                setup = "tools/glimmer/README.md"
                self.assertIn(f"]({setup}" if platform == "linux" else f"]({pinned}{setup}", start)
                self.assertEqual((data / setup).is_file(), platform == "linux")
                for path in data.rglob("*.md"):
                    for url in re.findall(r"\]\(([^)#]+)", path.read_text("utf-8")):
                        if not url.startswith("https://"):
                            self.assertTrue((path.parent / url).is_file(), (path, url))

    def test_linux_package_contains_the_complete_unchanged_local_service_and_nothing_else(self):
        source = bundle.ROOT / bundle.SERVICE
        own = {path.stem for path in source.glob("*.py")}
        for name in bundle.SERVICE_FILES:
            tree = ast.parse((source / name).read_text("utf-8"))
            used = {alias.name for node in ast.walk(tree) if isinstance(node, ast.Import) for alias in node.names}
            used |= {node.module for node in ast.walk(tree) if isinstance(node, ast.ImportFrom)}
            missing = {f"{module}.py" for module in used & own} - set(bundle.SERVICE_FILES)
            self.assertFalse(missing, f"{name} needs {missing}")
        bundle.local_service(self.dist)
        packaged = {path.relative_to(self.dist).as_posix(): path for path in self.dist.rglob("*") if path.is_file()}
        self.assertEqual(set(packaged), {f"{bundle.SERVICE}/{name}" for name in bundle.SERVICE_FILES})
        for name, path in packaged.items():
            self.assertEqual(path.read_bytes(), (bundle.ROOT / name).read_bytes())
            if os.name != "nt":
                self.assertFalse(path.stat().st_mode & 0o111, f"{name} must not be executable")

    def test_only_the_linux_package_includes_the_local_service(self):
        self.prepare(False)
        for platform in ("linux", "windows", "mac"):
            with self.subTest(platform=platform), patch.multiple(
                bundle, WINDOWS=platform == "windows", MAC=platform == "mac",
            ), patch("signing.run"), patch.object(Path, "symlink_to"):
                product = bundle.assemble(self.root / platform, signing.Signing())
                found = {path.name for path in product.rglob("glimmer/*")}
                expected = {"README.md", *bundle.SERVICE_FILES} if platform == "linux" else set()
                self.assertEqual(found, expected)

    def test_packaged_setup_links_keep_their_anchor_and_stay_inside_the_repository(self):
        repo = self.root / "source"
        (repo / "docs").mkdir(parents=True)
        (repo / "tools").mkdir()
        (repo / "tools/setup.md").write_text("# Test", "utf-8")
        (self.root / "outside.md").touch()
        page = repo / "docs/rust-desktop.md"
        with patch.multiple(bundle, ROOT=repo, GUIDES=(page.name,), WINDOWS=True, MAC=False):
            page.write_text("[Einrichtung](../tools/setup.md#test)", "utf-8")
            bundle.guides(self.dist)
            self.assertIn("/blob/master/tools/setup.md#test)", (self.dist / "README.md").read_text("utf-8"))
            for link in ("../tools/missing.md", "../../outside.md"):
                page.write_text(f"[Einrichtung]({link})", "utf-8")
                with self.assertRaises(RuntimeError):
                    bundle.guides(self.dist)

    def test_windows_without_configuration_stays_unsigned(self):
        self.prepare(True)
        del os.environ[signing.WINDOWS]
        with patch("signing.run") as run:
            bundle.main()
        run.assert_not_called()
        self.assertTrue(list(self.dist.glob("*-Windows-Test.zip")))

    @unittest.skipIf(os.name == "nt", "macOS bundle needs symlinks")
    def test_mac_without_configuration_keeps_tarball(self):
        self.prepare(False)
        del os.environ[signing.MAC]
        with patch("signing.run") as run:
            bundle.main()
        self.assertTrue(list(self.dist.glob("*-Darwin-Test.tar.gz")))
        self.assertEqual([c.args[1] for c in run.call_args_list], ["codesign", "codesign"])

    def test_no_archive_after_verification_failure(self):
        self.prepare(True)
        with patch("signing.run", side_effect=[None] * 5 + [RuntimeError()]):
            with self.assertRaises(RuntimeError):
                bundle.main()
        self.assertFalse(list(self.dist.glob("JobFINDER-*")))

    @unittest.skipIf(os.name == "nt", "macOS bundle needs symlinks")
    def test_nested_code_then_app_then_notary_then_final_archive(self):
        self.prepare(False)
        os.environ[signing.NOTARY] = "test-profile"
        root = self.dist / "searxng"
        lib = root / "_internal/Python.framework/Python"
        lib.parent.mkdir(parents=True)
        lib.write_bytes(bytes.fromhex("cafebabe"))
        (root / "alias").symlink_to(lib.relative_to(root))
        (root / "settings").write_text("data")

        def fake(step, tool, *args):
            if tool == "ditto" and "-c" in args:
                args[-1].write_bytes(b"test")
            elif tool == "ditto":
                shutil.copytree(args[-1].parent / "JobFINDER.app", args[-1] / "JobFINDER.app", symlinks=True)
            return b'{"status":"Accepted"}'

        with patch("signing.run", side_effect=fake) as run:
            bundle.main()
        commands = [c.args for c in run.call_args_list]
        signed = [c for c in commands if "--sign" in c]
        self.assertEqual(
            [c[-1].name for c in signed],
            ["Python", "Python.framework", "jobfinder-searxng", "JobFINDER.app"],
        )
        self.assertTrue(all("--timestamp" in c and "runtime" in c and "--deep" not in c for c in signed))
        self.assertEqual([c[3] for c in commands if c[1] == "xcrun"], ["submit", "staple", "validate", "validate"])
        self.assertEqual(commands[-1][-1].parent.name, "check")
        self.assertTrue(list(self.dist.glob("*-notarized.zip")))


if __name__ == "__main__":
    unittest.main()
