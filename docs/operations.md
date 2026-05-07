# JobFINDER Operations

This runbook describes the current local and Docker operating model.

## Local Baseline

Use Python 3.12 for parity with CI and Docker:

```bash
python3.12 -m venv .venv
.venv/bin/pip install -e ".[dev]"
```

Run checks:

```bash
make check
```

## API

Start the API locally:

```bash
.venv/bin/uvicorn jobfinder_api.main:app --reload
```

Useful URLs:

- `http://127.0.0.1:8000/health`
- `http://127.0.0.1:8000/app`
- `http://127.0.0.1:8000/app/mockups`

## Docker

Start the full stack:

```bash
docker compose up --build
```

The API container applies Alembic migrations on startup. The worker processes queued and
pending search runs. `postgres`, `redis`, `n8n`, and `ollama` are provisioned by Compose.

## Search Runs

The UI creates a run, calls `POST /api/v1/search-runs/{id}/execute`, then polls
`GET /api/v1/search-runs/{id}/status` until the run reaches a terminal state:

- `completed`
- `partial`
- `failed`
- `cancelled`

Use `POST /api/v1/search-runs/{id}/cancel` to cancel a pending, queued, running, or failed run.

## Sources

`GET /api/v1/sources` returns configured connector metadata. Current connectors are deterministic
fixtures unless live connectors are enabled.

For live job intake, set the same connector environment variables for API and worker:

```bash
JOBFINDER_LIVE_CONNECTORS_ENABLED=true
JOBFINDER_GREENHOUSE_BOARD_TOKENS=companyone,companytwo
JOBFINDER_LEVER_SITE_NAMES=companyone,companytwo
JOBFINDER_COMPANY_CAREERS_URLS=https://example.com/careers,https://example.org/jobs
```

Greenhouse uses the public board API, Lever uses the public postings API, and company-careers
only fetches pages explicitly configured through `JOBFINDER_COMPANY_CAREERS_URLS`.

`web-search` can be enabled as a broader lead source:

```bash
JOBFINDER_WEB_SEARCH_ENABLED=true
JOBFINDER_WEB_SEARCH_PROVIDER=brave
JOBFINDER_BRAVE_SEARCH_API_KEY=<key>
```

It stores search result URLs and snippets as leads. Full posting ingestion still depends on
official APIs, configured career pages, or manual review.

Company background research can reuse the same Search API configuration and feed the
result titles, URLs, and snippets into the Ollama company-summary agent:

```bash
JOBFINDER_COMPANY_RESEARCH_WEB_ENABLED=true
JOBFINDER_COMPANY_RESEARCH_WEB_MAX_RESULTS=5
JOBFINDER_WEB_SEARCH_PROVIDER=brave
JOBFINDER_BRAVE_SEARCH_API_KEY=<key>
```

Supported provider names are the same as `web-search`: `brave`, `google_custom_search`,
and `serpapi_google_jobs`.

## Ollama

Ollama is enabled by default and is used where an AI gateway exists: resume parsing,
resume enhancement, job extraction, and company research summaries. Docker worker startup
enables Ollama runtime bootstrap. Local non-Docker runs need:

```bash
export JOBFINDER_OLLAMA_RUNTIME_ENABLED=true
python -m jobfinder_worker.bootstrap_ollama
python -m jobfinder_worker.main --run-pending-loop
```

## Resume OCR and Exports

Text PDFs, DOCX, TXT, and Markdown are parsed without extra system tools. Scanned PDFs can
be OCR-parsed when enabled and the host provides `pdftoppm` and `tesseract`:

```bash
JOBFINDER_RESUME_OCR_ENABLED=true
JOBFINDER_RESUME_OCR_MAX_PAGES=3
```

Approved resume suggestions can be turned into a job-specific draft. Draft sections are
editable through the API/UI and downloadable as Markdown or plain text:

```text
GET /api/v1/resume-drafts/{draft_id}/export?format=markdown
GET /api/v1/resume-drafts/{draft_id}/export?format=text
```

## Known Operational Gaps

- Live source coverage is limited to configured Greenhouse boards, Lever sites, and explicit
  company-careers URLs.
- Redis is provisioned but not yet the authoritative queue backend.
- n8n is provisioned but exported workflows are not stored in this repository.
- OCR for scanned/image-only PDFs requires local OCR tools and is disabled unless configured.
