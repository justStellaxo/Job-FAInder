# JobFINDER Architecture

This document describes the current repository architecture, not the full target-state roadmap.

## Overview

JobFINDER is currently a Python-first monorepo with:

- a FastAPI application
- shared domain logic for scoring and deduplication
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
- deduplication logic
- sample fixture data used by demo and tests

This package is intentionally independent from the API transport layer.

### `src/jobfinder_worker`

The worker layer contains:

- search run execution
- fixture-backed source fetchers
- mock-site parsers
- company research helpers
- Ollama runtime bootstrap
- Ollama gateway and contract code

Current worker execution can run:

- a preview pipeline without persisted state
- a persisted `search_run` by id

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
2. `POST /api/v1/search-runs/{id}/execute` calls the worker synchronously.
3. The worker fetches source data for each configured source.
4. Jobs are deduplicated and scored against the linked `search_profile`.
5. Optional Ollama extraction is applied when runtime support is enabled.
6. Company context, relationships, and evidence are persisted.
7. `search_run_results`, `search_run_events`, and run summaries are stored.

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
- `web_evidence`

Important limitation:

- there are not yet separate first-class tables for `job_source`, `job_posting`, `job_snapshot`, or `job_enrichment`
- there are not yet resume, resume version, resume fact, company location, evidence claim, or resume enhancement tables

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
- review actions call result-based endpoints under `/api/v1/results/...`
- there is no separate frontend build, bundler, or API gateway layer

## Current Architectural Constraints

- source ingestion is fixture-backed rather than live external integration
- search run execution is synchronous when triggered through the API
- review state is stored on `search_run_results` rather than dedicated review tables
- the active target architecture is described in [product-build-plan.md](/home/stella/PycharmProjects/JobFINDER/docs/product-build-plan.md)

## Near-Term Architectural Gaps

The next meaningful structural additions would be:

- real connector modules for live Greenhouse / Lever / company careers intake
- resume upload and profile linkage
- split-list UI redesign based on mockup `7. Split`
- full job detail pages
- resume enhancement workflow with truthfulness gates
- company-location and evidence-claim persistence
- CI automation
- dedicated data model objects for raw postings, snapshots, and enrichments
- exported `n8n` workflows
- stronger operational docs for local and Docker runs
