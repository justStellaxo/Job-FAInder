# Missing Files Checklist

This checklist covers high-value files and artifacts that are still missing from the repository or are only placeholders.

## Highest Priority

- `.github/workflows/test.yml`
- `.github/workflows/lint.yml`
- `docs/architecture.md`
- live connector modules under `src/jobfinder_worker/` for real Greenhouse / Lever / company careers intake; the connector contract exists, but current implementations are fixture-backed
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

- dedicated models and migrations for `job_source`
- dedicated models and migrations for `job_posting`
- dedicated models and migrations for `job_snapshot`
- dedicated models and migrations for `job_enrichment`
- dedicated models and migrations for `company_alias`
- dedicated models and migrations for `saved_job`
- dedicated models and migrations for `ignored_job`
- dedicated models and migrations for `shortlist_entry`
- dedicated models and migrations for `workflow_run`
- dedicated models and migrations for `model_run`

## Current Placeholder Areas

- `infra/n8n/` has documentation only and no exported workflows
- source intake is fixture-backed rather than live external integration
- `/app` is now the resume-aware split workspace; detailed jobs are still client-side detail pane state, not routed pages
- resume upload supports text, DOCX, and text-based PDF content; OCR for scanned PDFs is still missing
