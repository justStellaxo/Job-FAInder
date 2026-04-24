# Missing Files Checklist

This checklist covers high-value files and artifacts that are still missing from the repository or are only placeholders.

## Highest Priority

- `.github/workflows/test.yml`
- `.github/workflows/lint.yml`
- `docs/architecture.md`
- real connector modules under `src/jobfinder_worker/` for live Greenhouse / Lever / company careers intake
- exported workflow JSON files in `infra/n8n/`

## Documentation Gaps

- `CONTRIBUTING.md`
- `docs/operations.md`
- `docs/data-model.md`
- `docs/release-checklist.md`

## Developer Experience

- `Makefile` or `justfile`
- pre-commit configuration
- optional `.editorconfig`

## Product / Persistence Gaps

These are not just files. They imply schema and service work that does not exist as first-class implementation yet.

- dedicated models and migrations for `resume`
- dedicated models and migrations for `resume_version`
- dedicated models and migrations for `resume_parse`
- dedicated models and migrations for `resume_fact`
- dedicated models and migrations for `profile_resume`
- dedicated models and migrations for `job_source`
- dedicated models and migrations for `job_posting`
- dedicated models and migrations for `job_snapshot`
- dedicated models and migrations for `job_enrichment`
- dedicated models and migrations for `company_location`
- dedicated models and migrations for `company_alias`
- dedicated models and migrations for `evidence_claim`
- dedicated models and migrations for `resume_enhancement_run`
- dedicated models and migrations for `resume_enhancement_suggestion`
- dedicated models and migrations for `resume_draft`
- dedicated models and migrations for `resume_draft_section`
- dedicated models and migrations for `saved_job`
- dedicated models and migrations for `ignored_job`
- dedicated models and migrations for `shortlist_entry`
- dedicated models and migrations for `workflow_run`
- dedicated models and migrations for `model_run`

## Current Placeholder Areas

- `infra/n8n/` has documentation only and no exported workflows
- source intake is fixture-backed rather than live external integration
- `/app` is still the old dashboard; mockup `7. Split` is the basis for the next redesign
- resume upload, profile-from-resume, detailed job pages, and resume enhancement are planned but not implemented
