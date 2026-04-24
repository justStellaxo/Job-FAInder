# JobFINDER Alpha Plan

The active alpha plan is now [product-build-plan.md](/home/stella/PycharmProjects/JobFINDER/docs/product-build-plan.md).

## Alpha Goal

The alpha should prove:

`JobFINDER can turn a real resume and job-search intent into researched, ranked job opportunities and truthful resume improvement suggestions.`

Alpha is not auto-apply.

## Alpha Scope

In scope:

- landing/setup page in the style of mockup `7. Split`
- job title, optional level, location/home-office criteria
- resume upload
- multiple resumes per profile
- profile creation from resume
- dense split job list
- detailed job view per posting
- company/corp research with location-specific evidence
- resume match and truthful enhancement suggestions
- manual save, ignore, shortlist

Out of scope:

- browser auto-apply
- email sending
- unsupported resume claims
- unverified company claims shown as facts

## Alpha Milestones

1. resume persistence and upload
2. landing/setup redesign
3. split job list redesign
4. detailed job page
5. company-location evidence model
6. resume enhancement workflow
7. live source connectors

## Alpha Acceptance Criteria

- A profile can contain multiple resumes.
- A user can select one active resume for a search run.
- A search can be started from the landing/setup page.
- Results render in a dense split list.
- A clicked job opens a detailed page with job facts, company facts, location-specific context, evidence, and resume match.
- Resume suggestions are traceable to resume facts and job requirements.
- Unsupported suggestions are blocked or clearly marked.
