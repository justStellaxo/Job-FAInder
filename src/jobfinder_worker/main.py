from __future__ import annotations

import argparse
import time

from sqlalchemy import select
from sqlalchemy.orm import Session

from jobfinder_api.config import settings
from jobfinder_api.db import SessionLocal
from jobfinder_api.models import SearchRunORM
from jobfinder_core import deduplicate_postings, score_job
from jobfinder_core.sample_data import build_sample_jobs, build_sample_profile
from jobfinder_worker.ollama_agent import OllamaGateway, build_default_ollama_gateway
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


def run_search_run(
    run_id: str,
    session: Session | None = None,
    *,
    llm_gateway: OllamaGateway | None = None,
) -> dict[str, object]:
    effective_llm_gateway = llm_gateway
    if effective_llm_gateway is None and settings.ollama_runtime_enabled:
        effective_llm_gateway = build_default_ollama_gateway()

    if session is not None:
        return process_search_run(session, run_id, llm_gateway=effective_llm_gateway)

    with SessionLocal() as managed_session:
        return process_search_run(managed_session, run_id, llm_gateway=effective_llm_gateway)


def run_next_pending_search_run(
    session: Session | None = None,
    *,
    llm_gateway: OllamaGateway | None = None,
) -> dict[str, object] | None:
    def _run(managed_session: Session) -> dict[str, object] | None:
        statement = (
            select(SearchRunORM)
            .where(SearchRunORM.status.in_(("pending", "queued")))
            .order_by(SearchRunORM.started_at.asc(), SearchRunORM.id.asc())
            .limit(1)
        )
        search_run = managed_session.scalar(statement)
        if search_run is None:
            return None
        return run_search_run(search_run.id, session=managed_session, llm_gateway=llm_gateway)

    if session is not None:
        return _run(session)

    with SessionLocal() as managed_session:
        return _run(managed_session)


def run_pending_search_run_loop(*, poll_interval_seconds: float = 5.0) -> None:
    while True:
        result = run_next_pending_search_run()
        if result is None:
            time.sleep(poll_interval_seconds)


def main() -> None:
    parser = argparse.ArgumentParser(description="Run JobFINDER worker tasks.")
    parser.add_argument("--run-id", help="Process a persisted search run by id.")
    parser.add_argument(
        "--run-pending-once",
        action="store_true",
        help="Process the oldest pending search run and exit.",
    )
    parser.add_argument(
        "--run-pending-loop",
        action="store_true",
        help="Continuously process pending search runs from the database.",
    )
    parser.add_argument(
        "--poll-interval-seconds",
        type=float,
        default=5.0,
        help="Sleep duration when the pending-run loop finds no work.",
    )
    args = parser.parse_args()

    if args.run_id:
        result = run_search_run(args.run_id)
    elif args.run_pending_once:
        result = run_next_pending_search_run() or {"status": "idle"}
    elif args.run_pending_loop:
        run_pending_search_run_loop(poll_interval_seconds=args.poll_interval_seconds)
        return
    else:
        result = run_pipeline_preview()
    print(result)


if __name__ == "__main__":
    main()
