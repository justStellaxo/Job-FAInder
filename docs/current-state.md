# JobFINDER Current State

This document describes the repository as it exists now. It is intentionally narrower than the roadmap and planning documents.

## Implemented Today

### Backend API

- `GET /health`
- `GET /api/v1/demo/plan`
- `POST /api/v1/jobs/score`
- `POST /api/v1/jobs/dedupe`
- search profile CRUD
- source metadata listing
- external search link generation for LinkedIn, Indeed, StepStone, and XING
- search run create, list, detail, execute, cancel, status, results, and events
- job listing and job detail for persisted `search_run_results`
- company detail and relationship endpoints
- TXT, Markdown, DOCX, text-based PDF resume storage, and optional scanned-PDF OCR through local `pdftoppm` plus `tesseract`; idempotent parsing, Ollama-first resume fact extraction with deterministic fallback, profile linkage, and active-resume selection
- profile creation from uploaded resume text
- persisted resume match rows for search results
- resume enhancement runs, Ollama-first suggestions with deterministic fallback, suggestion decisions, job-specific draft generation, editable draft sections, and Markdown/text export
- review actions for `saved`, `shortlisted`, and `ignored`

See [api.md](api.md) for the actual surface.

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
- use the Ollama gateway as the AI backbone for job extraction and company research when
  a runtime/gateway is available
- score jobs against a stored search profile
- score jobs against selected resume facts when a run has a resume
- persist company summaries, relationships, locations, evidence, and evidence claims
- attach configured Brave/Google CSE/SerpApi search result evidence to company research
  before the Ollama company-summary agent summarizes unknown companies
- link evidence claims to the matching web evidence URL and, when unambiguous, the matching company location
- upsert rerun results by source and external job id while preserving review notes/status
- append run events and run summaries

`POST /api/v1/search-runs/{id}/execute` now queues execution by default and keeps
`?sync=true` as a blocking test/local diagnostic path.
`GET /api/v1/search-runs/{id}/status` supports frontend polling.
`POST /api/v1/search-runs/{id}/cancel` records cancellation for pending, queued,
running, or failed runs.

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

These are backed by local fixtures by default. When
`JOBFINDER_LIVE_CONNECTORS_ENABLED=true`, `greenhouse`, `lever`, and
  `company-careers` can fetch configured live company boards/sites.
- `web-search` can fetch broader URL/snippet leads through configured Search APIs.
- company research can use configured Search APIs for broader company-background evidence.

### Planning Docs vs Reality

The roadmap and alpha-plan documents describe a larger target architecture. They should be read as target-state material, not as an exact description of the present implementation.

Examples of target-state items that are not first-class in the codebase yet:

- dedicated `job_source`, `job_posting`, `job_snapshot`, and `job_enrichment` tables
- exported `n8n` workflows
- global external job-board search beyond configured Greenhouse, Lever, and career pages
- OCR requires `JOBFINDER_RESUME_OCR_ENABLED=true` plus local `pdftoppm` and `tesseract`.
- raw resume text is only returned by create/upload/detail resume responses; list responses omit raw text and storage paths
- separate browser route per job detail; `/app` currently uses a client-side detail pane

## Verified Local State

At the time of this update:

- `.venv/bin/pytest -q` passed
- the repo still expects Python `3.12` as baseline
- an existing local `.venv` may differ from that baseline and should be recreated if needed

## Recommended Reading Order

For the actual state of the project, read in this order:

1. [README.md](../README.md)
2. [setup.md](setup.md)
3. [api.md](api.md)
4. [missing-files-checklist.md](missing-files-checklist.md)

For the target product direction, then read:

1. [product-build-plan.md](product-build-plan.md)
2. [search-first-scope.md](search-first-scope.md)
3. [detailed-roadmap.md](detailed-roadmap.md)
4. [implementation-plan.md](implementation-plan.md)
