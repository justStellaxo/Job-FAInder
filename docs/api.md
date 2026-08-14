# JobFINDER API

This document lists the API that is actually implemented in `src/jobfinder_api/app.py`.

## Health And Demo

### `GET /health`

Returns:

- `status`
- `environment`
- `ollama_host`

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

Runs resume parsing and persists extracted resume facts. When `JOBFINDER_OLLAMA_RUNTIME_ENABLED=true`, parsing uses the configured Ollama gateway and records model metadata in `structured_json`; otherwise it uses the deterministic parser. Repeated calls for the same resume, parser version, and extracted text return the existing parse and do not duplicate facts.

### `GET /api/v1/resumes/{resume_id}/facts`

### `PATCH /api/v1/resume-draft-sections/{section_id}`

Updates one editable resume draft section.

### `GET /api/v1/resume-drafts/{draft_id}/export`

Exports a generated resume draft as `format=markdown` or `format=text`.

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
When `JOBFINDER_OLLAMA_RUNTIME_ENABLED=true`, suggestions are generated through the configured Ollama gateway and constrained to parsed resume facts. Otherwise the deterministic skill/fact fallback is used.

### `GET /api/v1/resume-enhancement-runs/{run_id}`

Returns one enhancement run with suggestions and generated drafts.

### `PATCH /api/v1/resume-enhancement-suggestions/{suggestion_id}`

Request body:

- `user_decision`: `pending`, `approved`, or `rejected`

Unsupported suggestions with `unsupported_do_not_claim` cannot be approved.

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

## Ollama Model Cookbook

### `GET /api/v1/ollama/recipes`

Returns all predefined model recipes.

Fields:

- `recipe_id`
- `name`
- `description`
- `base_model`
- `temperature`
- `num_ctx`
- `system_prompt`
- `default_model_name`

### `GET /api/v1/ollama/recipes/{recipe_id}`

Returns one recipe with the full Modelfile content.

Additional fields:

- `modelfile`

### `GET /api/v1/ollama/models`

Returns all available Ollama models and filters custom (JobFINDER-created) models.

Fields:

- `available_models` — all models known to Ollama
- `custom_models` — models matching the `jf-` prefix
- `custom_model_prefix`

### `POST /api/v1/ollama/models/from-recipe/{recipe_id}`

Creates a custom Ollama model from a predefined recipe.

Returns:

- `name`
- `recipe_id`
- `base_model`
- `system_prompt`
- `modelfile`

### `POST /api/v1/ollama/models/custom`

Creates a custom Ollama model from user-provided parameters.

Request body:

- `name` — model name (the `jf-` prefix is added automatically)
- `base_model` — base Ollama model to build from
- `system_prompt` — system prompt for the model
- `temperature` (optional, default 0.2)
- `num_ctx` (optional, default 8192)
- `top_p` (optional, default 0.9)

### `DELETE /api/v1/ollama/models/{model_name}`

Deletes a custom model from the Ollama runtime.

### `POST /api/v1/ollama/models/{model_name}/test`

Sends a test prompt to a model and returns the response.

Request body:

- `prompt`

Returns:

- `model_name`
- `prompt`
- `response`
- `success`
- `error` (null on success)

### `GET /api/v1/ollama/status`

Returns the current Ollama runtime status.

Fields:

- `online`
- `host`
- `available_models`
- `running_models`
- `structured_model`
- `reasoning_model`
- `custom_model_prefix`
- `custom_models`
- `error` (present when offline)
