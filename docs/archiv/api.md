# JobFINDER API

This document lists the API that is actually implemented in `src/jobfinder_api/app.py`.

## Health And Demo

### `GET /health`

Returns:

- `status`
- `environment`

### `GET /api/v1/demo/plan`

Returns a deterministic sample payload built from fixture jobs and the sample profile.

### `GET /api/v1/sources`

Returns configured source connector metadata.

Fields:

- `source_name`
- `connector_kind`
- `live`
- `rate_limit_per_minute`
- `robots_policy`
- `terms_policy`
- `status`
- `description`

## Scoring Utilities

### `POST /api/v1/jobs/score`

Request body:

- `job`
- `profile`

Returns a `JobScore`.

### `POST /api/v1/jobs/dedupe`

Request body:

- `jobs`

Returns a `DedupeResult`.

## Search Profiles

### `GET /api/v1/search-profiles`

Returns all search profiles.

### `POST /api/v1/search-profiles`

Creates a search profile.

Fields:

- `name`
- `target_titles`
- `required_skills`
- `nice_to_have_skills`
- `priority_skills`
- `preferred_locations`
- `remote_preferences`
- `preferred_languages`
- `salary_min`
- `salary_max`
- `blacklisted_companies`
- `whitelisted_companies`
- `active_resume_id`

Validation:

- `name` must be non-empty
- `salary_min` must be less than or equal to `salary_max`
- duplicate names return `409`

### `GET /api/v1/search-profiles/{profile_id}`

Returns one profile or `404`.

### `GET /api/v1/search-profiles/{profile_id}/external-search-links`

Returns linkout search URLs for external platforms using the profile title, location,
and remote preferences.

Current providers:

- LinkedIn
- Indeed
- StepStone
- XING

These are linkout integrations, not scraped result ingestion.

### `PATCH /api/v1/search-profiles/{profile_id}`

Partial update for the same fields as create.

### `POST /api/v1/search-profiles/from-resume`

Creates a search profile from an uploaded resume and optional search setup fields.

Request body:

- `resume_id`
- `name`
- `target_titles`
- `preferred_locations`
- `remote_preferences`
- `required_skills`

Behavior:

- parses available resume facts into profile defaults
- links the resume to the new profile
- sets the resume as the active resume

### `POST /api/v1/search-profiles/{profile_id}/resumes/{resume_id}`

Links an existing resume to an existing profile.

### `PATCH /api/v1/search-profiles/{profile_id}/active-resume`

Request body:

- `resume_id`

Sets or clears the active resume for a profile.

## Resumes

### `POST /api/v1/resumes`

Creates a stored resume from a JSON text payload.

Request body:

- `original_filename`
- `content_type`
- `raw_text`

Current behavior:

- stores the raw text under `JOBFINDER_RESUME_STORAGE_PATH`
- rejects empty payloads and oversized payloads
- returns metadata, checksum, and raw text through the safe `ResumeDetailRead` route model
- does not expose the internal storage path

### `POST /api/v1/resumes/upload`

Creates a stored resume from a multipart file upload.

Supported formats:

- TXT
- Markdown
- DOCX
- text-based PDF
- scanned/image-only PDF when `JOBFINDER_RESUME_OCR_ENABLED=true` and local OCR tools exist

Current behavior:

- stores the original uploaded bytes under `JOBFINDER_RESUME_STORAGE_PATH`
- extracts readable text with `python-docx` for DOCX and `pypdf` for PDF
- can OCR scanned PDFs through `pdftoppm` and `tesseract` when enabled
- rejects encrypted PDFs, scanned/image-only PDFs without configured OCR tooling, malformed PDF/DOCX files, unsupported formats, empty payloads, and oversized payloads

### `GET /api/v1/resumes`

Returns all stored resumes.

Privacy note: this response uses `ResumeSummaryRead` and excludes `raw_text` and `storage_path`.

### `GET /api/v1/resumes/{resume_id}`

Returns one stored resume or `404`.

Privacy note: `ResumeDetailRead` includes extracted `raw_text` for detail views but excludes internal `storage_path`.

### `POST /api/v1/resumes/{resume_id}/parse`

With AI enabled and a key configured, parsing sends extracted text to the Responses API and records model metadata in `structured_json`. The cache key includes the resume ID, text, parser version, endpoint, model and prompt version. Reanalysis adds newly discovered facts while retaining manual corrections.

### `GET /api/v1/resumes/{resume_id}/facts`

### `PATCH /api/v1/resume-draft-sections/{section_id}`

Updates one editable resume draft section.

### `GET /api/v1/resume-drafts/{draft_id}/export`

`format=markdown` and `format=text` include the private review worksheet.
`format=docx` exports the resume and targeted experience in an editable Word
document. The original file's layout is not preserved. Creating a draft requires
`approved_only=true` (default); only supported suggestions with evidence qualify.

Returns extracted facts for one resume.

## Search Runs

### `GET /api/v1/search-runs`

Optional query parameter:

- `search_profile_id`

### `POST /api/v1/search-runs`

Request body:

- `search_profile_id`
- `resume_id`
- `source_names`

Validation:

- `source_names` must be unique
- blank source names are rejected
- unknown `search_profile_id` returns `404`
- missing `resume_id` defaults to the profile active resume when one is set

### `GET /api/v1/search-runs/{run_id}`

Returns one run or `404`.

### `POST /api/v1/search-runs/{run_id}/execute`

Queues the persisted run for background execution. Add `?sync=true` for local/test
diagnostics that need the request to block until the worker finishes.

Current behavior:

- executable from `pending`, `failed`, or `cancelled`
- returns `409` for invalid run state
- default mode records a `queued` event and schedules worker execution after the response
- `sync=true` persists events, results, summaries, and status changes before returning

### `POST /api/v1/search-runs/{run_id}/cancel`

Cancels a run in `pending`, `queued`, `running`, or `failed` status.

### `GET /api/v1/search-runs/{run_id}/status`

Returns compact polling state:

- `status`
- `completed_at`
- `error_message`
- `summary_json`
- `sources`
- `result_count`
- `latest_event`

### `GET /api/v1/search-runs/{run_id}/results`

Returns persisted `search_run_results` ordered by `final_score` descending.

### `GET /api/v1/search-runs/{run_id}/events`

Returns the recorded run event stream.

## Jobs

### `GET /api/v1/jobs`

Optional query parameters:

- `search_run_id`
- `review_status`
- `fit_band`
- `source_name`

Returns persisted `search_run_results`.

### `GET /api/v1/jobs/{result_id}`

Returns one persisted result or `404`.

The response includes:

- posting fields
- scoring fields
- company summary fields
- `evidence_items`
- `evidence_claims`
- `resume_match`

### `GET /api/v1/jobs/{result_id}/resume-match`

Returns the persisted resume match for a result or `null`.

## Companies

### `GET /api/v1/companies/{company_id}`

Returns:

- company summary fields
- `evidence_items`
- `locations`
- `evidence_claims`
- `outgoing_relationships`
- `incoming_relationships`

## Resume Enhancement

### `POST /api/v1/jobs/{result_id}/resume-enhancement-runs`

Creates a resume enhancement run for one result.

Request body:

- `resume_id`

If omitted, the result resume match resume is used when available.
With AI enabled and a key configured, suggestions use the Responses API and are constrained to parsed resume facts. Local rules handle missing keys and provider failures.

### `GET /api/v1/resume-enhancement-runs/{run_id}`

Returns one enhancement run with suggestions and generated drafts.

### `PATCH /api/v1/resume-enhancement-suggestions/{suggestion_id}`

Request body:

- `user_decision`: `pending`, `approved`, or `rejected`

Approval requires `supported` and a confirmed source fact on this resume. The
server rechecks the evidence when generating a draft.

### `POST /api/v1/resume-enhancement-runs/{run_id}/draft`

Creates a draft from approved supported suggestions.

### `GET /api/v1/companies/{company_id}/relationships`

Returns company relationships only.

## Review Actions

The implemented review endpoints are result-based, not job-based.

### `POST /api/v1/results/{result_id}/save`

### `POST /api/v1/results/{result_id}/shortlist`

### `POST /api/v1/results/{result_id}/ignore`

Request body:

- `note`

Behavior:

- updates `review_status`
- stores `review_notes`
- appends a run event for the action

## Workspace operations

- `GET /api/v1/boards/providers` returns the provider catalogue with example IDs,
  company ID hints and the public feed flag. Feeds use `slug: "latest"`.
- `POST /api/v1/applications/bundle` takes `run_id`, `resume_id`, `result_ids`
  (up to 20), `limit` (1–10) and `use_ai` (default false). It creates suggestion
  history for eligible jobs; it never opens an application form.
- `POST /api/v1/applications/browser` requires an approved snapshot, exact
  result, draft and recipient, contact values and either `fill_only` or
  `approve_and_send`. Both actions can transmit personal data. Get explicit
  user permission for each request. A duplicate attempt returns 409.
- `GET /api/v1/applications/browser` returns the session state.
  `POST /api/v1/applications/browser/{id}/continue` resumes after manual answers;
  `POST /api/v1/applications/browser/{id}/stop` requests closure.

- `GET /api/v1/boards` lists saved public board IDs, counts and last successful check.
- `POST /api/v1/boards/preview` accepts `{"provider":"greenhouse","slug":"hellofresh"}`.
  Use `?save=true` to persist it. Send the returned `name` in `source_names`.
  `DELETE /api/v1/boards/{name}` removes it. A run with some failing sources
  has status `partial`; consult individual source statuses.
- `GET /api/v1/tracker/{profile_id}` returns the latest reviewed posting per
  identity, excluding ignored or unreviewed jobs. `PATCH /api/v1/results/{id}/review`
  accepts `review_status` and `note`. Statuses: `unreviewed`, `saved`, `shortlisted`,
  `check_submission`, `applied`, `interview`, `offer`, `rejected`, `ignored`.
- `GET /api/v1/resumes/{id}/analysis` returns metadata. `POST /api/v1/resumes/{id}/parse?refresh=true`
  bypasses the cache. `PATCH /api/v1/resumes/{id}/facts/{fact_id}` takes
  `{"value":"Python","confirmed":true}`. A skill edit must match source text.
- `GET /api/v1/jobs/{id}/enhancements` returns previous suggestions and drafts.
- `DELETE /api/v1/resumes/{id}` and `DELETE /api/v1/search-profiles/{id}` remove
  stored personal data as described in [operations](operations.md).

## Source Names Currently Supported

The worker currently accepts these source names:

- `greenhouse`
- `lever`
- `modern-platform`
- `company-careers`
- `web-search`

These are fixture-backed by default. When live connectors are enabled and configured,
`greenhouse`, `lever`, and `company-careers` fetch real postings from configured
company boards/sites.
When web search is enabled and configured, `web-search` imports Search API result URLs
and snippets as job leads.

## Local AI settings

`GET /api/v1/ai/settings` returns `enabled`, `key_configured`, `model`, `job_limit`
and `base_url`. A configured key does not imply a successful provider request.

`PUT /api/v1/ai/settings` accepts `{"enabled":true,"model":"gpt-6.2-sol","job_limit":5}`.
The optional `X-Jobfinder-Api-Key` request header replaces the key in memory.
Omit it to retain the current key. The endpoint is controlled by server configuration.
Changes affect the single server process until restart.

`POST /api/v1/ai/test` sends a small paid probe to the configured model. Returns
`{"status":"ok"}`, 409 if disabled or unconfigured, or 502 for a provider failure.
