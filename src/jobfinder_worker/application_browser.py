"""One visible, isolated Chrome session for an explicitly approved application."""

from __future__ import annotations

import re
import time
from dataclasses import dataclass, field
from threading import Event
from urllib.parse import urlsplit
from uuid import uuid4

from playwright.sync_api import Error, sync_playwright

HOSTS = {
    "greenhouse": {
        "job-boards.greenhouse.io",
        "boards.greenhouse.io",
        "job-boards.eu.greenhouse.io",
    },
    "lever": {"jobs.lever.co", "jobs.eu.lever.co"},
    "ashby": {"jobs.ashbyhq.com"},
}


def application_url(job) -> str | None:
    """Only direct hosted forms whose tenant and posting ID match the imported job."""
    provider = job.source_name
    url = urlsplit(job.canonical_url)
    if url.scheme != "https" or url.netloc not in HOSTS.get(provider, set()):
        return None
    path = url.path.rstrip("/")
    if provider == "greenhouse":
        match = re.fullmatch(r"/([\w-]+)/jobs/([0-9]+)", path)
    else:
        match = re.fullmatch(r"/([\w-]+)/([a-fA-F0-9-]{36})(?:/apply|/application)?", path)
    if not match:
        return None
    tenant, key = match.groups()
    if f"{tenant}-{key}".casefold() != job.external_job_id.casefold():
        return None
    if not any(
        s.source_name.casefold() == f"{provider}:{tenant}".casefold() and s.status == "completed"
        for s in job.search_run.sources
    ):
        return None
    if provider == "lever":
        path = f"/{tenant}/{key}/apply"
    elif provider == "ashby":
        path = f"/{tenant}/{key}/application"
    return f"https://{url.netloc}{path}"


@dataclass
class Progress:
    id: str = field(default_factory=lambda: str(uuid4()))
    stop: Event = field(default_factory=Event)
    resume: Event = field(default_factory=Event)
    state: str = "opening"
    clicked: bool = False


CHALLENGE = (
    'input[type=password]:visible, input[autocomplete="one-time-code"]:visible, '
    'iframe[src*="captcha" i]:visible, iframe[src*="challenges.cloudflare"]:visible, '
    "[data-sitekey]:visible, #challenge-form:visible"
)
SUCCESS = re.compile(
    r"^(?:thank you for applying|thanks for applying|application submitted|"
    r"your application has been (?:submitted|received)|we.ve received your application|"
    r"vielen dank für (?:deine|ihre) bewerbung)[.! ]*$",
    re.I,
)
SUBMIT = re.compile(
    r"^(submit application|submit my application|bewerbung (absenden|senden))$", re.I
)
FIELDS = {
    "first": 'input#first_name, input[name="first_name"]',
    "last": 'input#last_name, input[name="last_name"]',
    "full": 'input[name="name"], input[name="_systemfield_name"], input[id="_systemfield_name"]',
    "email": 'input[type=email], input#email, input[name="email"], input[id="_systemfield_email"]',
    "phone": 'input#phone, input[name="phone"], input[id="_systemfield_phone"]',
    "linkedin": 'input[name="urls[LinkedIn]"]',
    "portfolio": 'input[name="urls[Portfolio]"]',
}
RESUME = (
    "input[type=file]:is(#resume,#resume-upload-input,[name=resume],"
    '[id="_systemfield_resume"],[name="_systemfield_resume"])'
)
WORD = "application/vnd.openxmlformats-officedocument.wordprocessingml.document"


def _same_form(page, target):
    current = urlsplit(page.url)
    return f"{current.scheme}://{current.netloc}{current.path.rstrip('/')}" == target


def _confirmed(page, target):
    current = urlsplit(page.url)
    return (
        current.scheme == "https"
        and current.netloc == urlsplit(target).netloc
        and page.get_by_text(SUCCESS).first.is_visible()
        and not page.get_by_role("button", name=SUBMIT).first.is_visible()
    )


def _fill(form, contact, document):
    filled = set()
    for key, selector in FIELDS.items():
        value = contact.get(key)
        if not value:
            continue
        fields = form.locator(selector).filter(visible=True)
        if fields.count() != 1 or not fields.is_editable():
            continue
        if fields.get_attribute("type") not in (None, "text", "tel", "email", "url"):
            continue
        if not fields.input_value():
            fields.fill(value)
        if fields.input_value().strip() == value:
            filled.add(key)
    upload = form.locator(RESUME)
    if upload.count() != 1:
        return False
    if not upload.evaluate("el => el.files.length"):
        upload.set_input_files(
            {
                "name": "resume.docx",
                "buffer": document,
                "mimeType": WORD,
            }
        )
        upload.evaluate("el => el.jobfinderFile = el.files[0]")
    attached = upload.evaluate(
        """(el,n) => el.files.length === 1 && el.files[0] === el.jobfinderFile
          && el.files[0].name === 'resume.docx' && el.files[0].size === n""",
        len(document),
    )
    return attached and "email" in filled and ("full" in filled or {"first", "last"} <= filled)


def _ready(form, button, reviewed):
    if button.count() != 1 or not button.is_visible() or not button.is_enabled():
        return False
    # Do not choose consent, eligibility or demographic answers on the applicant's behalf.
    return form.evaluate(
        """(form,reviewed) => {
      const fields = [...form.querySelectorAll('input,select,textarea,[role=combobox]')];
      return fields.every(e => {
        if (e.type === 'hidden' || e.disabled) return true;
        if (e.validity && !e.validity.valid) return false;
        if (e.getAttribute('aria-invalid') === 'true') return false;
        if (reviewed && !e.required && e.getAttribute('aria-required') !== 'true') return true;
        if (e.type === 'radio') return fields.some(x => x.name === e.name && x.checked);
        if (e.type === 'checkbox') return e.checked;
        if (e.type === 'file') return !e.required || !!e.files.length;
        if (!e.getClientRects().length) return true;
        if (['button', 'submit'].includes(e.type)) return true;
        return !!e.value?.trim();
      }) && !form.querySelector('[aria-busy=true], [role=alert]:not(:empty)');
    }""",
        reviewed,
    )


def drive(page, progress, target, title, contact, document, send, *, timeout=900):
    """Never inspect login fields, solve challenges or repeat a submission click."""
    page.set_default_timeout(3500)
    manual_click = Event()
    page.expose_function("jobfinderManualSubmit", manual_click.set)
    page.goto(target, wait_until="domcontentloaded", timeout=45000)
    deadline = time.monotonic() + timeout
    waiting = False
    while time.monotonic() < deadline and not page.is_closed() and not progress.stop.is_set():
        page.wait_for_timeout(450)
        if progress.stop.is_set():
            break
        if progress.clicked or manual_click.is_set():
            if _confirmed(page, target):
                return "applied" if progress.clicked else "verify"
            progress.state = "verifying"
            continue
        if _confirmed(page, target):
            return "verify"
        if not _same_form(page, target) or page.locator(CHALLENGE).count():
            progress.state = "human"
            continue
        if waiting and not progress.resume.is_set():
            progress.state = "questions" if send else "manual"
            continue
        reviewed = waiting and progress.resume.is_set()
        progress.resume.clear()
        if not page.get_by_text(title, exact=True).first.is_visible():
            progress.state = "check_job"
            continue
        container = "form"
        if urlsplit(target).netloc == "jobs.ashbyhq.com":
            container = '[role="tabpanel"]'
        form = page.locator(container).filter(has=page.locator(RESUME))
        if form.count() != 1:
            progress.state = "check_job"
            continue
        action = urlsplit(form.evaluate("el => el.action || location.href"))
        if f"{action.scheme}://{action.netloc}{action.path.rstrip('/')}" != target:
            progress.state = "check_job"
            continue
        form.evaluate("""el => {
          if (el.jobfinderWatched) return;
          el.jobfinderWatched = true;
          el.addEventListener('submit', () => window.jobfinderManualSubmit(), true);
          el.addEventListener('click', e => {
            const button = e.target.closest('button,input[type=submit]');
            if (button && /submit application|submit my application|bewerbung (absenden|senden)/i
                .test(button.innerText || button.value)) window.jobfinderManualSubmit();
          }, true);
        }""")
        progress.state = "filling"
        filled = _fill(form, contact, document)
        page.wait_for_timeout(800)
        if not _same_form(page, target) or page.locator(CHALLENGE).count():
            continue
        button = form.get_by_role("button", name=SUBMIT)
        if not send or not filled or not _ready(form, button, reviewed):
            progress.state = "questions" if send else "manual"
            waiting = True
            continue
        if progress.stop.is_set() or manual_click.is_set():
            break
        if (
            not _same_form(page, target)
            or not page.get_by_text(title, exact=True).first.is_visible()
        ):
            continue
        if page.locator(CHALLENGE).count():
            continue
        if (
            button.get_attribute("formaction")
            or form.evaluate("el => el.action || location.href") != action.geturl()
        ):
            progress.state = "check_job"
            continue
        if progress.stop.is_set() or manual_click.is_set():
            break
        progress.clicked = True
        progress.state = "verifying"
        button.click()
    return "verify" if progress.clicked or manual_click.is_set() else "stopped"


def run_browser(progress, target, title, contact, document, send):
    try:
        with sync_playwright() as pw:
            browser = pw.chromium.launch(
                channel="chrome",
                headless=False,
                chromium_sandbox=True,
                args=["--window-size=960,850"],
            )
            page = browser.new_page(no_viewport=True, accept_downloads=False)
            return drive(page, progress, target, title, contact, document, send)
    except Error:
        return "verify" if progress.clicked else "unavailable"
