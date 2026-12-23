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

Choose **Live boards** in the left panel, pick an employer platform, enter the
public employer ID and select **Preview**. The check sends only the public ID
to the board API. **Check & save** verifies it again and saves the ID, count and
last successful check in your database. No restart or search subscription is
needed. Removing a board keeps its historical results. The app selects live
sources automatically when available. Choosing a demo source clears live
selections and vice versa.

Employer platforms: Greenhouse, Lever, Ashby, SmartRecruiters (first 100
summaries), Personio (German XML host), Recruitee, Workable and Teamtailor
(public RSS). The form shows example IDs and address formats. Some employers
disable public feeds or use their own websites.

For multi-employer listings choose Arbeitnow, Jobicy, Remote OK, Remotive,
We Work Remotely or Himalayas. These feeds return recent listings or the first
page. The API process caches each feed for one hour, six hours for Remotive
(listings delayed by 24 hours). Check the original posting for restrictions,
closing dates and remote eligibility. The 28 external portals are separate
links. Their filters, account requirements and availability vary.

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
boards return the listings provided by each source. The dashboard marks live and demo sources
and preselects live sources when available. `modern-platform` is always a demo.
External search links open the sites' own search results.

Optional lead search: set `JOBFINDER_WEB_SEARCH_ENABLED=true`, choose
`JOBFINDER_WEB_SEARCH_PROVIDER` (`brave`, `google_custom_search`, `serpapi_google_jobs`)
and set the corresponding credentials from `.env.example`. These APIs return
links and snippets. `JOBFINDER_COMPANY_RESEARCH_WEB_ENABLED=true` also retrieves
company evidence from a configured search provider.

## Application browser

Install Google Chrome on the same computer as the local API. Both the web
dashboard and the Qt window start a separate, visible Chrome session. This
feature is disabled in the Docker environment. Use only where the site permits
assisted applications.

1. Upload a resume and check the extracted facts in **Resumes**. Extracted facts
   start checked. In **Edit profile** specify titles, skills, location, work mode,
   excluded employers, languages and optional minimum annual pay in EUR.
2. Search and filter, then open **Find matches & swipe**. The local shortlist
   uses up to 20 eligible results by score. The AI option additionally caps the
   shortlist at the configured job limit, sends one request with profile
   criteria, posting excerpts and checked resume facts, and can return fewer
   matches. Salary and languages are preferences for AI ranking. Check the
   evidence and the accuracy of every suggestion. Employer screening is outside
   JobFINDER's control.
3. Swipe the colored area left to ignore or right to shortlist. **Skip** leaves
   the status unchanged. Select the supported highlights to include, prepare
   the CV and check the text and employer. You can download the Word file or
   edit saved draft sections in the main job details for manual submission.
4. Compatible direct links from saved Greenhouse, Lever and Ashby boards offer
   form assistance. Custom career sites, redirects, demo data and external
   portals may require a manual application. **Fill only** shares the form data
   and CV but leaves submission to you. Some sites upload files immediately.
   Contact values are reused in the open deck and cleared when it closes.
5. To permit automatic submission, check the authorization **on that card**,
   then click **Yes, send** or swipe right. Keep JobFINDER open. Complete any
   login, security code or CAPTCHA in Chrome. The same session continues when
   the challenge disappears and the expected job form returns. For additional
   questions, answer in Chrome and choose **Answers ready · continue** in
   JobFINDER. If the site requires a different form or an unrecognized step,
   finish manually. Never click Submit twice.
6. A recognized confirmation marks the job **Applied**. Otherwise check
   **Applications → Check submission** and verify directly before updating the
   status. A window times out after 15 minutes. Stopping cannot recall data or
   cancel a submission already sent. The app reserves the form URL on opening
   even for fill-only and interrupted attempts. It will not automatically retry.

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
