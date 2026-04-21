# JobFINDER Detailed Roadmap

## 1. Product Framing

Build `JobFINDER` first as:

- a real tool for high-quality job discovery
- a research workstation for job hunting
- a portfolio project that demonstrates strong engineering

Do not frame the first version as:

- auto-apply bot
- mass application tool
- email automation system

That is the wrong first milestone.

The correct first milestone is:

`AI-assisted job discovery and company research platform`

## 2. First Deliverable

The first deliverable should include:

- a real UI
- multiple fetchers
- search criteria management
- AI-assisted enrichment
- company intelligence
- parent/subsidiary and group mapping where possible
- manual save/ignore/shortlist actions

Out of scope for the first increment:

- auto-apply
- generated submissions
- automated email send
- browser-based submission
- follow-up automation

## 3. End State Vision

Later, the finished system can grow into:

1. multi-source job fetching
2. normalization and deduplication
3. AI-assisted scoring
4. company and web-context enrichment
5. manual shortlist workflow
6. optional draft generation
7. optional controlled submission
8. optional follow-up tracking
9. portfolio-grade dashboards and traces

## 4. Build Order

Build in this order:

1. foundation
2. search workspace
3. source intake
4. company intelligence
5. ranking and explainability
6. save/shortlist workflow
7. later drafting
8. later submission
9. portfolio polish

## 5. Recommended Tech Stack

### Frontend

- `Next.js`
- `TypeScript`
- `Tailwind CSS`

### Backend

- `FastAPI`
- `Pydantic`
- `SQLAlchemy` or `SQLModel`

### Data and jobs

- `PostgreSQL`
- `Redis`
- Python worker process

### Orchestration

- `n8n` for schedules and external workflow triggers

### AI

- `Ollama`
- `qwen3:8b` or `qwen3:14b` first

### Optional later

- `Playwright`, but not for the first deliverable

## 6. Core Modules

### Module A: Search Profile Engine

Stores:

- target roles
- required skills
- nice-to-have skills
- preferred locations
- remote preferences
- salary preferences
- blacklist / whitelist companies
- preferred languages

### Module B: Source Connectors

Responsibilities:

- fetch jobs
- map source payloads into a normalized model
- keep source provenance
- support refresh and incremental sync

Initial connectors:

- Greenhouse
- Lever
- one custom company careers parser

### Module C: Normalization And Deduplication

Responsibilities:

- clean job descriptions
- normalize company/title/location
- deduplicate across sources
- create canonical job records

### Module D: Company Intelligence

Responsibilities:

- resolve a canonical company record
- inspect company website
- classify industry/product area
- infer operating region and general business context
- capture evidence

### Module E: Company Relationship Mapping

Responsibilities:

- infer parent/subsidiary links
- detect same-group brands
- attach confidence and evidence
- flag low-confidence relationships for manual review

### Module F: Ranking Engine

Responsibilities:

- deterministic filtering
- AI-assisted enrichment
- score calculation
- explainability
- relationship-aware ranking adjustments

### Module G: UI Review Layer

Responsibilities:

- run searches
- filter results
- inspect details
- inspect evidence
- save, ignore, and shortlist manually

This is the first important user-facing module.

### Module H: Portfolio Layer

Responsibilities:

- landing page
- architecture section
- metrics dashboard
- screenshots / run history

## 7. Data Model Plan

Create these entities early:

- `candidate_profile`
- `search_profile`
- `search_run`
- `search_result`
- `job_source`
- `job_posting`
- `job_snapshot`
- `job_dedup_group`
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

Important fields for `company_relationship`:

- `from_company_id`
- `to_company_id`
- `relationship_type`
- `confidence`
- `source_url`
- `evidence_text`
- `last_verified_at`

## 8. Execution Phases

## Phase 0: Foundation

### Goal

Create a tested project foundation.

### Tasks

- monorepo structure
- Docker Compose
- base API
- worker entrypoint
- DB and Redis
- linting
- test harness
- CI baseline

### Exit criteria

- local stack boots
- test suite runs
- health endpoint works

## Phase 1: Search Workspace MVP

### Goal

Fetch jobs and expose them in a usable UI.

### Tasks

- build the first UI shell
- create search criteria form
- define normalized job schema
- implement Greenhouse connector
- implement Lever connector
- store raw source payloads
- support search runs
- show basic result list

### Deliverables

- search workspace UI
- source connectors
- result list endpoint
- fixture-based connector tests

### Exit criteria

- one search can be run from the UI
- at least two sources fetch consistently
- failures are visible

## Phase 2: Company Intelligence And Dedupe

### Goal

Turn raw jobs into researched opportunities.

### Tasks

- canonical company resolver
- exact dedupe rules
- fuzzy dedupe rules
- company website enrichment
- web evidence storage
- parent/subsidiary mapping
- relationship confidence scoring

### Deliverables

- company intelligence records
- company relationship records
- evidence-backed detail data

### Exit criteria

- duplicates are reduced
- company context appears on a meaningful share of results
- relationship data is visible when detected

## Phase 3: Ranking And Explainability

### Goal

Produce a result set you would actually trust.

### Tasks

- deterministic filters
- AI extraction
- score aggregation
- explanation output
- uncertainty flags
- save/ignore/shortlist actions

### Deliverables

- ranking endpoint
- explanation panel
- shortlist workflow

### Exit criteria

- rankings are explainable
- irrelevant noise is reduced
- shortlist can be managed manually

## Phase 4: Search Experience Hardening

### Goal

Make the product usable as a daily search tool.

### Tasks

- detail view
- evidence panel
- company relationship badges
- saved view
- shortlist view
- run history
- performance tuning

### Deliverables

- usable daily-search UI
- manual review workflow
- quality metrics

### Exit criteria

- you can search, inspect, save, and shortlist without leaving the app

## Phase 5: Later Expansion

Later phases can include:

- draft generation
- controlled submission
- reply tracking
- follow-up suggestions
- public portfolio dashboard

## 9. Testing Strategy

### Unit tests

- normalizers
- dedupe logic
- criteria filters
- scoring rules
- company canonicalization
- company relationship resolution

### Integration tests

- source payload -> normalized job
- search run -> stored results
- enrichment -> evidence storage
- ranking -> API response

### UI tests

- search form flow
- result filtering
- detail rendering
- save/shortlist actions

### Fixtures

Create fixtures for:

- Greenhouse payloads
- Lever payloads
- company pages
- web evidence snippets
- company relationship cases

Include relationship examples like:

- subsidiary of a German company
- brand owned by a larger EU group
- multiple subsidiaries posting similar roles

## 10. Weekly Plan

### Week 1

- schema planning
- persistence setup
- search profile model

### Week 2

- Greenhouse connector
- Lever connector
- raw job ingestion

### Week 3

- first UI search workspace
- search run trigger
- result list

### Week 4

- dedupe
- company canonicalization
- first ranking pass

### Week 5

- company enrichment
- web evidence storage
- relationship mapping

### Week 6

- detail view
- evidence panel
- save/ignore/shortlist flow

### Week 7

- quality evaluation
- ranking tuning
- coverage metrics

### Week 8

- portfolio-facing polish
- architecture diagrams
- demo narrative

## 11. MVP Definition

The MVP should include only:

- Greenhouse and Lever fetchers
- normalized job storage
- search workspace UI
- dedupe and filtering
- AI enrichment
- company intelligence
- company relationship mapping
- save and shortlist workflow

That is enough for:

- real personal use
- a credible demo
- an interview-ready portfolio project

## 12. What To Delay

Delay these until after MVP:

- application sending
- follow-up automation
- browser auto-apply
- multi-user support
- payment system
- mobile app
- excessive microservices

## 13. Success Criteria

The project is successful if:

- it saves you real time in job discovery
- it finds better opportunities than raw job boards alone
- it gives useful company context
- it surfaces organization relationships where relevant
- it demonstrates serious engineering quality

