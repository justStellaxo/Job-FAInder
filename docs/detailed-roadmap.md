# JobFINDER Detailed Roadmap

The detailed roadmap is now consolidated in [product-build-plan.md](/home/stella/PycharmProjects/JobFINDER/docs/product-build-plan.md).

## Active Milestones

### Completed Baseline: Resume-Aware Split Workspace

- landing page in the style of mockup `7. Split`
- manual fields for job title, optional level, city/state/region, home office, or both
- TXT, Markdown, DOCX, and text-based PDF resume upload and deterministic parsing
- multiple resumes per profile
- split table layout
- filterable result columns
- selected-row preview
- save, ignore, shortlist
- score, evidence, and resume-match visibility
- normalized posting
- role requirements
- company/corp overview
- location-specific company context
- evidence and confidence
- resume match and gaps
- match selected resume against selected job
- generate truthful suggestions
- require source resume facts
- block unsupported claims
- create approved draft versions

### Milestone 1: Parser And Detail Hardening

- OCR support for scanned/image-only PDF resumes
- first-class raw posting and snapshot tables
- separately routed job detail pages if client-side detail state becomes too constrained
- stronger UI coverage for multiple resumes per profile

### Milestone 2: Live Intake

- live Greenhouse
- live Lever
- selected company career pages
- source allowlist, snapshots, retry rules, and tests

## Testing Strategy

- unit tests for resume parsing, scoring, matching, and claim validation
- integration tests for resume upload, search run execution, job detail composition, and resume enhancement
- fixture tests for multi-location companies and parent/subsidiary claims
- UI tests for landing setup, split list, detail view, and suggestion approval

## Definition Of Done

- existing API and worker tests still pass
- the resume-aware split UI flow remains usable
- new resume/profile/job-detail features include tests before being treated as complete
- AI-generated resume suggestions cannot be persisted as approved unless they are supported or explicitly user-confirmed
