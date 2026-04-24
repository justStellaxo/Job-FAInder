# JobFINDER Current State

This document describes the repository as it exists now. It is intentionally narrower than the roadmap and planning documents.

## Implemented Today

### Backend API

- `GET /health`
- `GET /api/v1/demo/plan`
- `POST /api/v1/jobs/score`
- `POST /api/v1/jobs/dedupe`
- search profile CRUD
- search run create, list, detail, execute, results, and events
- job listing and job detail for persisted `search_run_results`
- company detail and relationship endpoints
- review actions for `saved`, `shortlisted`, and `ignored`

See [api.md](/home/stella/PycharmProjects/JobFINDER/docs/api.md) for the actual surface.

### Data Model

The current SQLAlchemy model includes:

- `search_profiles`
- `search_runs`
- `search_run_sources`
- `search_run_results`
- `search_run_events`
- `companies`
- `company_relationships`
- `web_evidence`

Review state is currently stored directly on `search_run_results` via:

- `review_status`
- `review_notes`

### Worker Pipeline

The worker can:

- execute a persisted search run
- fetch jobs for configured source names
- deduplicate results
- optionally enrich jobs through the Ollama gateway
- score jobs against a stored search profile
- persist company summaries, relationships, and evidence
- append run events and run summaries

### Frontend

`apps/web/` is a zero-build dashboard served by FastAPI at `/app`.

Current screens:

- search workspace
- run history
- results explorer
- job detail
- saved / ignored / shortlisted board
- static mockup gallery at `/app/mockups`

Important UI note:

- mockup `7. Split` is now the selected basis for the next redesign
- the current `/app` implementation is still the old integrated dashboard
- resume upload, resume parsing, and resume enhancement are not implemented yet

### Infrastructure

The repo contains:

- `docker-compose.yml`
- Dockerfiles for `api` and `worker`
- Alembic migrations
- `postgres`, `redis`, `n8n`, and `ollama` services in Docker Compose

## Important Current Limitations

### Source Intake

The configured source names are:

- `greenhouse`
- `lever`
- `modern-platform`
- `company-careers`

These are currently backed by local fixtures and parsers, not real live connectors.

### Planning Docs vs Reality

The roadmap and alpha-plan documents describe a larger target architecture. They should be read as target-state material, not as an exact description of the present implementation.

Examples of target-state items that are not first-class in the codebase yet:

- resume upload and storage
- multiple resumes per profile
- profile generation from uploaded resume
- full job detail pages for the new split-list flow
- resume enhancement suggestions and draft generation
- `company_location` and `evidence_claim` records for precise location-specific company research
- dedicated `job_source`, `job_posting`, `job_snapshot`, and `job_enrichment` tables
- exported `n8n` workflows
- CI workflows
- real external source connectors

## Verified Local State

At the time of this update:

- `.venv/bin/pytest -q` passed
- the repo still expects Python `3.12` as baseline
- an existing local `.venv` may differ from that baseline and should be recreated if needed

## Recommended Reading Order

For the actual state of the project, read in this order:

1. [README.md](/home/stella/PycharmProjects/JobFINDER/README.md)
2. [setup.md](/home/stella/PycharmProjects/JobFINDER/docs/setup.md)
3. [api.md](/home/stella/PycharmProjects/JobFINDER/docs/api.md)
4. [missing-files-checklist.md](/home/stella/PycharmProjects/JobFINDER/docs/missing-files-checklist.md)

For the target product direction, then read:

1. [product-build-plan.md](/home/stella/PycharmProjects/JobFINDER/docs/product-build-plan.md)
2. [search-first-scope.md](/home/stella/PycharmProjects/JobFINDER/docs/search-first-scope.md)
3. [detailed-roadmap.md](/home/stella/PycharmProjects/JobFINDER/docs/detailed-roadmap.md)
4. [implementation-plan.md](/home/stella/PycharmProjects/JobFINDER/docs/implementation-plan.md)
