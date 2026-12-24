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
  searches run in the API process. Startup marks interrupted runs as failed so
  they can be retried manually. A file lock prevents simultaneous local launchers
  for the same SQLite database. Keep a single API process per database and do
  not also start the worker loop.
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
Use `--desktop` to exercise the actual Qt page or `--bundle` for the built
Windows application. For these tests only, Qt debugging uses a temporary
loopback port. CI also exercises an isolated Compose database on Linux.
`python tests/smoke/application_check.py` runs synthetic Chrome application
forms with network requests intercepted. Never test submission on a live vacancy.

If the application window is open after reloading the dashboard, select
**Find matches & swipe** to reconnect. During login or a security challenge
use the employer window directly. Keep only one local server running. After a
restart, verify any **Check submission** item manually. Migration 0008 records
the target URL, profile ID and time to prevent repeat attempts across searches.
Deleting the associated profile also removes that protection.

## Removal and recovery

**Resumes → Delete resume** removes the stored file, facts, matches, suggestions
and drafts. Identical uploads with the same name share the file until the last
copy is removed. Original files must still be under the configured upload root.
Profile criteria, notes and search history are separate. Use **Edit profile →
Delete profile** to remove those and related searches. Downloaded copies,
database backups and data already submitted to external providers are independent.
Deletion is logical database deletion, without guaranteed secure erasure.

Before upgrading, close the app and copy the entire SQLite workspace, including
the resume folder. To restore, close the app and restore both to the original paths.
For PostgreSQL, use `pg_dump` and restore to a separate database before switching
the configured URL. Keep database dumps outside the checkout.
