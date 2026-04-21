from __future__ import annotations

import argparse

from sqlalchemy.orm import Session

from jobfinder_api.db import SessionLocal
from jobfinder_core import deduplicate_postings, score_job
from jobfinder_core.sample_data import build_sample_jobs, build_sample_profile
from jobfinder_worker.search_runs import process_search_run


def run_pipeline_preview() -> dict[str, object]:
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
    return {
        "input_jobs": len(jobs),
        "unique_jobs": len(dedupe_result.unique_postings),
        "duplicate_groups": len(dedupe_result.duplicate_groups),
        "scored_jobs": scored_jobs,
    }


def run_search_run(run_id: str, session: Session | None = None) -> dict[str, object]:
    if session is not None:
        return process_search_run(session, run_id)

    with SessionLocal() as managed_session:
        return process_search_run(managed_session, run_id)


def main() -> None:
    parser = argparse.ArgumentParser(description="Run JobFINDER worker tasks.")
    parser.add_argument("--run-id", help="Process a persisted search run by id.")
    args = parser.parse_args()

    if args.run_id:
        result = run_search_run(args.run_id)
    else:
        result = run_pipeline_preview()
    print(result)


if __name__ == "__main__":
    main()
