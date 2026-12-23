"""Exercise the Chrome handoff locally. All network traffic is intercepted."""

from playwright.sync_api import sync_playwright

from jobfinder_worker.application_browser import Progress, drive

TARGET = "https://employer.invalid/jobs/1"
FORM = """
<h1>Developer</h1>
<form onsubmit="event.preventDefault(); window.submitted++;
  window.values = [this.email.value, this.resume.files[0].name];
  this.outerHTML = '<h2>Application submitted!</h2>'">
  <input name=name required><input name=email type=email required>
  <input type=file name=resume required>
  <button>Submit application</button>
</form>
<script>window.submitted=0;</script>"""
CONTACT = {"full": "Test Applicant", "email": "applicant@example.invalid"}


def check(browser, html, send=True, answer=False):
    page = browser.new_page()
    page.route("**/*", lambda route: route.fulfill(body=html, content_type="text/html"))
    progress = Progress()
    states = []

    def step():
        states.append(progress.state)
        if progress.state == "questions" and answer:
            page.fill("#question", "Test answer")
            progress.resume.set()
        if progress.state == "manual" or states.count("verifying") > 2:
            progress.stop.set()

    original = page.wait_for_timeout

    def wait(ms):
        step()
        original(ms)

    page.wait_for_timeout = wait
    result = drive(page, progress, TARGET, "Developer", CONTACT, b"synthetic", send, timeout=12)
    return page, result, states


with sync_playwright() as driver:
    browser = driver.chromium.launch(channel="chrome", headless=True)
    # Simulate a user finishing a login in this same tab.
    login = (
        '<input type=password><script>setTimeout(()=>'
        'document.querySelector("input").remove(),1100)</script>'
    )
    page, result, states = check(browser, login + FORM)
    assert "human" in states and result == "applied"
    assert page.evaluate("submitted") == 1
    assert page.evaluate("values") == [CONTACT["email"], "resume.docx"]
    # A local placeholder disappears when the simulated human step is over.
    challenge = (
        '<div id="challenge-form">Human verification</div>'
        '<script>setTimeout(()=>document.querySelector("#challenge-form").remove(),1100)</script>'
    )
    page, result, states = check(browser, challenge + FORM)
    assert "human" in states and result == "applied" and page.evaluate("submitted") == 1
    page, result, states = check(
        browser, FORM.replace("<button>", '<input required id="question"><button>'), answer=True
    )
    assert "questions" in states and result == "applied" and page.evaluate("submitted") == 1
    page, result, _ = check(browser, FORM, send=False)
    assert result == "stopped" and page.evaluate("submitted") == 0
    assert page.locator("[name=email]").input_value() == CONTACT["email"]
    page, result, _ = check(browser, FORM.replace("Application submitted!", "Please wait"))
    assert result == "verify" and page.evaluate("submitted") == 1
    browser.close()
    print(
        "Offline Chrome: human handoff, required answers, fill-only, receipt and no retry passed."
    )
