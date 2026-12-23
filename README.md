# JobFINDER

JobFINDER is a single-user workspace for finding jobs, comparing them with a resume
and reviewing suggested edits before exporting a draft. Applications stay manual.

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
3. **Run search** uses sample postings until you [configure live sources](docs/setup.md).
   Profile links also open real searches on LinkedIn, Indeed, StepStone and XING.
4. Open a result, save or shortlist it, check the evidence and review resume
   suggestions. Approved edits can be exported as Markdown or text.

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
