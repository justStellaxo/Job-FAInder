# JobFINDER Setup

This document describes the current local setup path for the repository.

## Python Baseline

The intended baseline is Python `3.12`.

Repository signals for that baseline:

- `pyproject.toml` requires `>=3.12,<3.15`
- `.python-version` is `3.12`
- the README and Docker images assume `3.12`

If your local `.venv` was created with another interpreter version, recreate it before relying on local behavior.

## Local Install

```bash
python3.12 -m venv .venv
.venv/bin/pip install -e ".[dev]"
```

## Run Tests

```bash
.venv/bin/pytest -q
```

Optional acceptance profile for a real local Ollama runtime:

```bash
JOBFINDER_RUN_OLLAMA_ACCEPTANCE=true .venv/bin/pytest -q -m ollama
```

## Run API

```bash
.venv/bin/uvicorn jobfinder_api.main:app --reload
```

Main entry points:

- API: `jobfinder_api.main:app`
- current web UI: `http://127.0.0.1:8000/app`
- UI mockup gallery: `http://127.0.0.1:8000/app/mockups`
- worker preview or persisted run execution: `python -m jobfinder_worker.main`
- pending-run worker loop: `python -m jobfinder_worker.main --run-pending-loop`
- Ollama bootstrap: `python -m jobfinder_worker.bootstrap_ollama`
- full local check: `make check`

## Run Worker For A Persisted Search Run

```bash
python -m jobfinder_worker.main --run-id <search-run-id>
```

To process pending runs continuously from the configured database:

```bash
python -m jobfinder_worker.main --run-pending-loop
```

If local Ollama integration should be active:

```bash
export JOBFINDER_OLLAMA_RUNTIME_ENABLED=true
python -m jobfinder_worker.bootstrap_ollama
python -m jobfinder_worker.main --run-pending-loop
```

Current default local models:

- structured model: `batiai/qwen3.6-35b:iq4`
- reasoning model: `qwen3.6:27b`

## Docker

```bash
docker compose up --build
```

Compose services:

- `api`
- `worker`
- `postgres`
- `redis`
- `n8n`
- `ollama`

## Environment Variables

See [.env.example](../.env.example).

Current settings read by the app:

- `JOBFINDER_ENV`
- `JOBFINDER_DATABASE_URL`
- `JOBFINDER_REDIS_URL`
- `JOBFINDER_OLLAMA_HOST`
- `JOBFINDER_OLLAMA_STRUCTURED_MODEL`
- `JOBFINDER_OLLAMA_REASONING_MODEL`
- `JOBFINDER_OLLAMA_TIMEOUT_SECONDS`
- `JOBFINDER_OLLAMA_KEEP_ALIVE`
- `JOBFINDER_OLLAMA_REQUEST_RETRIES`
- `JOBFINDER_OLLAMA_RUNTIME_ENABLED`
- `JOBFINDER_OLLAMA_PULL_ENABLED`
- `JOBFINDER_OLLAMA_STARTUP_TIMEOUT_SECONDS`
- `JOBFINDER_OLLAMA_POLL_INTERVAL_SECONDS`

## What Setup Still Lacks

- CI workflow for tests and linting (no `.github/workflows/` yet)
- exported `n8n` workflows and instructions for them (`infra/n8n/` contains documentation only)
- real job source connectors: the worker currently uses fixture-backed mock sites; real multi-source connectors (LinkedIn, Indeed, company career pages) are planned
- dedicated first-class data model objects for `job_source`, `job_posting`, `job_snapshot`, `job_enrichment`, `company_alias`, `saved_job`, `ignored_job`, `shortlist_entry`, `workflow_run`, and `model_run` — these would require new Alembic migrations and service code
- OCR for scanned/image-only PDF resumes: text-based PDFs, DOCX, TXT, and Markdown resumes are supported, but image-based PDFs are not yet processed
- pre-commit hooks or `.editorconfig` for developer experience
- operational docs for local and Docker runs (no `docs/operations.md` yet)
