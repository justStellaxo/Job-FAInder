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

Validation:

- `name` must be non-empty
- `salary_min` must be less than or equal to `salary_max`
- duplicate names return `409`

### `GET /api/v1/search-profiles/{profile_id}`

Returns one profile or `404`.

### `PATCH /api/v1/search-profiles/{profile_id}`

Partial update for the same fields as create.

## Search Runs

### `GET /api/v1/search-runs`

Optional query parameter:

- `search_profile_id`

### `POST /api/v1/search-runs`

Request body:

- `search_profile_id`
- `source_names`

Validation:

- `source_names` must be unique
- blank source names are rejected
- unknown `search_profile_id` returns `404`

### `GET /api/v1/search-runs/{run_id}`

Returns one run or `404`.

### `POST /api/v1/search-runs/{run_id}/execute`

Executes the persisted run synchronously through the worker.

Current behavior:

- only executable from `pending` or `failed`
- returns `409` for invalid run state
- persists events, results, summaries, and status changes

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

## Companies

### `GET /api/v1/companies/{company_id}`

Returns:

- company summary fields
- `evidence_items`
- `outgoing_relationships`
- `incoming_relationships`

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

## Planned API Additions

These endpoints are planned by [product-build-plan.md](/home/stella/PycharmProjects/JobFINDER/docs/product-build-plan.md) but are not implemented yet.

### Resumes

- `POST /api/v1/resumes`
- `GET /api/v1/resumes`
- `GET /api/v1/resumes/{resume_id}`
- `POST /api/v1/resumes/{resume_id}/parse`
- `GET /api/v1/resumes/{resume_id}/facts`
- `PATCH /api/v1/search-profiles/{profile_id}/active-resume`

### Detailed Job Context

- `GET /api/v1/jobs/{result_id}/evidence`
- `GET /api/v1/jobs/{result_id}/company-context`
- `GET /api/v1/jobs/{result_id}/resume-match`

### Resume Enhancement

- `POST /api/v1/jobs/{result_id}/resume-enhancement-runs`
- `GET /api/v1/resume-enhancement-runs/{run_id}`
- `PATCH /api/v1/resume-enhancement-suggestions/{suggestion_id}`
- `POST /api/v1/resume-enhancement-runs/{run_id}/draft`

## Source Names Currently Supported

The worker currently accepts these source names:

- `greenhouse`
- `lever`
- `modern-platform`
- `company-careers`

These are fixture-backed at the moment, not live external connectors.
