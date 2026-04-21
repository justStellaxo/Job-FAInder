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
- deterministic job scoring
- duplicate detection
- worker pipeline preview
- persisted search-run read API, including `GET /api/v1/search-runs/{id}/results`
- deterministic mock-site fixtures and an Ollama dual-model gateway for evaluation work
- worker-side Ollama bootstrap that verifies and pulls required models before runtime
- Docker Compose baseline for `api`, `worker`, `postgres`, `redis`, `n8n`, and `ollama`

Planned next:

- search-first UI for discovery and review
- real multi-source job connectors
- AI-assisted research and enrichment
- persistence layer
- company intelligence and relationship mapping
- manual-only workflow for the first product increment

## Search-First MVP

The first usable version is explicitly **not** an auto-apply system.

The first version should do this well:

- fetch jobs from multiple sources
- enrich jobs with AI and web/company context
- surface company associations such as parent companies and subsidiaries
- let you filter, rank, and review results in a proper UI
- keep applications manual and outside automation scope for now

See:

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
