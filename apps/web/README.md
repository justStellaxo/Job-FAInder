# Web Dashboard

`apps/web/` contains the integrated search-and-review dashboard that is served by the FastAPI app at `/app`.

The frontend is intentionally zero-build for now so it can be exercised in tests and local runs without an additional package install step.

Implemented screens:

- landing/setup strip for title, optional level, location/home-office, and resume upload
- run history
- public board preview and saved board management, live/demo selection and partial run retry
- profile editor, resume library, evidence confirmation, suggestion history and Word export
- application tracker with notes and status shared across repeat searches per profile
- dense split-table result review based on mockup `7. Split`
- selected-job detail pane with company context, location-specific claims, evidence, resume match, review actions, and resume enhancement
- static UI mockup gallery served at `/app/mockups`

Resume/profile behavior:

- the top-bar resume selector controls the active resume for the selected profile
- resume options label known active, linked, global, or available state from fields returned by the API
- when a profile has no active resume, searches run from profile criteria only and the UI says so explicitly

Current UI constraints:

- resume upload supports TXT, Markdown, DOCX, and text-based PDF files
- scanned PDFs need optional OCR tools; see [setup](../../docs/setup.md)
- job detail is client-side state in `/app`, not a separate browser route
- the mockup gallery remains available as reference material only
