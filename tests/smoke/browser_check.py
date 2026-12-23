"""Optional offline check: install playwright and Chrome, then run this file."""

import os
import socket
import subprocess
import sys
import tempfile
import time
from contextlib import contextmanager
from pathlib import Path

import httpx
from playwright.sync_api import expect, sync_playwright


@contextmanager
def server(directory, desktop=False):
    with socket.socket() as check:
        check.bind(("127.0.0.1", 0))
        port = check.getsockname()[1]
    env = {
        **os.environ,
        "JOBFINDER_PORT": str(port),
        "JOBFINDER_DATABASE_URL": "sqlite:///" + Path(directory, "smoke.db").as_posix(),
        "JOBFINDER_WINDOWS_VAULT": "false",
        "JOBFINDER_AI_ENABLED": "false",
        "JOBFINDER_LIVE_CONNECTORS_ENABLED": "false",
        "JOBFINDER_WEB_SEARCH_ENABLED": "false",
        "JOBFINDER_COMPANY_RESEARCH_WEB_ENABLED": "false",
        "JOBFINDER_RESUME_STORAGE_PATH": directory,
    }
    module = "jobfinder_desktop.main" if desktop else "jobfinder_api"
    env["JOBFINDER_DESKTOP_API_PORT"] = str(port)
    command = [sys.executable, "-m", module]
    if desktop and "--bundle" in sys.argv:
        command = [str(Path("dist/JobFINDER/JobFINDER.exe").resolve())]
    elif sys.platform == "win32":
        # Start the interpreter directly so terminate() waits for the SQLite owner.
        env["__PYVENV_LAUNCHER__"] = sys.executable
        command[0] = sys._base_executable
    if desktop:
        with socket.socket() as check:
            check.bind(("127.0.0.1", 0))
            debugging = f"127.0.0.1:{check.getsockname()[1]}"
        env["QTWEBENGINE_REMOTE_DEBUGGING"] = debugging
    process = subprocess.Popen(command, env=env)
    try:
        for _ in range(300):
            if process.poll() is not None:
                raise RuntimeError("Server exited during startup")
            try:
                with socket.create_connection(("127.0.0.1", port), timeout=0.25):
                    break
            except OSError:
                time.sleep(0.1)
        else:
            raise RuntimeError("Server startup timed out")
        if desktop:
            yield f"http://{debugging}"
        else:
            yield f"http://127.0.0.1:{port}"
    finally:
        process.terminate()
        process.wait()


def desktop_page(driver, endpoint):
    # Attach only to the temporary Qt test process, on a loopback-only port.
    browser = driver.chromium.connect_over_cdp(endpoint, timeout=10000, no_defaults=True)
    context = browser.contexts[0]
    page = context.pages[0] if context.pages else context.wait_for_event("page")
    page.wait_for_url("**/app")
    return page


def main():
    with tempfile.TemporaryDirectory() as directory, sync_playwright() as driver:
        desktop = "--desktop" in sys.argv or "--bundle" in sys.argv
        browser = None if desktop else driver.chromium.launch(channel="chrome", headless=True)
        errors = []
        with server(directory, desktop) as url:
            if desktop:
                page = desktop_page(driver, url)
                url = page.url.removesuffix("/app")
            else:
                page = browser.new_page(viewport={"width": 1440, "height": 960})
                page.goto(url)
            page.on("pageerror", lambda exc: errors.append(str(exc)))
            page.set_default_timeout(10000)
            status = page.locator("#workspace-status")
            expect(page.locator("#ai-settings-button")).to_have_text("AI off")
            page.click("#ai-settings-button")
            page.fill("#ai-model", "test-model")
            page.click("#ai-form .secondary-button")
            expect(page.locator("#ai-feedback")).to_have_text("Settings applied.")
            page.click("#ai-close")
            page.click("#boards-button")
            page.select_option("#board-provider", "arbeitnow")
            expect(page.locator("#board-id")).to_be_hidden()
            page.select_option("#board-provider", "ashby")
            expect(page.locator("#board-id")).to_have_value("Linear")
            page.click("#boards-dialog [data-close]")
            page.set_input_files(
                "#resume-file-input",
                {
                    "name": "demo.txt",
                    "mimeType": "text/plain",
                    "buffer": b"Python Backend Developer\nPython FastAPI Docker PostgreSQL\nBerlin",
                },
            )
            page.click("#profile-form button[type=submit]")
            expect(status).to_contain_text("Profile created")
            page.click("#edit-profile")
            page.fill("#edit-form [name=name]", "Berlin")
            page.click("#edit-form .primary-button")
            expect(status).to_contain_text("Profile updated")
            page.click("#library-button")
            expect(page.locator("#fact-list")).to_contain_text("Python")
            page.click("#library-dialog [data-close]")
            page.click("#run-search-button")
            expect(status).to_contain_text("Run completed")
            page.click("#open-deck")
            page.fill("#deck-size", "2")
            page.click("#deck-setup button")
            expect(page.locator("#deck-role")).to_be_visible()
            page.click("#deck-prepare")
            expect(page.locator("#deck-text")).to_contain_text("Python")
            expect(page.locator("#contact")).to_be_hidden()
            expect(page.locator("#deck-yes")).to_have_text("Shortlist →")
            page.click("#deck-skip")
            expect(page.locator("#deck-index")).to_contain_text("2 / 2")
            page.click("#deck-close")
            page.click("[data-review-action=save]")
            expect(status).to_contain_text("Review marked")
            page.click("[data-enhancement-create]")
            expect(status).to_contain_text("Resume enhancement run created")
            expect(page.locator(".suggestion-list")).to_be_visible()
            page.locator("[data-decision=approved]:enabled").first.click()
            expect(status).to_contain_text("approved")
            page.click("[data-draft-create]")
            expect(status).to_contain_text("Resume draft created")
            page.wait_for_selector(".draft-card")
            href = page.locator(".draft-card a").first.get_attribute("href")
            assert httpx.get(url + href).status_code == 200
            page.click("#tracker")
            expect(page.locator("#result-count")).to_have_text("1 tracked")
            expect(page.locator(".draft-card")).to_be_visible()
            page.fill("#review-note", "Sent Monday")
            page.select_option("#stage", "applied")
            page.click("#save-stage")
            expect(status).to_contain_text("Review marked applied")
            page.click("#run-search-button")
            expect(status).to_contain_text("Run completed")
            expect(page.locator("#results-table-body")).to_contain_text("applied")
        with server(directory, desktop) as url:
            if desktop:
                page = desktop_page(driver, url)
                url = page.url.removesuffix("/app")
                page.on("pageerror", lambda exc: errors.append(str(exc)))
            else:
                page.goto(url)
            expect(page.locator("#results-table-body")).to_contain_text("applied")
            expect(page.locator("#review-note")).to_have_value("Sent Monday")
            page.set_viewport_size({"width": 390, "height": 844})
            page.fill("#text-filter", "impossible-match")
            expect(page.locator("#result-count")).to_have_text("0 results")
            page.click("#reset-filters")
            assert page.evaluate("document.body.scrollWidth <= window.innerWidth")
            page.click("#library-button")
            page.click("#delete-resume")
            with page.expect_response(lambda r: r.request.method == "DELETE") as deleted:
                page.click("#confirm-remove [value=delete]")
            assert deleted.value.status == 200
            assert httpx.get(url + href).status_code == 404
            assert not list(Path(directory).glob("*demo.txt"))
        if browser:
            browser.close()
        assert not errors, errors
        print("Browser check passed: settings, profile, resume, search, review, draft, restart.")


if __name__ == "__main__":
    main()
