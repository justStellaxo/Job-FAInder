# JobFINDER operations

## Existing installations

Stop the old API and polling worker and back up both the database and uploaded
files. With Compose, preserve the PostgreSQL volume and copy existing uploads
out of the old API container before replacing it. The previous default upload
folder was `/tmp/jobfinder-resumes`. Records keep the stored path; mount restored
files at that path when reusing historical records.

For an existing SQLite file or PostgreSQL database set `JOBFINDER_DATABASE_URL`
explicitly. For example, `sqlite:///./jobfinder.db` reuses a file in the checkout.
Set `JOBFINDER_RESUME_STORAGE_PATH` for new uploads. Starting with the new defaults
uses `~/.jobfinder/jobfinder.db` and `~/.jobfinder/resumes`. Data is never copied
automatically. Both launchers migrate the database before serving requests.

## Diagnostics

- `GET /health` checks HTTP availability. `GET /api/v1/search-profiles` exercises
  database access. `GET /api/v1/sources` distinguishes sample data from live feeds.
- Check `GET /api/v1/ai/settings` for configuration, then use **Apply & test**
  for a paid probe. A 401 suggests invalid credentials; check model access on a
  403 or 404, and quota or rate limits on a 429. Disable AI for local rules.
- Inspect `/api/v1/search-runs/{id}/status` and `/events` for progress. Background
  searches run in the API process. After an interrupted run, cancel it via the API
  and execute it again. Keep a single API process; do not also start the worker loop.
- Older local-model management routes have been removed. Historical results
  retain their original model metadata.

## Checks

`python -m pytest -q` exercises offline functionality. The optional acceptance
suite uses synthetic data and incurs model costs. In PowerShell:

```powershell
$env:JOBFINDER_RUN_OPENAI_ACCEPTANCE = "true"
python -m pytest -q -m openai
Remove-Item Env:JOBFINDER_RUN_OPENAI_ACCEPTANCE
```

For the optional offline browser check, install Chrome and `pip install playwright`,
then run `python tests/smoke/browser_check.py`.
It uses a temporary database and resume folder.
