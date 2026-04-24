# JobFINDER Implementation Plan

The active implementation plan is now [product-build-plan.md](/home/stella/PycharmProjects/JobFINDER/docs/product-build-plan.md).

## Product Direction

JobFINDER is now built around this flow:

1. landing/setup page in the same style as mockup `7. Split`
2. search profile creation from manual fields or an uploaded resume
3. multiple resumes per profile, with one active resume for a search run
4. AI-assisted job crawling, normalization, dedupe, scoring, and company research
5. dense split job list for high-volume review
6. detailed job view with posting facts, company context, location-specific evidence, and resume-match analysis
7. honest resume enhancement suggestions that never invent experience

The first construction target is not auto-apply. It is a precise job research and resume-preparation workstation.

## Implemented Baseline

1. resume persistence, parsing, profile linkage, and active resume selection
2. `/app` landing/setup controls for target title, level, location/home-office, and resume upload
3. dense split-table result list based on mockup `7. Split`
4. client-side detailed job view with posting facts, company context, evidence claims, and resume-match analysis
5. company location and evidence-claim persistence
6. resume enhancement suggestions and approved draft generation

## Next Build Order

1. add OCR support for scanned/image-only PDF resumes
2. add first-class raw posting, snapshot, and enrichment tables
3. add separately routed full job pages if the detail pane becomes too constrained
4. move fixture-backed source intake toward live connectors
5. export n8n workflows only after the execution path is stable enough to automate

## Engineering Rules

- Resume facts must be stored separately from AI suggestions.
- Resume enhancement must show source resume fact, job requirement, suggestion, and confidence.
- Unsupported claims are blocked or marked `unsupported_do_not_claim`.
- Large-company research must separate global company facts from job-location facts.
- Every important company/location claim needs evidence or an uncertainty marker.
- The UI should optimize for scanning many results, not for decorative dashboard presentation.
