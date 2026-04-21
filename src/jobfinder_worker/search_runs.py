from __future__ import annotations

from sqlalchemy.orm import Session

from jobfinder_api.models import SearchProfileORM, SearchRunORM, SearchRunResultORM
from jobfinder_api.services.search_runs import (
    get_search_run,
    mark_search_run_completed,
    mark_search_run_failed,
    mark_search_run_running,
    replace_search_run_results,
)
from jobfinder_core import (
    CandidateProfile,
    JobPosting,
    JobScore,
    deduplicate_postings,
    score_job,
)
from jobfinder_worker.fetchers import fetch_jobs_for_source


def _build_candidate_profile(search_profile: SearchProfileORM) -> CandidateProfile:
    return CandidateProfile(
        full_name=search_profile.name,
        target_titles=search_profile.target_titles,
        preferred_locations=search_profile.preferred_locations,
        remote_preferences=list(search_profile.remote_preferences),
        must_have_skills=search_profile.required_skills,
        nice_to_have_skills=search_profile.nice_to_have_skills,
        blacklisted_companies=search_profile.blacklisted_companies,
    )


def _build_search_run_result(
    search_run: SearchRunORM,
    job: JobPosting,
    score: JobScore,
) -> SearchRunResultORM:
    return SearchRunResultORM(
        search_run_id=search_run.id,
        source_name=job.source_name,
        external_job_id=job.external_job_id,
        canonical_url=str(job.canonical_url),
        company_name=job.company_name,
        title=job.title,
        location_raw=job.location_raw,
        location_normalized=job.location_normalized,
        remote_type=job.remote_type,
        description_text=job.description_text,
        required_skills=list(job.required_skills),
        rules_score=score.rules_score,
        final_score=score.final_score,
        fit_band=score.fit_band,
        matching_skills=list(score.matching_skills),
        missing_skills=list(score.missing_skills),
        reasons=list(score.reasons),
    )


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
        jobs: list[JobPosting] = []
        fetched_counts: dict[str, int] = {}
        for source in search_run.sources:
            source_jobs = fetch_jobs_for_source(source.source_name)
            jobs.extend(source_jobs)
            fetched_counts[source.source_name] = len(source_jobs)

        if search_run.search_profile is None:
            msg = f"Search run '{run_id}' does not have an associated search profile."
            raise ValueError(msg)

        profile = _build_candidate_profile(search_run.search_profile)
        dedupe_result = deduplicate_postings(jobs)
        scored_jobs: list[dict[str, object]] = []
        scored_result_rows = []
        for job in dedupe_result.unique_postings:
            score = score_job(job, profile)
            scored_jobs.append(
                {
                    "job_id": job.external_job_id,
                    "score": score.final_score,
                }
            )
            scored_result_rows.append(_build_search_run_result(search_run, job, score))

        replace_search_run_results(session, search_run, scored_result_rows)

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
            "persisted_results": len(scored_result_rows),
            "scored_jobs": scored_jobs,
        }
    except Exception as exc:
        mark_search_run_failed(session, search_run, error_message=str(exc))
        raise
