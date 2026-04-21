# JobFINDER Search-First Scope

## 1. First Product Increment

The first real product increment is:

`AI-assisted job discovery and research platform`

Not in scope yet:

- automatic applications
- auto-generated submissions
- email sending
- browser auto-apply
- follow-up automation

The goal of the first increment is to make job search dramatically better, faster, and more informed before any submission workflow exists.

## 2. Product Goal For V1

Build a UI where you can:

1. define search criteria
2. run searches across multiple fetchers and research agents
3. collect jobs from different sources
4. enrich each result with company and web context
5. deduplicate and rank results
6. inspect why a result is relevant
7. save, ignore, or shortlist jobs manually

The system should feel like a high-signal research workstation for job hunting.

## 3. Included Scope

- dashboard UI
- search form and filters
- candidate profile and criteria management
- source connectors for ATS and company pages
- multi-fetcher job collection
- enrichment workers
- AI-assisted extraction and scoring
- web search enrichment
- company profile enrichment
- company relationship enrichment
- deduplication and ranking
- shortlist and saved views
- explainability and audit trail

## 4. Excluded Scope

- automated sending
- application generation
- follow-up emails
- inbox automation
- browser form submission

## 5. Agent Responsibilities

### Fetcher agents

- query structured job sources
- fetch company job pages
- collect raw postings and metadata

### Research agents

- inspect the company website
- inspect recent public web results
- summarize business context
- infer product domain
- infer engineering maturity signals
- find ownership relations
- identify parent company / subsidiary relationships
- identify German entity vs foreign parent where possible

### Ranking agents

- compare job requirements against your profile
- explain why a role is relevant
- flag uncertainty
- suggest whether the job belongs in `high priority`, `review`, or `ignore`

## 6. UI Scope

### Search workspace

- criteria editor
- source selection
- run search button
- last run summary
- active filters

### Results explorer

- results table or card grid
- fit score
- source badges
- company badges
- parent/subsidiary indicator
- remote/hybrid/location tags
- missing skills summary
- explanation panel

### Job detail view

- normalized posting
- raw source links
- AI summary
- company summary
- company relationship summary
- evidence/source list
- timeline of fetch and enrichment runs

### Saved and shortlist views

- saved jobs
- ignored jobs
- shortlist jobs
- notes per job

## 7. Core Data Additions

- `search_profile`
- `search_run`
- `search_result`
- `company`
- `company_alias`
- `company_relationship`
- `company_evidence`
- `job_enrichment`
- `web_evidence`
- `saved_job`
- `shortlist_entry`

## 8. Acceptance Criteria

V1 is successful when:

- you can run one search from the UI
- jobs are fetched from multiple sources
- duplicates are reduced
- results include company and web context
- parent/subsidiary relationships are visible where detected
- rankings are explainable
- you can save and shortlist manually

V1 is not blocked on any application submission feature.
