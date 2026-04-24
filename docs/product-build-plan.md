# JobFINDER Product Build Plan

This is the active product plan. It replaces the older generic search-workspace direction with a narrower, buildable flow:

1. landing page and search setup
2. resume upload and profile extraction
3. AI-assisted crawling and enrichment
4. dense job list based on mockup `7. Split`
5. detailed job view
6. honest resume enhancement for the selected role

The product remains human-in-the-loop. It must not auto-apply, invent experience, or hide uncertainty.

## 1. Current Design Decision

Use mockup `7. Split` as the base interaction model.

Why:

- the user can scan many postings in a dense table
- the right-side detail panel keeps context without losing the list
- it supports fast triage for large data sets
- it scales better than card-heavy layouts
- it can expand into a routed full detail page later if the side pane becomes too constrained

The landing/setup page should use the same visual language: restrained, data-first, clear controls, compact spacing, strong table/list typography, and no decorative dashboard noise.

## 2. Research Notes From Current Web Search

The resume enhancement feature should optimize for modern ATS and AI screening behavior without deception.

Observed current patterns:

- ATS and AI screeners still rely on parseable resume structure, standard headings, and clean text extraction.
- Keyword matching is still relevant, but newer systems also evaluate semantic fit, seniority, context, skills, and evidence.
- Skills-based hiring is a current recruiting priority, so the product should map resume facts to concrete job requirements rather than only counting keywords.
- Real ATS parsers can fail or partially parse resumes with complex layouts, headers, footers, tables, images, or incomplete job titles.
- Recruiter tools commonly rank candidates against job requirements and can surface skills, experience, education, and knockout filters.
- Bad formatting, tables, graphics, nonstandard section names, and vague bullets can hurt parsing.
- Good optimization means aligning real experience with job language, not stuffing keywords or making unsupported claims.

Sources checked on April 24, 2026:

- Material Design data tables: https://m1.material.io/components/data-tables.html
- Baymard product table examples and research: https://baymard.com/ecommerce-design-examples/product-table/
- Uxcel table best practices: https://uxcel.com/lessons/tables-best-practices-356
- Greenhouse resume parser support note: https://support.greenhouse.io/hc/en-us/articles/200989175-Unsuccessful-resume-parse
- LinkedIn Future of Recruiting 2025: https://business.linkedin.com/talent-solutions/resources/future-of-recruiting/
- Indeed employer guide to AI resume screening: https://www.indeed.com/hire/c/info/ai-resume-screening
- Recent ATS/resume screening discussion from TechRadar: https://www.techradar.com/pro/75-of-resumes-never-reach-a-human-heres-the-hidden-reason-your-application-is-getting-rejected-by-ai
- Recent ATS format guidance from ATSAlign: https://www.atsalign.com/blog/ats-resume-format
- Recent AI screening overview from TalentSprout: https://www.talentsprout.ai/ai-resume-screening

Implementation consequence:

- Store extracted resume facts separately from generated suggestions.
- Every resume suggestion must be traceable to either the uploaded resume or the job posting.
- The UI must label unsupported gaps as "missing" or "do not claim", not rewrite them into false experience.

## 3. Target User Flow

### Step 1: Landing and Setup

The first screen is the working screen, not marketing.

Fields:

- target job title
- optional job level
- region, state, city
- home office preference
- both location and home office support
- selected sources
- optional salary range
- optional language preferences
- resume upload
- option to infer job title, seniority, skills, and location preferences from an uploaded resume

Behavior:

- user can create a profile from manual fields
- user can upload one or more resumes into the profile
- user can choose one resume as the active baseline
- AI can extract suggested profile fields from a resume, but the user must confirm them

### Step 2: Search Run Creation

The system creates a search run from:

- profile criteria
- selected resume
- selected sources
- source allowlist
- crawl depth and enrichment settings

The crawler fetches postings, normalizes them, deduplicates them, and starts enrichment.

### Step 3: Job List

The list uses the `7. Split` layout:

- left/main: dense sortable table
- right: selected-row preview panel
- persistent filters above the table
- sticky table header
- right-aligned numeric score columns
- compact but readable row density

Core columns:

- fit score
- resume match score
- job title
- company
- location and remote mode
- source
- posted date
- salary if available
- seniority
- must-have match
- missing requirements
- evidence status
- review status

### Step 4: Detailed Job View

Clicking a job opens the detailed view in the split workspace. A separate routed page can be added later if the view needs more space.

Sections:

- normalized posting summary
- raw posting data and source URL
- role responsibilities
- required skills
- preferred skills
- seniority and level inference
- location-specific context
- compensation and contract signals
- fit explanation against selected resume
- missing or weak signals
- company/corp overview
- location-specific company context
- workspace and team signals
- hiring and screening signals
- evidence list with source URLs, timestamps, and confidence
- resume enhancement suggestions
- application notes
- save, ignore, shortlist

Precision rule:

- If a large company has multiple offices, the detail page must separate global company facts from location-specific facts for the job posting.
- A claim about the Munich office, Berlin office, remote team, parent company, or subsidiary must have its own evidence reference or be marked uncertain.

### Step 5: Resume Enhancement

For a selected job, the user can generate an enhanced resume draft.

The draft should:

- reuse real resume facts
- prioritize relevant experience
- mirror truthful job terminology where appropriate
- surface matching skills more clearly
- convert vague bullets into outcome-based bullets when the source resume supports it
- identify missing information the user may add manually
- preserve an audit trail of every change

The draft must not:

- invent employers, titles, dates, degrees, certifications, tools, or metrics
- claim required skills not present in the resume or user-confirmed facts
- hide uncertainty
- create keyword stuffing

The UI should show:

- original resume fact
- job requirement
- suggested rewrite
- reason
- confidence
- user approval state

## 4. Data Model Plan

Add or evolve these objects.

### Profile and Resume

- `candidate_profile`
- `resume`
- `resume_version`
- `resume_parse`
- `resume_fact`
- `profile_resume`

Key fields:

- `resume.original_filename`
- `resume.content_type`
- `resume.storage_path`
- `resume.created_at`
- `resume_version.version_label`
- `resume_parse.parser_version`
- `resume_parse.raw_text`
- `resume_parse.structured_json`
- `resume_fact.fact_type`
- `resume_fact.fact_value`
- `resume_fact.source_span`
- `resume_fact.user_confirmed`

### Search and Job Intake

- `search_profile`
- `search_run`
- `search_run_source`
- `job_source`
- `job_posting`
- `job_snapshot`
- `search_run_result`
- `job_dedupe_group`

Key additions:

- search profile links to selected resume
- raw snapshots keep enough source data to debug extraction
- result rows keep normalized fields for fast list rendering

### Enrichment and Evidence

- `job_enrichment`
- `company`
- `company_location`
- `company_alias`
- `company_relationship`
- `web_evidence`
- `evidence_claim`
- `model_run`

Key additions:

- separate `company_location` for office-specific facts
- separate `evidence_claim` for every important claim
- `model_run` stores prompt version, model, schema version, validation status, latency, and failure reason

### Resume Enhancement

- `resume_enhancement_run`
- `resume_enhancement_suggestion`
- `resume_draft`
- `resume_draft_section`

Key fields:

- selected resume id
- selected job result id
- requirement id or evidence claim id
- original text span
- suggested text
- change type
- truthfulness status
- user decision

Truthfulness statuses:

- `supported`
- `needs_verification`
- `unsupported_do_not_claim`

## 5. API Plan

Keep existing endpoints and add these.

### Profiles and Resumes

- `POST /api/v1/resumes`
- `GET /api/v1/resumes`
- `GET /api/v1/resumes/{resume_id}`
- `POST /api/v1/resumes/{resume_id}/parse`
- `GET /api/v1/resumes/{resume_id}/facts`
- `POST /api/v1/search-profiles/from-resume`
- `PATCH /api/v1/search-profiles/{profile_id}/active-resume`

### Search Setup

- `POST /api/v1/search-runs`
- `POST /api/v1/search-runs/{run_id}/execute`
- `GET /api/v1/search-runs/{run_id}/events`

### Jobs

- `GET /api/v1/jobs`
- `GET /api/v1/jobs/{result_id}`
- `GET /api/v1/jobs/{result_id}/resume-match`

Detailed job context is currently returned through `GET /api/v1/jobs/{result_id}` and `GET /api/v1/companies/{company_id}` rather than separate evidence/context endpoints.

### Resume Enhancement

- `POST /api/v1/jobs/{result_id}/resume-enhancement-runs`
- `GET /api/v1/resume-enhancement-runs/{run_id}`
- `PATCH /api/v1/resume-enhancement-suggestions/{suggestion_id}`
- `POST /api/v1/resume-enhancement-runs/{run_id}/draft`

## 6. AI Pipeline Plan

### Resume Parse Agent

Input:

- uploaded resume text

Output:

- contact fields
- work history
- education
- skills
- projects
- certifications
- languages
- extracted facts with source spans

Quality gates:

- no facts without source span
- no invented dates or metrics
- parser errors visible to user

### Job Extraction Agent

Input:

- raw posting HTML/text

Output:

- title
- seniority
- responsibilities
- required skills
- preferred skills
- location
- remote mode
- salary
- language requirements
- screening-relevant terms

Quality gates:

- required fields validated by schema
- ambiguous seniority marked uncertain
- source URL stored

### Company Research Agent

Input:

- company name
- domain
- job location
- posting URL

Output:

- global company summary
- location-specific summary
- product domain
- hiring/team/workspace signals
- parent/subsidiary relations
- evidence claims

Quality gates:

- location-specific claims require location-specific evidence
- relationship claims require confidence and evidence
- low-confidence claims are shown as uncertain

### Resume Match Agent

Input:

- selected resume facts
- extracted job requirements

Output:

- matched requirements
- weak matches
- missing requirements
- seniority fit
- screening terms to surface
- honest resume improvement opportunities

Quality gates:

- every match maps to resume facts
- missing requirements remain missing
- suggestions cannot become claims without support

## 7. UI Plan

### Landing / Setup Page

Layout:

- top section: search title, level, location/home-office controls
- center: resume upload and active resume selector
- side: AI profile extraction preview
- bottom: source toggles and start button

States:

- no resume yet
- resume uploaded and parsed
- parsed resume needs confirmation
- profile ready
- search running
- search completed
- search failed

### Job List Page

Layout:

- base: mockup `7. Split`
- table first, preview second
- no decorative cards around the table
- filters remain compact and always visible

Preview panel:

- title, company, location
- score breakdown
- top matches
- top missing items
- company confidence
- buttons: open detail, save, ignore, shortlist

### Job Detail Page

Use a structured reading layout:

- header with job identity and actions
- left column for job and resume match
- right column for company, location, and evidence
- bottom area for resume enhancement suggestions

Important visual rules:

- evidence claims must be visually attached to their source
- unsupported resume suggestions must be impossible to approve silently
- score and confidence are separate values

## 8. Rollout Plan

### Phase 0: Alignment and Cleanup

Goal:

- lock this product direction and remove stale docs

Tasks:

- update documentation
- keep current app working
- use `/app/mockups` as reference only

Exit criteria:

- docs point to this plan
- current tests still pass

### Phase 1: Landing Setup and Resume Storage

Goal:

- create profiles with uploaded resumes

Tasks:

- add resume tables and migrations
- add upload endpoint
- add resume parse placeholder
- maintain `/app` landing/setup UI in split style
- support profile creation from manual fields and parsed resume suggestions

Exit criteria:

- user can upload multiple resumes for one profile
- user can select active resume
- tests cover upload metadata and profile linkage

Status:

- implemented for TXT, Markdown, DOCX, and text-based PDF resume payloads; OCR for scanned PDFs remains future work

### Phase 2: Job List Redesign

Goal:

- replace card-heavy results with split table list

Tasks:

- implement dense job table
- implement right-side preview panel
- add filters and score columns
- keep save/ignore/shortlist workflow

Exit criteria:

- user can review many jobs without scrolling through oversized cards
- selected row preview works
- current review tests still pass

Status:

- implemented in `/app` as a dense split table with filters and selected-job detail pane

### Phase 3: Detailed Job View

Goal:

- make each job decision-ready

Tasks:

- add `/app/jobs/{id}` route or client-side detail state
- add detail API composition if needed
- render job requirements, company context, location-specific context, evidence, and resume match

Exit criteria:

- detail page separates posting facts, company facts, location facts, and AI interpretation
- all important claims show evidence or uncertainty

Status:

- implemented as a client-side detail pane; separately routed pages remain optional future work

### Phase 4: Research and Evidence Hardening

Goal:

- make company research precise enough to trust

Tasks:

- add company location model
- add evidence claim model
- add confidence scoring
- add tests for global vs location-specific claims
- improve fetcher provenance and snapshots

Exit criteria:

- big-company multi-location examples render correctly
- low-confidence claims do not appear as facts

Status:

- first persistence slice is implemented with company locations and evidence claims

### Phase 5: Resume Enhancement

Goal:

- help the user tailor a resume honestly for one job

Tasks:

- add resume enhancement data model
- implement match agent
- implement suggestion review UI
- generate a draft from approved suggestions

Exit criteria:

- each suggestion references resume facts and job requirements
- unsupported suggestions are blocked or require manual user input
- no generated draft includes invented experience

Status:

- implemented with deterministic suggestions, decision updates, approval blocking, and draft creation

### Phase 6: Live Connectors and Daily Use

Goal:

- move from fixtures to useful real intake

Tasks:

- live Greenhouse connector
- live Lever connector
- selected company careers connector
- rate limits and source allowlist
- run-level quality metrics

Exit criteria:

- real searches run end to end
- failed sources are visible
- source terms and risk notes are documented

## 9. Plan Evaluation and Tweaks

Original risk:

- building all intelligence first would delay usable UI feedback.

Tweak:

- build the landing/setup and split job list before advanced resume enhancement.

Original risk:

- deep company research can hallucinate or mix locations.

Tweak:

- introduce `company_location` and `evidence_claim` before trusting location-specific summaries.

Original risk:

- resume optimization can become dishonest.

Tweak:

- separate resume facts, suggestions, approvals, and drafts; require source spans for generated changes.

Original risk:

- live crawling can become brittle.

Tweak:

- keep source allowlists, store snapshots, and build connector tests before expanding source count.

Recommended construction order:

1. docs and UI direction
2. resume persistence
3. landing/setup redesign
4. split job list redesign
5. detailed job view
6. evidence claims and location-specific company context
7. resume enhancement workflow
8. live connectors

This sequence gives visible product progress early while keeping the high-risk AI pieces constrained and testable.
