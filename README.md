# JobFINDER

`JobFINDER` is a local-first, AI-assisted job search operations platform for software and IT roles.

This repository now contains a tested foundation for:

- a FastAPI backend
- shared domain logic for scoring and deduplication
- a worker entrypoint
- Docker-based local infrastructure
- unit, integration, and smoke tests

## Current Scope

Implemented:

- health and planning API endpoints
- search profile CRUD
- persisted search runs, run events, and result review states
- integrated zero-build resume-aware split dashboard served at `/app`
- deterministic job scoring
- selected-resume matching against job requirements
- duplicate detection
- fixture-backed worker execution for supported source names
- company intelligence, relationship mapping, location records, evidence claims, and web evidence persistence
- TXT, Markdown, DOCX, and text-based PDF resume storage, deterministic resume parsing,
  profile-from-resume creation, and active resume selection
- resume enhancement suggestions and approved draft generation with truthfulness gates
- deterministic mock-site fixtures and an Ollama dual-model gateway for evaluation work
- worker-side Ollama bootstrap that verifies and pulls required models before runtime
- Docker Compose baseline for `api`, `worker`, `postgres`, `redis`, `n8n`, and `ollama`
- static UI mockup gallery at `/app/mockups`

Still planned:

- real multi-source job connectors after the UI and data model direction is stable
- first-class raw posting, snapshot, and enrichment tables
- OCR for scanned/image-only PDF resumes

## Product Direction

The first usable version is explicitly **not** an auto-apply system.

The active direction is a resume-aware job research workstation:

1. create a search setup from target title, optional level, location/home-office preference, and resume
2. fetch and enrich job postings
3. review jobs in a dense split table
4. review detailed job views with evidence-backed company and location context
5. generate honest resume improvement suggestions for a selected job
6. keep applications manual and outside automation scope

See:

- [docs/current-state.md](/home/stella/PycharmProjects/JobFINDER/docs/current-state.md)
- [docs/product-build-plan.md](/home/stella/PycharmProjects/JobFINDER/docs/product-build-plan.md)
- [docs/api.md](/home/stella/PycharmProjects/JobFINDER/docs/api.md)
- [docs/setup.md](/home/stella/PycharmProjects/JobFINDER/docs/setup.md)
- [docs/missing-files-checklist.md](/home/stella/PycharmProjects/JobFINDER/docs/missing-files-checklist.md)
- [docs/search-first-scope.md](/home/stella/PycharmProjects/JobFINDER/docs/search-first-scope.md)
- [docs/detailed-roadmap.md](/home/stella/PycharmProjects/JobFINDER/docs/detailed-roadmap.md)
- [docs/model-eval-testing-plan.md](/home/stella/PycharmProjects/JobFINDER/docs/model-eval-testing-plan.md)

## Run Locally

```bash
python3.12 -m venv .venv
.venv/bin/pip install -e ".[dev]"
.venv/bin/pytest
.venv/bin/uvicorn jobfinder_api.main:app --reload
```

The supported local baseline is Python `3.12`, matching the Docker images in this repo.

If an existing `.venv` was created with a different Python version, recreate it before trusting local results.

## Docker

```bash
docker compose up --build
```

The API container now applies Alembic migrations on startup before serving traffic. The Docker stack is intentionally small and aligned with the tested Python foundation.

The worker container enables `Ollama` runtime bootstrap automatically. On startup it waits for the local `ollama` service, ensures the configured structured and reasoning models are present, and pulls them if needed before the worker begins processing.

For local non-Docker runs, enable the runtime explicitly:

```bash
export JOBFINDER_OLLAMA_RUNTIME_ENABLED=true
python -m jobfinder_worker.bootstrap_ollama
python -m jobfinder_worker.main --run-id <search-run-id>
```

An optional acceptance check against a real local `Ollama` runtime is available for the modern mock-platform corpus:

```bash
JOBFINDER_RUN_OLLAMA_ACCEPTANCE=true .venv/bin/pytest -q -m ollama
```

That acceptance profile now includes:

- direct model-eval checks on the modern fixture corpus
- a real `search_run` worker execution against SQLite
- persisted result verification through `GET /api/v1/search-runs/{id}/results`

`GET /api/v1/search-runs/{id}/results` returns persisted results ordered by `final_score` descending.
