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
- TXT, Markdown, DOCX, and text-based PDF resume storage, idempotent parsing, optional Ollama resume fact extraction, profile linkage, and active-resume selection
- profile creation from uploaded resume text
- persisted resume match rows for search results
- resume enhancement runs, optional Ollama-backed suggestions, suggestion decisions, and approved draft generation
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
- `resumes`
- `profile_resumes`
- `resume_versions`
- `resume_parses`
- `resume_facts`
- `company_locations`
- `evidence_claims`
- `resume_matches`
- `resume_requirement_matches`
- `resume_enhancement_runs`
- `resume_enhancement_suggestions`
- `resume_drafts`
- `resume_draft_sections`

Review state is currently stored directly on `search_run_results` via:

- `review_status`
- `review_notes`

### Worker Pipeline

The worker can:

- execute a persisted search run
- process the oldest pending run once or continuously through the worker CLI
- fetch jobs for configured source names through the shared connector contract
- deduplicate results
- optionally enrich jobs through the Ollama gateway
- score jobs against a stored search profile
- score jobs against selected resume facts when a run has a resume
- persist company summaries, relationships, locations, evidence, and evidence claims
- link evidence claims to the matching web evidence URL and, when unambiguous, the matching company location
- upsert rerun results by source and external job id while preserving review notes/status
- append run events and run summaries

`POST /api/v1/search-runs/{id}/execute` now queues execution by default and keeps
`?sync=true` as a blocking test/local diagnostic path.

### Frontend

`apps/web/` is a zero-build dashboard served by FastAPI at `/app`.

Current screens:

- landing/setup strip for target title, optional level, location/home-office, and resume upload
- run history
- dense split-table job list based on mockup `7. Split`
- selected-job detail pane with resume match, company/location context, evidence, review actions, and resume enhancement
- static mockup gallery at `/app/mockups`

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

- dedicated `job_source`, `job_posting`, `job_snapshot`, and `job_enrichment` tables
- exported `n8n` workflows
- real external source connectors
- OCR for scanned/image-only PDF resumes
- raw resume text is only returned by create/upload/detail resume responses; list responses omit raw text and storage paths
- separate browser route per job detail; `/app` currently uses a client-side detail pane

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
