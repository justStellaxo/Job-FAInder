# JobFINDER

`JobFINDER` is a local-first, AI-assisted job search operations platform for software and IT roles.

This repository contains a tested foundation for:

- a FastAPI backend
- shared domain logic for scoring and deduplication
- a worker entrypoint
- Docker-based local infrastructure
- unit, integration, and smoke tests

## Current Scope

Implemented:

- health and planning API endpoints
- search profile CRUD
- persisted search runs, source metadata, run status polling, run events, and result review states
- external search links for LinkedIn, Indeed, StepStone, and XING
- integrated zero-build resume-aware split dashboard served at `/app`
- deterministic job scoring
- selected-resume matching against job requirements
- duplicate detection
- fixture-backed and configurable live worker execution for supported source names
- company intelligence, relationship mapping, location records, evidence claims, and web evidence persistence
- TXT, Markdown, DOCX, and text-based PDF resume storage, deterministic resume parsing,
  profile-from-resume creation, and active resume selection
- resume enhancement suggestions and approved draft generation with truthfulness gates
- deterministic mock-site fixtures and an Ollama dual-model gateway for evaluation work
- worker-side Ollama bootstrap that verifies and pulls required models before runtime
- Docker Compose baseline for `api`, `worker`, `postgres`, `redis`, `n8n`, and `ollama`
- static UI mockup gallery at `/app/mockups`

Still planned:

- broader live source coverage beyond configured Greenhouse, Lever, and company career pages
- first-class raw posting, snapshot, and enrichment tables
- OCR for scanned/image-only PDF resumes
- cross-platform native desktop application (PySide6)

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

- [docs/current-state.md](docs/current-state.md)
- [docs/product-build-plan.md](docs/product-build-plan.md)
- [docs/api.md](docs/api.md)
- [docs/setup.md](docs/setup.md)
- [docs/missing-files-checklist.md](docs/missing-files-checklist.md)
- [docs/search-first-scope.md](docs/search-first-scope.md)
- [docs/detailed-roadmap.md](docs/detailed-roadmap.md)
- [docs/model-eval-testing-plan.md](docs/model-eval-testing-plan.md)
- [docs/architecture.md](docs/architecture.md)

## Roadmap

### ✅ Completed

| Area | Status |
|------|--------|
| FastAPI backend with health, plan, score, and dedupe endpoints | Done |
| Search profile CRUD | Done |
| Search run lifecycle (create → execute → status → cancel → results → events) | Done |
| Job listing and detail for persisted search run results | Done |
| Review actions (`saved`, `shortlisted`, `ignored`) | Done |
| Company intelligence, relationships, locations, evidence, evidence claims | Done |
| Resume upload (TXT, MD, DOCX, text PDF) with deterministic parsing | Done |
| Profile-from-resume creation and active resume selection | Done |
| Resume matching against job requirements | Done |
| Resume enhancement suggestions with truthfulness gates | Done |
| Approved draft generation | Done |
| Scoring and deduplication core logic | Done |
| Fixture-backed worker execution (greenhouse, lever, modern-platform, company-careers) | Done |
| Configurable live Greenhouse, Lever, and company-careers connectors | Done |
| Configurable web-search lead connector via Search APIs | Done |
| Ollama dual-model gateway for evaluation | Done |
| Ollama model bootstrap and pull on worker startup | Done |
| Docker Compose stack (api, worker, postgres, redis, n8n, ollama) | Done |
| Alembic migrations (6 migrations) | Done |
| Unit, integration, acceptance, and smoke test suites | Done |
| Zero-build split-table dashboard at `/app` | Done |
| Static mockup gallery at `/app/mockups` | Done |

### 🚧 In Progress

| Area | Status |
|------|--------|
| Resume matching and enhancement UI | Active |
| Company/corp overview and location-specific context | Active |
| Ollama model cookbook API and management | Active |

### 🔮 Planned

| Area | Priority |
|------|----------|
| PySide6 native desktop application (Linux, Windows, macOS) | High |
| Embedded FastAPI + SQLite local-first runtime for desktop | High |
| Ollama custom model cookbook (create, edit, test, manage) | High |
| Broader live connector coverage beyond configured ATS/company pages | High |
| First-class `job_source`, `job_posting`, `job_snapshot`, `job_enrichment` tables | Medium |
| OCR for scanned/image PDF resumes | Medium |
| CI/CD pipeline (GitHub Actions) | Medium |
| Dedicated `saved_job`, `shortlist_entry`, `workflow_run`, `model_run` tables | Medium |
| Redis-backed job queue (replace DB polling) | Low |
| Exported n8n workflows | Low |
| Pre-commit hooks | Low |

### 📋 Known Gaps

The following gaps have been identified through honest analysis of the current codebase:

**Infrastructure and DevOps:**

- No CI/CD pipeline — no automated test or lint gates on push or PR
- No structured logging — `bootstrap_ollama.py` uses `print()` instead of the `logging` module
- No rate limiting or auth on the API — single-user only, no multi-tenant support
- Redis is configured but unused for caching or job queuing — the worker polls the database every 2 seconds instead of consuming a Redis queue
- No dead-letter queue for permanently failed search runs
- No retry mechanism for failed source fetches (only Ollama requests have retries)

**Data Model:**

- Review state (`saved`, `shortlisted`, `ignored`) is stored as columns on `search_run_results` rather than as first-class tables — this prevents multi-run aggregation and dedicated review workflows
- Missing first-class tables: `job_source`, `job_posting`, `job_snapshot`, `job_enrichment`, `company_alias`, `saved_job`, `ignored_job`, `shortlist_entry`, `workflow_run`, `model_run`
- `n8n` workflow directory contains only documentation, no exported workflow JSON files

**Worker Pipeline:**

- Worker polls the database every 2 seconds — not event-driven, wastes CPU cycles
- No partial-failure isolation: one broken source can fail an entire search run
- No backoff strategy for rate-limited live connector responses
- No snapshot caching: every run re-fetches from the source, no diff detection for changed postings

**UI / UX:**

- Current UI is static HTML/JS — not a real desktop application
- Detail view is client-side state, not routed — no deep-linking, no browser-back
- No keyboard shortcuts for triage actions (save, ignore, shortlist)
- No bulk actions (select-all, multi-select)
- No sorting on the results table (only filtering)
- No pagination or virtual scrolling for large result sets
- No loading states for background worker tasks beyond polling
- No error-recovery UI (failed run has no retry button)
- No settings page in the UI (Ollama models, API keys, source configuration)
- No toast or notification system for asynchronous events
- No dark mode
- No export function for results (CSV or JSON)
- Resume draft editor missing from the frontend (backend exists)
- No model status indicator (Ollama connection state, loaded models)

**Live Source Coverage:**

- Only Greenhouse, Lever, and manually configured company career pages are supported as live sources
- No generic job-board parsers (Indeed, StepStone, XING are linkouts only, not scraped)
- No RSS or Atom feed support
- No robots.txt respect for career-page crawlers

**Resume Workflow:**

- OCR is optional and limited to 3 pages maximum
- No resume comparison view (side-by-side for multiple resumes)
- No resume versioning visible in the UI (database supports it)
- No PDF export for drafts (only Markdown and plain text)
- No template support for resume drafts

**Ollama Integration:**

- `structured_model` and `reasoning_model` are both set to the same model (`batiai/qwen3.6-35b:iq4`) — no actual model differentiation in routing
- No model selection UI
- No custom model management (Modelfile creation, editing, testing)
- No model warmup or pre-loading
- No token count or cost tracking per request
- No fallback chain (structured model down → reasoning model → deterministic fallback)
- No streaming — all requests use `stream=False`, causing long waits without UI feedback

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

`Ollama` is the default AI backbone for parsing resumes, tailoring resumes for a job,
job metadata extraction, and company research summaries. The worker container bootstraps
the local runtime automatically. On startup it waits for the local `ollama` service,
ensures the configured structured and reasoning models are present, and then processes
pending search runs in a database-backed loop.

For local non-Docker runs, enable the runtime explicitly:

```bash
export JOBFINDER_OLLAMA_RUNTIME_ENABLED=true
python -m jobfinder_worker.bootstrap_ollama
python -m jobfinder_worker.main --run-pending-loop
```

Company background research can also attach Search API evidence before Ollama summarizes it:

```bash
export JOBFINDER_COMPANY_RESEARCH_WEB_ENABLED=true
export JOBFINDER_WEB_SEARCH_PROVIDER=brave
export JOBFINDER_BRAVE_SEARCH_API_KEY=<key>
```

Resume drafts created from approved suggestions are editable and can be exported as Markdown
or plain text. Scanned PDF OCR is available when `JOBFINDER_RESUME_OCR_ENABLED=true` and
the host has `pdftoppm` plus `tesseract` installed.

An optional acceptance check against a real local `Ollama` runtime is available for the modern mock-platform corpus:

```bash
JOBFINDER_RUN_OLLAMA_ACCEPTANCE=true .venv/bin/pytest -q -m ollama
```

That acceptance profile now includes:

- direct model-eval checks on the modern fixture corpus
- a real `search_run` worker execution against SQLite
- persisted result verification through `GET /api/v1/search-runs/{id}/results`

`GET /api/v1/search-runs/{id}/results` returns persisted results ordered by `final_score` descending.