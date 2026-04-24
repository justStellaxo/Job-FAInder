# Web Dashboard

`apps/web/` contains the integrated search-and-review dashboard that is served by the FastAPI app at `/app`.

The frontend is intentionally zero-build for now so it can be exercised in tests and local runs without an additional package install step.

Implemented screens:

- search workspace
- run history
- results explorer
- job detail with company context and evidence
- saved / ignored / shortlisted board
- static UI mockup gallery served at `/app/mockups`

Next UI direction:

- use mockup `7. Split` as the basis for the redesign
- turn `/app` into a landing/setup page for target role, optional level, location/home-office, and resume upload
- replace result cards with a dense split table and selected-job preview
- add full detailed job pages with resume match, company/corp context, location-specific evidence, and resume enhancement suggestions
