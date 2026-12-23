# JobFINDER

JobFINDER is a single-user workspace for finding jobs, comparing them with a resume
and reviewing tailored drafts. You can approve one application at a time on
supported employer forms using a separate, visible Chrome window.

## Start on Windows

From the repository root with Python 3.12:

```powershell
py -3.12 -m venv .venv
.\.venv\Scripts\python -m pip install -e ".[dev]"
.\.venv\Scripts\python -m jobfinder_api
```

Open [the workspace](http://127.0.0.1:8000/app). For later starts use the last
command. On Linux/macOS use `python3.12` and `.venv/bin/python` instead.
The launcher applies migrations and uses SQLite in `~/.jobfinder` by default.
Existing users: [check the database and file paths before upgrading](docs/operations.md).

## First search

1. Check **AI settings** in the top bar. Without a key the app uses local rules.
   With AI enabled and a key, job data and selected resume content can be sent
   to the configured provider. Requests may incur charges.
2. Enter a title and region, optionally select a TXT, Markdown, DOCX or text PDF
   resume and choose **Create from setup**.
3. Choose **Live boards** → **Contentful** → **Check & save** for a first
   Greenhouse board, or select **Arbeitnow** for a public feed. **Run search** fetches
   selected boards and ranks openings. Without a live source, only demo jobs
   are selected. Search portals open separately via external links.
4. Filter by city, role, company, skill or work mode. Open a posting and track
   progress under **Applications**. Status and notes carry over to repeat searches.
5. In **Resumes**, review evidence and confirm facts. Generate suggestions on a
   job, approve supported edits and save draft sections. Download **Word CV** for
   an editable document. Markdown and text downloads also include planning notes.
6. **Find matches & swipe** prepares cards from the filtered results. Left ignores,
   right shortlists. For a supported form, prepare and review the Word CV,
   complete the contact fields and enable sending on that card. Only then does
   **Yes, send** or a right swipe authorize one application. **Fill only** leaves
   submission to you. See [browser handoff and limitations](docs/setup.md#application-browser).

## Desktop on Windows

```powershell
.\.venv\Scripts\python -m pip install -e ".[desktop]"
.\.venv\Scripts\python -m jobfinder_desktop.main
```

Close the web server first. Both entry points use the same SQLite workspace.
The desktop window embeds the web dashboard and starts its own loopback API
on port 8001. [Setup and optional packaging](docs/setup.md).

## OpenAI

The default model is `gpt-6.2-sol`. Use the top bar to change the model, API key,
job limit or AI switch for this server session. **Apply & test** makes one small
request. For persistent settings see [setup](docs/setup.md) and `.env.example`.
Keep credentials out of version control. The server has no user authentication;
keep it on loopback.

## Development

Run `python -m pytest -q`, `ruff check .` and `node --check apps/web/app.js` in the
activated environment. Live model tests require explicit opt-in. Optional Docker
Compose uses PostgreSQL and the same API with its built-in background execution.

- [Restructuring plan (German)](docs/restrukturierungsplan.md)
- [Current scope](docs/current-state.md) · [Architecture](docs/architecture.md)
- [API](docs/api.md) · [Operations](docs/operations.md)
