# JobFINDER Architecture

This document describes the current repository architecture, not the full target-state roadmap.

## Overview

JobFINDER is currently a Python-first monorepo with:

- a FastAPI application
- shared domain logic for scoring, resume matching, and deduplication
- in-process background execution for persisted search runs
- a zero-build browser UI served by the API
- SQLite or PostgreSQL migrations via Alembic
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
- OpenAI Responses API adapter and contract validation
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
3. The API owns the background task in both local and Compose deployments.
4. `?sync=true` keeps the old blocking execution path for tests and local diagnostics only.
5. The worker fetches source data for each configured source.
6. Jobs are deduplicated and scored against the linked `search_profile`.
7. Optional OpenAI extraction and company summaries run within a configurable job limit.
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
- scanned PDFs require optional external OCR tools

## Infrastructure

`python -m jobfinder_api` migrates the configured database and starts Uvicorn on
loopback. Compose runs the API and PostgreSQL with separate data and resume volumes.
The worker CLI is for standalone use; running its polling loop alongside the API
can duplicate work. See [operations](operations.md).

## Frontend / Backend Boundary

The browser app talks directly to the API over REST endpoints.

Notable current behavior:

- the UI loads profiles, runs, results, and review boards through API calls
- the UI creates search profiles from setup fields or uploaded resume text
- the UI renders resume match, evidence claims, and resume enhancement suggestions in the job detail pane
- review actions call result-based endpoints under `/api/v1/results/...`
- there is no separate frontend build, bundler, or API gateway layer

## Current Architectural Constraints

- source ingestion uses fixtures until a public feed, employer board or server source is selected
- default API-triggered search run execution is backgrounded in-process; production-grade distributed locking/queues are still future work
- review state is stored on `search_run_results` rather than dedicated review tables
- job detail is currently a client-side detail pane, not a separate routed page
- [the restructuring plan](restrukturierungsplan.md) describes current priorities

## Workspace state

`app.py` mounts separate routers for profiles, runs, jobs, companies, resumes,
the resume library, employer boards and AI settings. The desktop uses the same
assets through Qt WebEngine. Migration 0007 adds `job_boards` and an index on
source and external job ID. The tracker groups repeated results by that identity
within each profile. Existing run events preserve the review history. The worker
reuses company web results for the same query during a search while keeping
posting-specific evidence and location claims separate.

The applications router creates a bounded set of match cards and stores proposals
in the existing enhancement history. Browser submission has a separate approval
request. Migration 0008 reserves a hosted application URL before starting a
single local Chrome session. The worker records a recognized receipt, keeps
credentials out of the API and leaves ambiguous outcomes for manual review.
