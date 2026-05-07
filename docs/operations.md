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
fixtures, not live external integrations.

## Ollama

Docker worker startup enables Ollama runtime bootstrap. Local non-Docker runs need:

```bash
export JOBFINDER_OLLAMA_RUNTIME_ENABLED=true
python -m jobfinder_worker.bootstrap_ollama
python -m jobfinder_worker.main --run-pending-loop
```

## Known Operational Gaps

- Live Greenhouse, Lever, and company-careers connectors are not implemented yet.
- Redis is provisioned but not yet the authoritative queue backend.
- n8n is provisioned but exported workflows are not stored in this repository.
- OCR for scanned/image-only PDFs is not implemented.

