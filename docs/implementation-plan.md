# JobFINDER Implementation Plan

## 1. Product Goal

Build `JobFINDER` as two products in one:

1. A practical job discovery and research platform for IT/programmer roles.
2. A strong portfolio project that demonstrates modern engineering, local AI, workflow automation, observability, testing, and product thinking.

The first release should optimize for:

- high-quality multi-source job fetching
- strong profile-based ranking
- rich company and web-context enrichment
- manual search and shortlist workflow in a real UI
- clear demo value for recruiters and hiring managers

Do **not** start with automated applications. The first product increment should stop at search, enrichment, ranking, and manual shortlist handling.

## 2. Recommended Product Scope

### Core user flow for the first release

1. Collect jobs from selected sources.
2. Normalize and deduplicate them.
3. Enrich each job with AI extraction, fit scoring, and company intelligence.
4. Expand company context via web research and relationship mapping.
5. Rank jobs by relevance and effort.
6. Review results in the UI.
7. Save, ignore, or shortlist manually.

### Portfolio-facing value

Expose:

- dashboard for pipeline visibility
- explainable AI scoring
- evidence-backed company context
- parent/subsidiary mapping where detected
- workflow history
- agent traces / audit logs
- recruiter-facing case study content
- metrics: jobs fetched, enriched, deduplicated, shortlisted

## 3. Product Principles

- `Human-in-the-loop` first.
- `API-first` for job intake wherever possible.
- `Deterministic pipeline` around the LLM using schemas and validators.
- `Local AI by default` for privacy and portfolio differentiation.
- `Observable` from day one.
- `Testable` at each layer.
- `Evidence-backed enrichment` for company and relationship claims.

## 4. Stack Recommendation

### Recommended architecture

- Frontend: `Next.js` + `TypeScript`
- Backend API: `FastAPI`
- Worker layer: Python workers for scraping, parsing, scoring, enrichment, and research
- Workflow orchestration: `n8n`
- Local LLM runtime: `Ollama`
- Database: `PostgreSQL`
- Queue: `Redis`
- Search/filtering: PostgreSQL first, optional `Meilisearch` later
- Observability: structured logs first, OpenTelemetry later

### Local AI recommendation

Use a split-model approach:

- `qwen3:8b` or `qwen3:14b` for extraction, classification, and ranking support
- larger models only for experiments

For the product itself, smaller local models with structured outputs are more reliable operationally.

## 5. Recommended System Architecture

### `web`

- dashboard
- search workspace
- results explorer
- company intelligence views
- portfolio case-study pages

### `api`

- profile management
- search run endpoints
- job CRUD
- company intelligence endpoints
- scoring endpoints
- analytics endpoints

### `worker`

- fetchers
- parsers
- deduplication
- company enrichment
- web enrichment
- relationship mapping

### `automation`

- `n8n` workflows for scheduled collection and notifications

### `llm-gateway`

- wraps Ollama
- enforces JSON schema outputs
- versioned prompts
- retries and fallback logic

## 6. Main Data Objects

- `candidate_profile`
- `search_profile`
- `search_run`
- `job_source`
- `job_posting`
- `job_snapshot`
- `job_score`
- `job_enrichment`
- `company`
- `company_alias`
- `company_relationship`
- `company_evidence`
- `web_evidence`
- `saved_job`
- `shortlist_entry`
- `workflow_run`
- `model_run`

## 7. Source Strategy

### Safe / preferred sources

- company career pages
- public ATS feeds
- RSS feeds
- selected web search results for enrichment
- curated email alerts
- your own saved company lists

### Strong first targets

- Greenhouse boards/API-backed pages
- Lever postings/API-backed pages
- selected company sites with stable HTML

### Avoid for v1

- brittle anti-bot-heavy scraping
- boards with unclear automation terms
- CAPTCHA-heavy flows
- auto-apply fantasies

## 8. Search-First Strategy

Create three result handling modes:

### Mode A: `Ignore`

- result is recorded as not relevant

### Mode B: `Saved`

- result is worth revisiting

### Mode C: `Shortlisted`

- result is a strong manual application candidate

Submission comes later. The first version should stop here.

## 9. AI Responsibilities

Use the LLM for:

- extract required skills, seniority, location, stack
- classify job fit
- explain fit score
- summarize company context
- infer product/business domain
- infer company relationships from evidence
- suggest missing skills in your profile

Do **not** let the LLM alone decide:

- whether two companies are definitively the same legal entity without evidence
- whether a site permits automation
- whether to auto-send anything

## 10. Non-AI Rules Engine

Implement deterministic gates before the model can rank highly:

- location filter
- salary / remote preference filter
- blacklist / whitelist companies
- duplicate prevention by company + title + ATS id
- required confidence threshold
- mandatory manual review for low-confidence company-relationship claims

## 11. Phased Delivery Plan

### Phase 0: Foundation

Goal:

- define scope
- choose stack
- set up local dev infra
- create architecture docs

### Phase 1: Search Workspace MVP

Goal:

- fetch jobs reliably and surface them in a usable UI

Deliverables:

- search workspace UI
- connectors for Greenhouse and Lever
- normalized job schema
- deduplication logic
- scheduled fetch workflows

Exit criteria:

- fetch at least 200 jobs from configured sources
- one search can be triggered and reviewed in the UI
- dedupe accuracy is acceptable

### Phase 2: Enrichment and Company Intelligence

Goal:

- turn raw jobs into researched opportunities

Deliverables:

- candidate profile model
- company entity model
- web evidence storage
- company relationship mapping
- rules-based fit filters
- LLM enrichment and score explanation
- review dashboard

Exit criteria:

- jobs are ranked consistently
- score explanation is visible
- company context is visible in the UI
- manual reviewers can save or shortlist from UI

### Phase 3: Search Experience Hardening

Goal:

- make the product usable as a daily search workstation

Deliverables:

- result explorer
- detail view
- evidence panel
- save / ignore / shortlist workflow
- quality metrics

## 12. Recommended MVP Cut

If you want to ship fast, build this first:

1. Greenhouse + Lever fetchers
2. PostgreSQL schema
3. search workspace UI
4. rules engine + AI enrichment
5. company intelligence + relationship mapping
6. shortlist dashboard
7. manual save/ignore/shortlist flow

This is already strong enough for real use and portfolio value.

## 13. Stretch Goals

- browser extension to save jobs into the pipeline
- company intelligence enrichment from multiple evidence sources
- interview prep mode per shortlisted application
- public anonymized analytics dashboard

## 14. Immediate Next Steps

1. Define DB schema for jobs, companies, search runs, and evidence.
2. Implement Greenhouse and Lever fetchers.
3. Add company canonicalization and evidence storage.
4. Build the first search workspace UI.
5. Add ranking API and explanation output.

## 15. Suggested Monorepo Layout

```text
JobFINDER/
  apps/
    web/
    api/
    worker/
  packages/
    shared/
    prompts/
    source-adapters/
    ui/
  infra/
    docker/
    n8n/
  docs/
    implementation-plan.md
    detailed-roadmap.md
    search-first-scope.md
  tests/
    fixtures/
    e2e/
```

## 16. Final Recommendation

Build `JobFINDER` as an `AI-assisted job discovery and research platform` first, not as a blind auto-applier.

The strongest first version is:

- automated discovery
- automated enrichment
- relationship-aware ranking
- human-controlled shortlisting

That gives you strong automation value immediately while keeping the first version focused and shippable.
