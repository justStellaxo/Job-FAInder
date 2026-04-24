# JobFINDER Use-Case Execution Plan

The active execution plan is now [product-build-plan.md](/home/stella/PycharmProjects/JobFINDER/docs/product-build-plan.md).

## Target End-To-End Use Case

1. User opens the landing/setup page.
2. User enters target job title, optional level, location or home-office preference.
3. User uploads one or more resumes.
4. User creates or updates a profile from manual input and confirmed resume-derived suggestions.
5. User starts a search run.
6. Worker fetches jobs from allowed sources.
7. System normalizes, deduplicates, scores, and enriches jobs.
8. Company research separates global company facts from location-specific job facts.
9. User reviews jobs in the dense split table.
10. User opens the detailed job view.
11. User reviews evidence, company context, resume match, and gaps.
12. User generates truthful resume enhancement suggestions.
13. User approves or rejects suggestions.
14. User saves, ignores, or shortlists the job manually.

## Implemented Construction Baseline

1. Add resume persistence and upload metadata.
2. Add resume parsing and extracted fact model.
3. Link search profiles to multiple resumes and one active resume.
4. Redesign `/app` as the landing/setup page.
5. Replace the result cards with the split table list.
6. Build detailed job views.
7. Add company-location and evidence-claim models.
8. Add resume enhancement runs, suggestions, and draft generation.

## Next Construction Order

1. Add OCR support for scanned/image-only PDF resumes.
2. Add raw posting and snapshot persistence.
3. Add routed full job pages if the split detail pane becomes too constrained.
4. Move fixture-backed sources toward live connectors.

## Non-Goals

- auto-apply
- browser automation
- email sending
- unsupported resume claims
- unverified company claims shown as facts

## Acceptance Gates

- Every new persistence object has migration and tests.
- Every AI output has schema validation.
- Every company/location claim has evidence or uncertainty.
- Every resume suggestion links to resume facts and job requirements.
- Existing review actions remain manual.
