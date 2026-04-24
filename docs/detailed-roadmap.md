# JobFINDER Detailed Roadmap

The detailed roadmap is now consolidated in [product-build-plan.md](/home/stella/PycharmProjects/JobFINDER/docs/product-build-plan.md).

## Active Milestones

### Milestone 1: Resume-Aware Landing Setup

- landing page in the style of mockup `7. Split`
- manual fields for job title, optional level, city/state/region, home office, or both
- resume upload
- multiple resumes per profile
- AI-generated profile suggestions from uploaded resume

### Milestone 2: Dense Job List

- split table layout
- sortable and filterable result columns
- selected-row preview
- save, ignore, shortlist
- score, evidence, and resume-match visibility

### Milestone 3: Detailed Job Page

- normalized posting
- raw source data
- role requirements
- company/corp overview
- location-specific company context
- workspace/team signals
- evidence and confidence
- resume match and gaps

### Milestone 4: Resume Enhancement

- match selected resume against selected job
- generate truthful suggestions
- require source resume facts
- block unsupported claims
- create approved draft versions

### Milestone 5: Live Intake

- live Greenhouse
- live Lever
- selected company career pages
- source allowlist, snapshots, retry rules, and tests

## Testing Strategy

- unit tests for resume parsing, scoring, matching, and claim validation
- integration tests for resume upload, search run execution, job detail composition, and resume enhancement
- fixture tests for multi-location companies and parent/subsidiary claims
- UI tests for landing setup, split list, detail page, and suggestion approval

## Definition Of Done

- existing API and worker tests still pass
- the current UI flow remains usable while the redesign is built
- new resume/profile/job-detail features include tests before being treated as complete
- AI-generated resume suggestions cannot be persisted as approved unless they are supported or explicitly user-confirmed
