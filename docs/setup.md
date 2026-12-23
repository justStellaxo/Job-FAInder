# JobFINDER setup

Use the [checkout instructions](../README.md) with Python 3.12. Run commands from
the repository root. Local defaults work without extra services. Environment
variables override matching entries in an optional `.env`. Copy `.env.example`
only if `.env` does not exist yet. Restart the server after changing the file.

## OpenAI Responses API

| Variable | Default / effect |
| --- | --- |
| `JOBFINDER_AI_ENABLED` | `true`; set `false` to start with local rules |
| `JOBFINDER_OPENAI_MODEL` | `gpt-6.2-sol` |
| `JOBFINDER_OPENAI_BASE_URL` | `https://api.openai.com/v1`; the adapter appends `/responses` |
| `JOBFINDER_OPENAI_TIMEOUT_SECONDS` | `60` per HTTP operation |
| `JOBFINDER_AI_JOB_LIMIT` | `5` ranked jobs per run, 0–100; other jobs still receive local scores |
| `JOBFINDER_OPENAI_API_KEY` | Dedicated OpenAI key, followed by `OPENAI_API_KEY` if unset |
| `JOBFINDER_WINDOWS_VAULT` | `false`; opt in to the Windows credential below when no environment key is set |
| `JOBFINDER_CUSTOM_API_KEY` | Separate key required when changing the HTTPS base URL |

The AI job limit counts postings. Each selected posting can trigger extraction and
a company summary. Company summaries and resume suggestions may retry once after
invalid JSON. Resume parsing and tailoring are separate actions. The web dashboard
asks before transmitting resume content. Direct API clients must obtain consent
before requesting these actions. `store: false` is sent to the provider; consult
its data-handling policy before uploading personal information.

To save a key outside the checkout on Windows, use the activated environment:

```powershell
python -m keyring set "JobFINDER / api.openai.com" openai
```

Enter the key at the hidden prompt and set `JOBFINDER_WINDOWS_VAULT=true` locally.
Re-run the command to rotate the copy. Remove it with `python -m keyring delete
"JobFINDER / api.openai.com" openai`. The app never opens OpenCode's data store.
For a temporary override, enter the key in the dashboard. It is held in the API
process until restart. Never put keys in URLs, screenshots or committed files.

## Live sources

Choose **Live boards** in the left panel, pick Greenhouse or Lever, enter the
public employer ID and select **Preview**. The check sends only the public ID
to the board API. **Check & save** verifies it again and saves the ID, count and
last successful check in your database. No restart or search subscription is
needed. Removing a board keeps its historical results. The app selects live
sources automatically when available. Choosing a demo source clears live
selections and vice versa.

Select **Run search** to fetch the selected boards. A partial run keeps the
successful results. **Retry** on a partial run creates a separate search for
the failed sources. **Cancel search** stops work between requests; requests
already sent may finish and incur charges.

### Server-managed sources

Take the company slug from the public board URL, e.g. the segment after
`job-boards.greenhouse.io/` or `jobs.lever.co/`. Set one or more entries in `.env`:

```dotenv
JOBFINDER_LIVE_CONNECTORS_ENABLED=true
JOBFINDER_GREENHOUSE_BOARD_TOKENS=companyone,companytwo
JOBFINDER_LEVER_SITE_NAMES=companythree
JOBFINDER_COMPANY_CAREERS_URLS=https://example.org/careers
```

Replace the examples with real IDs or URLs you are allowed to query. Configured
boards return their complete listings. The dashboard marks live and demo sources
and preselects live sources when available. `modern-platform` is always a demo.
External search links open the sites' own search results.

Optional lead search: set `JOBFINDER_WEB_SEARCH_ENABLED=true`, choose
`JOBFINDER_WEB_SEARCH_PROVIDER` (`brave`, `google_custom_search`, `serpapi_google_jobs`)
and set the corresponding credentials from `.env.example`. These APIs return
links and snippets. `JOBFINDER_COMPANY_RESEARCH_WEB_ENABLED=true` also retrieves
company evidence from a configured search provider.

## OCR and Docker

Scanned PDF support requires `pdftoppm`, `tesseract` and `JOBFINDER_RESUME_OCR_ENABLED=true`.
The default page limit is three.

For Docker Compose 2.24+ run `docker compose up --build`. The container uses
PostgreSQL and its own resume volume. The Windows credential store stays on the
host. Supply a session key in the dashboard or configure the container environment.
Treat `.env` as private and avoid sharing rendered Compose configuration.

## Desktop bundle

From a Windows checkout, install `pip install -e ".[desktop]" pyinstaller`
and run `pyinstaller jobfinder_desktop.spec`. Keep `dist/JobFINDER/` together
and launch `JobFINDER.exe`. The build includes dashboard assets, example data
and migrations. It excludes personal settings and the SQLite workspace. The
program reads `.env` from the working directory at startup. Run only from a
trusted working directory. Set `JOBFINDER_DESKTOP_API_PORT` to change port 8001.
