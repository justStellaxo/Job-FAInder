# JobFINDER Alpha Plan

## 1. Alpha Goal

The alpha version should prove one thing:

`JobFINDER can find, enrich, rank, and present relevant IT jobs in a usable UI.`

Alpha is not about sending applications.
Alpha is not about full automation.
Alpha is not about perfect company intelligence coverage.

Alpha is successful if it already saves you real time during job search.

## 2. Alpha Scope

### In scope

- search profile management
- search workspace UI
- Greenhouse fetcher
- Lever fetcher
- one generic company careers fetcher
- job normalization
- deduplication
- deterministic filtering
- AI-assisted job enrichment
- company intelligence enrichment
- basic company relationship mapping
- results explorer
- job detail view
- manual save / ignore / shortlist
- search run history
- logs and test coverage

### Out of scope

- auto-apply
- email sending
- browser auto-apply
- follow-up automation
- multi-user system
- public deployment hardening
- advanced agent swarm logic

## 3. Alpha User Story

The alpha user flow should be:

1. create or edit a search profile
2. choose sources and filters
3. run a search
4. wait for ingestion and enrichment
5. inspect ranked jobs in the UI
6. open a job detail page
7. review company context and evidence
8. mark the job as `ignore`, `saved`, or `shortlisted`

If this flow works well, alpha works.

## 4. Alpha Architecture

### Frontend

- `Next.js`
- `TypeScript`
- `Tailwind`

### Backend

- `FastAPI`
- `Pydantic`
- `SQLAlchemy` or `SQLModel`

### Data and infra

- `PostgreSQL`
- `Redis`
- local file storage for fixtures and evidence snapshots

### AI and orchestration

- `Ollama`
- `qwen3:8b` or `qwen3:14b`
- `n8n` only for scheduled search runs later in alpha, not as the core backend

## 5. Alpha Data Model

These models are required before UI work becomes real.

### Search models

- `search_profile`
- `search_run`
- `search_run_source`

### Job models

- `job_source`
- `job_posting`
- `job_snapshot`
- `job_score`
- `job_enrichment`
- `saved_job`
- `shortlist_entry`

### Company models

- `company`
- `company_alias`
- `company_relationship`
- `company_evidence`
- `web_evidence`

### System models

- `workflow_run`
- `model_run`

## 6. Alpha API Surface

The alpha API should include:

### Search profile

- `GET /api/v1/search-profiles`
- `POST /api/v1/search-profiles`
- `GET /api/v1/search-profiles/{id}`
- `PATCH /api/v1/search-profiles/{id}`

### Search runs

- `POST /api/v1/search-runs`
- `GET /api/v1/search-runs`
- `GET /api/v1/search-runs/{id}`

### Results

- `GET /api/v1/jobs`
- `GET /api/v1/jobs/{id}`
- `POST /api/v1/jobs/{id}/save`
- `POST /api/v1/jobs/{id}/ignore`
- `POST /api/v1/jobs/{id}/shortlist`

### Company data

- `GET /api/v1/companies/{id}`
- `GET /api/v1/companies/{id}/relationships`

### Health and diagnostics

- `GET /health`
- `GET /api/v1/demo/plan`

## 7. Alpha UI Screens

### Screen 1: Search workspace

Must include:

- search profile selector
- filters form
- source toggles
- run search button
- status of current/last run

### Screen 2: Results explorer

Must include:

- list/table of jobs
- score
- source badges
- company name
- parent/subsidiary indicator if known
- location / remote type
- save / ignore / shortlist actions

### Screen 3: Job detail

Must include:

- normalized job content
- extracted skills
- score explanation
- company summary
- relationship summary
- evidence/source links

### Screen 4: Saved and shortlist views

Must include:

- saved jobs
- shortlisted jobs
- quick filters

## 8. Alpha Intelligence Scope

### Job enrichment

Extract:

- title category
- seniority
- required skills
- preferred skills
- remote type
- location hints
- stack keywords

### Company enrichment

Collect:

- website
- product domain
- industry
- headquarters
- rough company size hint
- hiring relevance notes

### Relationship mapping

Support these relationship types in alpha:

- `parent`
- `subsidiary`
- `same-group`
- `brand`
- `unknown`

Alpha relationship mapping should be conservative.
If confidence is low, store the evidence but do not overstate the relationship.

## 9. Alpha Search Pipeline

The pipeline for a single search run should be:

1. load `search_profile`
2. create `search_run`
3. trigger selected fetchers
4. store raw jobs
5. normalize jobs
6. deduplicate jobs
7. resolve company records
8. enrich jobs
9. enrich companies
10. map company relationships
11. score and rank jobs
12. expose results in UI

## 10. Alpha Milestones

## Milestone A: Persistence And Search Profile

### Deliverables

- database schema
- migrations
- search profile CRUD
- initial fixtures

### Exit criteria

- profiles can be created and edited
- tests cover schema and CRUD

## Milestone B: Source Intake

### Deliverables

- Greenhouse fetcher
- Lever fetcher
- generic company careers fetcher
- raw payload storage
- search run creation

### Exit criteria

- at least 2 sources return real jobs
- source failures are logged cleanly
- fixture-based parser tests pass

## Milestone C: Normalization And Dedupe

### Deliverables

- normalized job schema
- title/location normalization
- exact dedupe
- fuzzy dedupe

### Exit criteria

- duplicates are visibly reduced
- test fixtures cover duplicate scenarios

## Milestone D: Enrichment

### Deliverables

- job enrichment worker
- company enrichment worker
- evidence storage
- model run logging

### Exit criteria

- enriched fields appear in the DB and API
- schema validation passes
- low-confidence outputs are flagged

## Milestone E: Ranking

### Deliverables

- rules engine
- AI-assisted scoring
- explanation output
- ranking endpoint

### Exit criteria

- ranked results feel useful
- score explanation is visible in the UI

## Milestone F: UI Alpha

### Deliverables

- search workspace
- results explorer
- job detail page
- save / ignore / shortlist actions

### Exit criteria

- one complete search can be run and reviewed in the UI
- jobs can be manually triaged without leaving the app

## 11. Sprint Plan

## Sprint 1

Build:

- DB schema
- migrations
- search profile API
- seed fixtures

Test:

- model tests
- CRUD API tests

## Sprint 2

Build:

- Greenhouse connector
- Lever connector
- raw ingestion pipeline

Test:

- parser fixture tests
- integration tests from fetcher to stored jobs

## Sprint 3

Build:

- generic careers parser
- normalization
- dedupe
- search run endpoint

Test:

- normalization tests
- dedupe tests
- search run integration tests

## Sprint 4

Build:

- Ollama gateway
- job enrichment
- first company enrichment
- evidence records

Test:

- schema validation tests
- mocked enrichment integration tests
- fallback and failure tests

## Sprint 5

Build:

- ranking logic
- explanation output
- company relationship mapping

Test:

- ranking tests
- company relationship fixture tests
- API response tests

## Sprint 6

Build:

- search workspace UI
- results explorer
- detail page
- save / ignore / shortlist

Test:

- UI component tests
- UI flow tests
- end-to-end alpha smoke flow

## 12. Testing Suite For Alpha

No alpha feature should be accepted without tests.

### Unit tests

Required for:

- normalization
- dedupe
- criteria filtering
- score calculation
- company canonicalization
- relationship mapping

### Integration tests

Required for:

- fetcher -> parser -> DB
- search run -> enrichment -> ranking
- save / shortlist state changes

### API tests

Required for:

- profile endpoints
- search run endpoints
- job detail endpoint
- save / ignore / shortlist endpoints

### UI tests

Required for:

- search form submission
- results rendering
- detail view rendering
- manual triage actions

### Smoke tests

Required for:

- app boot
- API health
- compose file shape
- worker pipeline preview

## 13. Alpha Fixtures

Create and maintain fixtures for:

- Greenhouse job payloads
- Lever job payloads
- company careers HTML pages
- company about pages
- company relationship evidence snippets
- ranking examples
- duplicate job examples

Use fixtures to test edge cases like:

- same job from Greenhouse and Lever
- German subsidiary of foreign parent
- foreign subsidiary of German parent
- multiple brands under one holding
- poor-quality company pages

## 14. Alpha Quality Gates

Alpha is not done unless these gates pass:

- `ruff check .`
- `pytest`
- migration tests
- API integration tests
- UI smoke tests

Manual acceptance check:

- run one search
- inspect one enriched result
- inspect one company relationship
- save one job
- shortlist one job

## 15. Alpha Acceptance Criteria

The alpha is acceptable when:

- one configured search profile can fetch from multiple sources
- fetched jobs are normalized and deduplicated
- results are ranked and explainable
- company context is visible
- relationship data is shown where available
- the UI supports manual triage
- the system is stable enough for your own daily use

## 16. Risks

### Technical risks

- generic company parser may be brittle
- company relationship mapping may be noisy
- local model latency may slow enrichment
- UI scope may balloon too early

### Mitigations

- keep connectors source-specific where possible
- store evidence and confidence for every relationship claim
- keep enrichment async
- keep first UI focused on search and review only

## 17. Recommended Alpha Build Order

Build in this exact order:

1. DB schema and migrations
2. search profile CRUD
3. Greenhouse and Lever fetchers
4. search run orchestration
5. normalization and dedupe
6. enrichment pipeline
7. ranking API
8. company relationships
9. search UI
10. save / shortlist workflow
11. end-to-end alpha tests

## 18. Definition Of Done

Alpha is done when:

- the tested stack boots locally
- you can run a real search from the UI
- results are good enough to use manually
- no submission automation is required
- the project already looks like a serious portfolio piece

