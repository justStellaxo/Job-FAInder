# JobFINDER Implementation Plan

The active implementation plan is now [product-build-plan.md](/home/stella/PycharmProjects/JobFINDER/docs/product-build-plan.md).

## Product Direction

Build JobFINDER around this flow:

1. landing/setup page in the same style as mockup `7. Split`
2. search profile creation from manual fields or an uploaded resume
3. multiple resumes per profile, with one active resume for a search run
4. AI-assisted job crawling, normalization, dedupe, scoring, and company research
5. dense split job list for high-volume review
6. detailed job page with posting facts, company context, location-specific evidence, and resume-match analysis
7. honest resume enhancement suggestions that never invent experience

The first construction target is not auto-apply. It is a precise job research and resume-preparation workstation.

## Build Order

1. update docs and keep the existing app stable
2. add resume persistence and upload APIs
3. redesign `/app` as the landing/setup page
4. replace the card-heavy result explorer with the split table layout
5. build full job detail pages
6. add evidence claims and company-location precision
7. add resume enhancement suggestions and approved draft generation
8. move fixture-backed source intake toward live connectors

## Engineering Rules

- Resume facts must be stored separately from AI suggestions.
- Resume enhancement must show source resume fact, job requirement, suggestion, and confidence.
- Unsupported claims are blocked or marked `unsupported_do_not_claim`.
- Large-company research must separate global company facts from job-location facts.
- Every important company/location claim needs evidence or an uncertainty marker.
- The UI should optimize for scanning many results, not for decorative dashboard presentation.
