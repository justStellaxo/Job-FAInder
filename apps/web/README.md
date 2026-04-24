# Web Dashboard

`apps/web/` contains the integrated search-and-review dashboard that is served by the FastAPI app at `/app`.

The frontend is intentionally zero-build for now so it can be exercised in tests and local runs without an additional package install step.

Implemented screens:

- landing/setup strip for title, optional level, location/home-office, and resume upload
- run history
- dense split-table result review based on mockup `7. Split`
- selected-job detail pane with company context, location-specific claims, evidence, resume match, review actions, and resume enhancement
- static UI mockup gallery served at `/app/mockups`

Current UI constraints:

- resume upload currently expects readable text files through the zero-build browser path
- job detail is client-side state in `/app`, not a separate browser route
- the mockup gallery remains available as reference material only
