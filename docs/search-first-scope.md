# JobFINDER Search-First Scope

The active scope is defined in [product-build-plan.md](/home/stella/PycharmProjects/JobFINDER/docs/product-build-plan.md).

## V1 Product Increment

V1 is now:

`resume-aware AI job discovery, company research, and honest resume preparation`

The core flow is:

1. create a search setup from job title, optional level, location/home-office preference, and resume
2. store multiple resumes per profile
3. infer editable search criteria from an uploaded resume
4. crawl and enrich job postings
5. show results in a dense split table based on mockup `7. Split`
6. open a detailed job page with posting facts, company/corp context, location-specific evidence, and resume fit
7. generate truthful resume enhancement suggestions for that job
8. save, ignore, or shortlist manually

## In Scope

- landing/setup page
- resume upload and parse
- profile generation from resume
- multi-resume profile support
- job crawling from allowed sources
- normalized job list
- AI extraction and scoring
- precise company and location-specific research
- detailed job page
- resume-match analysis
- honest resume enhancement suggestions
- manual save, ignore, shortlist

## Out Of Scope

- auto-apply
- email sending
- browser form submission
- generated claims that are not supported by the resume
- unverified company/location claims shown as facts

## Acceptance Criteria

V1 is successful when:

- a profile can hold multiple resumes
- one resume can be selected for a search run
- a search can be started from the landing/setup page
- the job list is scannable with many rows
- the detail page separates job facts, company facts, location facts, evidence, and AI interpretation
- resume suggestions are traceable to resume facts and job requirements
- unsupported suggestions are blocked or clearly marked
