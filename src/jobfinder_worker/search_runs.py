from __future__ import annotations

from typing import Protocol

from sqlalchemy.orm import Session

from jobfinder_api.config import settings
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
from jobfinder_worker.ollama_agent import (
    JobExtractionError,
    JobExtractionResult,
    build_default_ollama_gateway,
)


class JobExtractionGateway(Protocol):
    def extract_job(self, job: JobPosting) -> JobExtractionResult:
        ...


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
    *,
    llm_extraction: JobExtractionResult | None = None,
    llm_error: JobExtractionError | None = None,
) -> SearchRunResultORM:
    llm_gateway_result = llm_extraction.gateway_result if llm_extraction is not None else None
    if llm_gateway_result is None and llm_error is not None:
        llm_gateway_result = llm_error.gateway_result

    llm_model = None
    llm_task_type = None
    llm_route_name = None
    llm_latency_ms = None
    llm_raw_response = None
    if llm_gateway_result is not None:
        llm_model = llm_gateway_result.routing.model_name
        llm_task_type = llm_gateway_result.task_type
        llm_route_name = llm_gateway_result.routing.route_name
        llm_latency_ms = llm_gateway_result.timing.latency_ms
        raw_response = llm_gateway_result.response_metadata.get("raw_response")
        if isinstance(raw_response, dict):
            llm_raw_response = raw_response

    llm_prompt_version = None
    llm_validation_status = None
    if llm_extraction is not None:
        llm_prompt_version = llm_extraction.prompt_version
        llm_validation_status = llm_extraction.validation_status
    elif llm_error is not None:
        llm_prompt_version = llm_error.prompt_version
        llm_validation_status = llm_error.validation_status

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
        llm_model=llm_model,
        llm_task_type=llm_task_type,
        llm_route_name=llm_route_name,
        llm_prompt_version=llm_prompt_version,
        llm_latency_ms=llm_latency_ms,
        llm_validation_status=llm_validation_status,
        llm_raw_response=llm_raw_response,
    )


def _resolve_llm_gateway(llm_gateway: JobExtractionGateway | None) -> JobExtractionGateway | None:
    if llm_gateway is not None:
        return llm_gateway
    if settings.ollama_runtime_enabled:
        return build_default_ollama_gateway()
    return None


def _apply_job_extraction(
    job: JobPosting,
    extraction: JobExtractionResult,
) -> tuple[JobPosting, bool]:
    enriched_job = job.model_copy(
        update={
            "company_name": extraction.payload.company_name,
            "title": extraction.payload.title,
            "location_raw": extraction.payload.location_raw,
            "remote_type": extraction.payload.remote_type,
            "required_skills": extraction.payload.required_skills or list(job.required_skills),
        }
    )
    return enriched_job, enriched_job.model_dump() != job.model_dump()


def process_search_run(
    session: Session,
    run_id: str,
    *,
    llm_gateway: JobExtractionGateway | None = None,
) -> dict[str, object]:
    search_run = get_search_run(session, run_id)
    if search_run is None:
        msg = f"Search run '{run_id}' not found."
        raise ValueError(msg)
    if search_run.status not in {"pending", "failed"}:
        msg = f"Search run '{run_id}' is not executable from status '{search_run.status}'."
        raise ValueError(msg)

    search_run = mark_search_run_running(session, search_run)
    effective_llm_gateway = _resolve_llm_gateway(llm_gateway)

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
        llm_enriched_jobs = 0
        llm_failed_jobs = 0
        for job in dedupe_result.unique_postings:
            scored_job = job
            llm_extraction = None
            llm_error = None
            if effective_llm_gateway is not None:
                try:
                    llm_extraction = effective_llm_gateway.extract_job(job)
                    scored_job, enriched = _apply_job_extraction(job, llm_extraction)
                    if enriched:
                        llm_enriched_jobs += 1
                except JobExtractionError as exc:
                    llm_error = exc
                    llm_failed_jobs += 1
                except Exception:
                    llm_failed_jobs += 1

            score = score_job(scored_job, profile)
            scored_jobs.append(
                {
                    "job_id": scored_job.external_job_id,
                    "score": score.final_score,
                }
            )
            scored_result_rows.append(
                _build_search_run_result(
                    search_run,
                    scored_job,
                    score,
                    llm_extraction=llm_extraction,
                    llm_error=llm_error,
                )
            )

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
            "llm_enabled": effective_llm_gateway is not None,
            "llm_enriched_jobs": llm_enriched_jobs,
            "llm_failed_jobs": llm_failed_jobs,
        }
    except Exception as exc:
        mark_search_run_failed(session, search_run, error_message=str(exc))
        raise
