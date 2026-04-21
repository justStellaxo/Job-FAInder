from __future__ import annotations

from sqlalchemy.orm import Session

from jobfinder_api.services.search_runs import (
    get_search_run,
    mark_search_run_completed,
    mark_search_run_failed,
    mark_search_run_running,
)
from jobfinder_core import deduplicate_postings, score_job
from jobfinder_core.sample_data import build_sample_jobs, build_sample_profile


def process_search_run(session: Session, run_id: str) -> dict[str, object]:
    search_run = get_search_run(session, run_id)
    if search_run is None:
        msg = f"Search run '{run_id}' not found."
        raise ValueError(msg)
    if search_run.status not in {"pending", "failed"}:
        msg = f"Search run '{run_id}' is not executable from status '{search_run.status}'."
        raise ValueError(msg)

    search_run = mark_search_run_running(session, search_run)

    try:
        jobs = build_sample_jobs()
        profile = build_sample_profile()
        dedupe_result = deduplicate_postings(jobs)
        scored_jobs = [
            {
                "job_id": job.external_job_id,
                "score": score_job(job, profile).final_score,
            }
            for job in dedupe_result.unique_postings
        ]
        fetched_counts: dict[str, int] = {}
        for job in jobs:
            fetched_counts[job.source_name] = fetched_counts.get(job.source_name, 0) + 1

        search_run = mark_search_run_completed(
            session,
            search_run,
            fetched_counts=fetched_counts,
        )
        return {
            "run_id": search_run.id,
            "status": search_run.status,
            "input_jobs": len(jobs),
            "unique_jobs": len(dedupe_result.unique_postings),
            "duplicate_groups": len(dedupe_result.duplicate_groups),
            "scored_jobs": scored_jobs,
        }
    except Exception as exc:
        mark_search_run_failed(session, search_run, error_message=str(exc))
        raise
