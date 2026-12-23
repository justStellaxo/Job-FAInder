"""Optional offline check: install playwright and Chrome, then run this file."""

import os
import socket
import subprocess
import sys
import tempfile
import time
from contextlib import contextmanager
from pathlib import Path

from playwright.sync_api import expect, sync_playwright


@contextmanager
def server(directory):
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
    process = subprocess.Popen([sys.executable, "-m", "jobfinder_api"], env=env)
    try:
        for _ in range(100):
            if process.poll() is not None:
                raise RuntimeError("Server exited during startup")
            try:
                with socket.create_connection(("127.0.0.1", port), timeout=0.25):
                    break
            except OSError:
                time.sleep(0.1)
        else:
            raise RuntimeError("Server startup timed out")
        yield f"http://127.0.0.1:{port}"
    finally:
        process.terminate()
        process.wait()


def main():
    with tempfile.TemporaryDirectory() as directory, sync_playwright() as driver:
        browser = driver.chromium.launch(channel="chrome", headless=True)
        page = browser.new_page(viewport={"width": 1440, "height": 960})
        errors = []
        page.on("pageerror", lambda exc: errors.append(str(exc)))
        page.set_default_timeout(10000)
        status = page.locator("#workspace-status")
        with server(directory) as url:
            page.goto(url)
            expect(page.locator("#ai-settings-button")).to_have_text("AI off")
            page.click("#ai-settings-button")
            page.fill("#ai-model", "test-model")
            page.click("#ai-form .secondary-button")
            expect(page.locator("#ai-feedback")).to_have_text("Settings applied.")
            page.click("#ai-close")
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
            page.click("#run-search-button")
            expect(status).to_contain_text("Run completed")
            page.click("[data-review-action=save]")
            expect(status).to_contain_text("Review marked")
            page.click("[data-enhancement-create]")
            expect(page.locator(".suggestion-list")).to_be_visible()
            page.locator("[data-decision=approved]:enabled").first.click()
            expect(status).to_contain_text("approved")
            page.click("[data-draft-create]")
            page.wait_for_selector(".draft-card")
            href = page.locator(".draft-card a").first.get_attribute("href")
            assert page.request.get(url + href).status == 200
        with server(directory) as url:
            page.goto(url)
            expect(page.locator("#results-table-body")).to_contain_text("saved")
        browser.close()
        assert not errors, errors
        print("Browser check passed: settings, profile, resume, search, review, draft, restart.")


if __name__ == "__main__":
    main()
