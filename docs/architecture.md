# JobFINDER Architecture

This document describes the current repository architecture, not the full target-state roadmap.

## Overview

JobFINDER is currently a Python-first monorepo with:

- a FastAPI application
- shared domain logic for scoring, resume matching, and deduplication
- a worker process for persisted search runs
- a zero-build browser UI served by the API
- PostgreSQL migrations via Alembic
- local infrastructure through Docker Compose

## Repository Layout

### `src/jobfinder_api`

The API layer contains:

- app bootstrap and route definitions
- SQLAlchemy models
- Pydantic schemas
- service-layer database operations
- configuration and database session setup

Main entry point:

- `jobfinder_api.main:app`

### `src/jobfinder_core`

The shared domain layer contains:

- job and profile models
- deterministic scoring
- resume fact and requirement-match models
- deduplication logic
- sample fixture data used by demo and tests

This package is intentionally independent from the API transport layer.

### `src/jobfinder_worker`

The worker layer contains:

- search run execution
- fixture-backed source fetchers
- connector contracts for fetch requests, normalized postings, source snapshots, rate-limit hints, and source policy metadata
- mock-site parsers
- company research helpers
- Ollama runtime bootstrap
- Ollama gateway and contract code
- resume parse and resume-enhancement LLM contract helpers

Current worker execution can run:

- a preview pipeline without persisted state
- a persisted `search_run` by id
- the oldest pending `search_run` once or in a continuous loop

### `apps/web`

The frontend is a zero-build static app consisting of:

- `index.html`
- `styles.css`
- `app.js`
- `mockups.html`
- `mockups.css`
- `mockups.js`

It is served directly by FastAPI at `/app`, with assets mounted from the same directory. The mockup gallery is served at `/app/mockups`.

### `alembic`

Database migrations live here and define the current relational schema for:

- search profiles
- search runs
- results
- review fields
- company intelligence
- evidence
- resume workflow entities
- company locations and evidence claims
- resume enhancement entities

### `tests`

The test suite is split into:

- `tests/unit`
- `tests/integration`
- `tests/acceptance`
- `tests/smoke`

## Runtime Architecture

## API Request Flow

1. FastAPI route receives the request.
2. Pydantic validates request payloads.
3. Service functions read or mutate SQLAlchemy models.
4. Responses are serialized through Pydantic read schemas.

## Search Run Execution Flow

1. A client creates a `search_run` with one or more `source_names`.
2. `POST /api/v1/search-runs/{id}/execute` records a `queued` event and schedules worker execution outside the response path.
3. The Docker worker also runs a pending-run loop and can process pending runs directly from the database.
4. `?sync=true` keeps the old blocking execution path for tests and local diagnostics only.
5. The worker fetches source data for each configured source.
6. Jobs are deduplicated and scored against the linked `search_profile`.
7. Optional Ollama extraction is applied when runtime support is enabled.
8. Company context, relationships, locations, evidence, and evidence claims are persisted.
9. If a resume is linked, selected resume facts are matched against job requirements.
10. `search_run_results`, `search_run_events`, resume matches, and run summaries are stored.

## Current Data Shape

The implementation currently centers on one persisted result record per scored job:

- `search_run_results` stores normalized job fields, score fields, review state, LLM metadata, and company summary fields

Supporting entities:

- `search_profiles`
- `search_runs`
- `search_run_sources`
- `search_run_events`
- `companies`
- `company_relationships`
- `company_locations`
- `web_evidence`
- `evidence_claims`
- `resumes`
- `profile_resumes`
- `resume_versions`
- `resume_parses`
- `resume_facts`
- `resume_matches`
- `resume_requirement_matches`
- `resume_enhancement_runs`
- `resume_enhancement_suggestions`
- `resume_drafts`
- `resume_draft_sections`

Evidence provenance:

- `web_evidence` stores each source URL/snippet attached to a result and company.
- `evidence_claims.web_evidence_id` points to the evidence item whose URL matches the worker claim source URL.
- `evidence_claims.company_location_id` is populated only when the worker can resolve the claim to a specific company location by name, source URL, or unambiguous scope.
- Ambiguous multi-location claims are left without a location link instead of being attached to the first/default location.

Rerun durability:

- `replace_search_run_results` now upserts by `(source_name, external_job_id)` or canonical URL fallback.
- Existing result review status, review notes, creation time, and enhancement history are preserved across reruns.
- Fresh evidence, resume match, and evidence-claim rows replace the generated enrichment surface for matched results.

Important limitation:

- there are not yet separate first-class tables for `job_source`, `job_posting`, `job_snapshot`, or `job_enrichment`
- scanned/image-only PDF resume parsing is not implemented; current PDF support requires extractable text

## Infrastructure

`docker-compose.yml` currently defines:

- `api`
- `worker`
- `postgres`
- `redis`
- `n8n`
- `ollama`

Current practical roles:

- `api` serves HTTP traffic and runs Alembic on startup
- `worker` executes search-run processing
- `postgres` stores persisted state
- `redis` is provisioned but not yet central to the execution path
- `n8n` is provisioned but has no exported workflows in-repo yet
- `ollama` provides local model runtime support

## Frontend / Backend Boundary

The browser app talks directly to the API over REST endpoints.

Notable current behavior:

- the UI loads profiles, runs, results, and review boards through API calls
- the UI creates search profiles from setup fields or uploaded resume text
- the UI renders resume match, evidence claims, and resume enhancement suggestions in the job detail pane
- review actions call result-based endpoints under `/api/v1/results/...`
- there is no separate frontend build, bundler, or API gateway layer

## Current Architectural Constraints

- source ingestion is fixture-backed by default, with configurable live Greenhouse, Lever,
  and explicit company-careers URL support
- default API-triggered search run execution is backgrounded in-process; production-grade distributed locking/queues are still future work
- review state is stored on `search_run_results` rather than dedicated review tables
- job detail is currently a client-side detail pane, not a separate routed page
- the active target architecture is described in [product-build-plan.md](product-build-plan.md)

## Near-Term Architectural Gaps

The next meaningful structural additions would be:

- broader connector coverage beyond configured Greenhouse, Lever, and explicit company-careers URLs
- CI automation
- dedicated data model objects for raw postings, snapshots, and enrichments
- OCR support for scanned/image-only PDF resumes
- separately routed full job pages if the detail pane becomes too constrained
- exported `n8n` workflows
- stronger operational docs for local and Docker runs
