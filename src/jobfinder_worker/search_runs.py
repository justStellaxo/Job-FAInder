from __future__ import annotations

from collections import Counter
from typing import Protocol
from urllib.parse import urlsplit, urlunsplit

from sqlalchemy import inspect, select
from sqlalchemy.orm import Session

from jobfinder_api.config import settings
from jobfinder_api.models import (
    CompanyLocationORM,
    CompanyORM,
    CompanyRelationshipORM,
    EvidenceClaimORM,
    JobBoardORM,
    ResumeMatchORM,
    ResumeRequirementMatchORM,
    SearchProfileORM,
    SearchRunORM,
    SearchRunResultORM,
    WebEvidenceORM,
    utc_now,
)
from jobfinder_api.services.search_runs import (
    append_search_run_event,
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
    ResumeFact,
    deduplicate_postings,
    score_job,
)
from jobfinder_worker.company_research import (
    CompanyResearchResult,
    EvidenceClaimRecord,
    RelationshipRecord,
    build_company_research,
)
from jobfinder_worker.fetchers import FetchRequest, fetch_board, fetch_jobs_for_source
from jobfinder_worker.openai_agent import (
    JobExtractionError,
    JobExtractionResult,
    build_default_openai_gateway,
)


class JobExtractionGateway(Protocol):
    def extract_job(self, job: JobPosting) -> JobExtractionResult: ...


class SearchRunCancelledError(RuntimeError):
    pass


def _raise_if_cancelled(session: Session, search_run: SearchRunORM) -> None:
    active = session.scalar(
        select(SearchRunORM.id).where(
            SearchRunORM.id == search_run.id,
            SearchRunORM.status == "running",
            SearchRunORM.started_at == search_run.started_at,
        )
    )
    if not active:
        session.rollback()
        msg = f"Search run '{search_run.id}' was cancelled."
        raise SearchRunCancelledError(msg)


def _normalize_company_name(value: str) -> str:
    return " ".join(value.lower().strip().split())


def _build_candidate_profile(
    search_profile: SearchProfileORM,
    resume_id: str | None,
) -> CandidateProfile:
    resume_facts = []
    active_resume = search_profile.active_resume
    if resume_id is not None:
        active_resume = next(
            (link.resume for link in search_profile.profile_resumes if link.resume_id == resume_id),
            active_resume,
        )
    if active_resume is not None:
        resume_facts = [
            ResumeFact(
                id=fact.id,
                fact_type=fact.fact_type,
                fact_value=fact.fact_value,
                normalized_value=fact.normalized_value,
                source_text=fact.source_text,
                confidence=fact.confidence,
            )
            for fact in active_resume.facts
            if fact.user_confirmed
        ]
    return CandidateProfile(
        full_name=search_profile.name,
        target_titles=search_profile.target_titles,
        preferred_locations=search_profile.preferred_locations,
        remote_preferences=list(search_profile.remote_preferences),
        must_have_skills=search_profile.required_skills,
        nice_to_have_skills=search_profile.nice_to_have_skills,
        priority_skills=search_profile.priority_skills,
        preferred_languages=search_profile.preferred_languages,
        salary_min=search_profile.salary_min,
        salary_max=search_profile.salary_max,
        blacklisted_companies=search_profile.blacklisted_companies,
        whitelisted_companies=search_profile.whitelisted_companies,
        resume_facts=resume_facts,
    )


def _build_fetch_request(search_profile: SearchProfileORM) -> FetchRequest:
    return FetchRequest(
        target_titles=tuple(search_profile.target_titles),
        locations=tuple(search_profile.preferred_locations),
        remote_preferences=tuple(search_profile.remote_preferences),
    )


def _build_search_run_result(
    search_run: SearchRunORM,
    job: JobPosting,
    score: JobScore,
    *,
    company_id: str | None = None,
    company_research: CompanyResearchResult | None = None,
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

    fit_explanation_summary = _build_fit_explanation_summary(score)
    company_relationship_summary = _build_relationship_summary(company_research)

    return SearchRunResultORM(
        search_run_id=search_run.id,
        company_id=company_id,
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
        fit_explanation_summary=fit_explanation_summary,
        company_summary=company_research.summary if company_research is not None else None,
        company_domain=company_research.product_domain if company_research is not None else None,
        company_headquarters=(
            company_research.headquarters if company_research is not None else None
        ),
        company_relationship_summary=company_relationship_summary,
        review_status="unreviewed",
        review_notes=None,
    )


def _resolve_llm_gateway(llm_gateway: JobExtractionGateway | None) -> JobExtractionGateway | None:
    if llm_gateway is not None:
        return llm_gateway
    if settings.ai_available:
        return build_default_openai_gateway()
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


def _build_fit_explanation_summary(score: JobScore) -> str:
    matched = ", ".join(score.matching_skills) if score.matching_skills else "none"
    missing = ", ".join(score.missing_skills) if score.missing_skills else "none"
    primary_reason = score.reasons[0] if score.reasons else "Manual review required."
    return (
        f"{score.fit_band.capitalize()} fit. Matched skills: {matched}. "
        f"Missing skills: {missing}. {primary_reason}"
    )


def _build_relationship_summary(company_research: CompanyResearchResult | None) -> str | None:
    if company_research is None:
        return None
    if not company_research.relationships:
        return "No confirmed parent or same-group relationship."
    relationship = company_research.relationships[0]
    return (
        f"{company_research.company_name} is mapped as {relationship.relationship_type} of "
        f"{relationship.related_company_name} ({relationship.confidence:.0%} confidence)."
    )


def _get_company_by_normalized_name(session: Session, normalized_name: str) -> CompanyORM | None:
    statement = select(CompanyORM).where(CompanyORM.normalized_name == normalized_name)
    with session.no_autoflush:
        return session.scalar(statement)


def _upsert_company(
    session: Session,
    *,
    name: str,
    normalized_name: str,
    website_url: str | None,
    industry: str | None,
    product_domain: str | None,
    headquarters: str | None,
    size_hint: str | None,
    summary: str | None,
    hiring_relevance_notes: str | None,
) -> CompanyORM:
    company = _get_company_by_normalized_name(session, normalized_name)
    if company is None:
        company = CompanyORM(
            name=name,
            normalized_name=normalized_name,
        )
        session.add(company)

    company.name = name
    company.website_url = website_url
    company.industry = industry
    company.product_domain = product_domain
    company.headquarters = headquarters
    company.size_hint = size_hint
    company.summary = summary
    company.hiring_relevance_notes = hiring_relevance_notes
    session.flush()
    return company


def _ensure_related_company(session: Session, relationship: RelationshipRecord) -> CompanyORM:
    normalized_name = _normalize_company_name(relationship.related_company_name)
    return _upsert_company(
        session,
        name=relationship.related_company_name,
        normalized_name=normalized_name,
        website_url=relationship.related_company_website_url,
        industry=relationship.related_company_industry,
        product_domain=relationship.related_company_domain,
        headquarters=relationship.related_company_headquarters,
        size_hint=None,
        summary=relationship.related_company_summary,
        hiring_relevance_notes=None,
    )


def _upsert_company_relationship(
    session: Session,
    *,
    from_company: CompanyORM,
    to_company: CompanyORM,
    relationship: RelationshipRecord,
) -> None:
    statement = select(CompanyRelationshipORM).where(
        CompanyRelationshipORM.from_company_id == from_company.id,
        CompanyRelationshipORM.to_company_id == to_company.id,
        CompanyRelationshipORM.relationship_type == relationship.relationship_type,
    )
    existing = session.scalar(statement)
    if existing is None:
        existing = CompanyRelationshipORM(
            from_company=from_company,
            to_company=to_company,
            relationship_type=relationship.relationship_type,
        )
        session.add(existing)

    existing.confidence = relationship.confidence
    existing.source_url = relationship.source_url
    existing.evidence_text = relationship.evidence_text
    existing.last_verified_at = utc_now()


def _attach_company_evidence(
    result: SearchRunResultORM,
    company: CompanyORM,
    company_research: CompanyResearchResult,
) -> None:
    for evidence in company_research.evidence_items:
        result.evidence_items.append(
            WebEvidenceORM(
                company_id=company.id,
                evidence_kind=evidence.evidence_kind,
                source_url=evidence.source_url,
                title=evidence.title,
                snippet=evidence.snippet,
            )
        )


def _attach_resume_match(
    result: SearchRunResultORM,
    score: JobScore,
    *,
    resume_id: str | None,
) -> None:
    if resume_id is None and not score.requirement_matches:
        return
    match = ResumeMatchORM(
        resume_id=resume_id,
        resume_match_score=score.resume_match_score,
        summary=(
            f"Resume match score {score.resume_match_score:.0f}. "
            f"{len(score.requirement_matches)} requirements checked."
        ),
    )
    for requirement in score.requirement_matches:
        match.requirement_matches.append(
            ResumeRequirementMatchORM(
                resume_fact_id=requirement.resume_fact_id,
                requirement_type=requirement.requirement_type,
                requirement_text=requirement.requirement_text,
                match_status=requirement.match_status,
                evidence_text=requirement.evidence_text,
                confidence=requirement.confidence,
            )
        )
    result.resume_match = match


def _persist_company_locations(
    session: Session,
    company: CompanyORM,
    company_research: CompanyResearchResult,
) -> dict[str, CompanyLocationORM]:
    locations_by_name: dict[str, CompanyLocationORM] = {}
    for location in company_research.locations:
        statement = select(CompanyLocationORM).where(
            CompanyLocationORM.company_id == company.id,
            CompanyLocationORM.location_name == location.location_name,
            CompanyLocationORM.location_scope == location.location_scope,
        )
        existing = session.scalar(statement)
        if existing is None:
            existing = CompanyLocationORM(
                company_id=company.id,
                location_name=location.location_name,
                location_scope=location.location_scope,
            )
            session.add(existing)
        existing.city = location.city
        existing.region = location.region
        existing.country = location.country
        existing.confidence = location.confidence
        existing.evidence_text = location.evidence_text
        existing.source_url = location.source_url
        locations_by_name[location.location_name] = existing
    session.flush()
    return locations_by_name


def _normalize_source_url(value: str | None) -> str | None:
    if value is None:
        return None
    stripped = value.strip()
    if not stripped:
        return None
    parts = urlsplit(stripped)
    if not parts.scheme or not parts.netloc:
        return stripped.rstrip("/")
    return urlunsplit(
        (
            parts.scheme.lower(),
            parts.netloc.lower(),
            parts.path.rstrip("/"),
            parts.query,
            "",
        )
    )


def _normalize_location_text(value: str | None) -> str:
    if value is None:
        return ""
    return " ".join(value.lower().replace(",", " ").strip().split())


def _unique_locations(
    locations_by_name: dict[str, CompanyLocationORM],
) -> list[CompanyLocationORM]:
    locations = []
    seen: set[int | str] = set()
    for location in locations_by_name.values():
        marker: int | str = location.id or id(location)
        if marker in seen:
            continue
        seen.add(marker)
        locations.append(location)
    return locations


def _find_web_evidence_for_claim(
    result: SearchRunResultORM,
    source_url: str,
) -> WebEvidenceORM | None:
    for evidence in result.evidence_items:
        if evidence.source_url == source_url:
            return evidence

    normalized_source_url = _normalize_source_url(source_url)
    if normalized_source_url is None:
        return None
    for evidence in result.evidence_items:
        if _normalize_source_url(evidence.source_url) == normalized_source_url:
            return evidence
    return None


def _location_name_matches(
    location: CompanyLocationORM,
    location_name: str,
) -> bool:
    normalized_location_name = _normalize_location_text(location_name)
    return bool(
        normalized_location_name
        and normalized_location_name == _normalize_location_text(location.location_name)
    )


def _claim_text_mentions_location(
    location: CompanyLocationORM,
    claim_text: str,
) -> bool:
    normalized_claim_text = _normalize_location_text(claim_text)
    if not normalized_claim_text:
        return False

    candidates = [
        location.location_name,
        location.city,
        location.region,
        location.country,
    ]
    if location.city and location.country:
        candidates.append(f"{location.city} {location.country}")
    if location.city and location.region:
        candidates.append(f"{location.city} {location.region}")

    normalized_candidates = (_normalize_location_text(candidate) for candidate in candidates)
    return any(
        normalized_candidate and normalized_candidate in normalized_claim_text
        for normalized_candidate in normalized_candidates
    )


def _find_company_location_for_claim(
    locations_by_name: dict[str, CompanyLocationORM],
    claim: EvidenceClaimRecord,
) -> CompanyLocationORM | None:
    if claim.location_scope is None:
        return None

    scoped_locations = [
        location
        for location in _unique_locations(locations_by_name)
        if location.location_scope == claim.location_scope
    ]
    if not scoped_locations:
        return None

    if claim.location_name:
        name_matches = [
            location
            for location in scoped_locations
            if _location_name_matches(location, claim.location_name)
        ]
        if len(name_matches) == 1:
            return name_matches[0]

    normalized_source_url = _normalize_source_url(claim.source_url)
    if normalized_source_url is not None:
        source_matches = [
            location
            for location in scoped_locations
            if _normalize_source_url(location.source_url) == normalized_source_url
        ]
        if len(source_matches) == 1:
            return source_matches[0]

    claim_text = " ".join(
        value
        for value in (
            claim.claim_subject,
            claim.claim_text,
        )
        if value
    )
    text_matches = [
        location
        for location in scoped_locations
        if _claim_text_mentions_location(location, claim_text)
    ]
    if len(text_matches) == 1:
        return text_matches[0]

    if len(scoped_locations) == 1:
        return scoped_locations[0]
    return None


def _attach_evidence_claims(
    result: SearchRunResultORM,
    company: CompanyORM,
    locations_by_name: dict[str, CompanyLocationORM],
    company_research: CompanyResearchResult,
) -> None:
    for claim in company_research.evidence_claims:
        matched_location = _find_company_location_for_claim(locations_by_name, claim)
        matched_evidence = _find_web_evidence_for_claim(result, claim.source_url)
        evidence_claim = EvidenceClaimORM(
            company_id=company.id,
            company_location_id=matched_location.id if matched_location is not None else None,
            web_evidence_id=matched_evidence.id if matched_evidence is not None else None,
            claim_type=claim.claim_type,
            claim_subject=claim.claim_subject,
            claim_text=claim.claim_text,
            location_scope=claim.location_scope,
            confidence=claim.confidence,
            verification_status=claim.verification_status,
        )
        if matched_location is not None and inspect(matched_location).session is None:
            evidence_claim.company_location = matched_location
        if matched_evidence is not None and inspect(matched_evidence).session is None:
            evidence_claim.web_evidence = matched_evidence
        result.evidence_claims.append(evidence_claim)


def _persist_company_context(
    session: Session,
    company_research: CompanyResearchResult,
) -> CompanyORM:
    normalized_name = _normalize_company_name(company_research.company_name)
    company = _upsert_company(
        session,
        name=company_research.company_name,
        normalized_name=normalized_name,
        website_url=company_research.website_url,
        industry=company_research.industry,
        product_domain=company_research.product_domain,
        headquarters=company_research.headquarters,
        size_hint=company_research.size_hint,
        summary=company_research.summary,
        hiring_relevance_notes=company_research.hiring_relevance_notes,
    )

    for relationship in company_research.relationships:
        related_company = _ensure_related_company(session, relationship)
        if relationship.direction == "incoming":
            _upsert_company_relationship(
                session,
                from_company=related_company,
                to_company=company,
                relationship=relationship,
            )
        else:
            _upsert_company_relationship(
                session,
                from_company=company,
                to_company=related_company,
                relationship=relationship,
            )

    return company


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
    if search_run.status not in {"pending", "queued", "failed", "cancelled"}:
        msg = f"Search run '{run_id}' is not executable from status '{search_run.status}'."
        raise ValueError(msg)

    search_run = mark_search_run_running(session, search_run)
    effective_llm_gateway = _resolve_llm_gateway(llm_gateway)

    try:
        if search_run.search_profile is None:
            msg = f"Search run '{run_id}' does not have an associated search profile."
            raise ValueError(msg)

        job_limit = settings.ai_job_limit
        jobs: list[JobPosting] = []
        fetched_counts: dict[str, int] = {}
        fetch_request = _build_fetch_request(search_run.search_profile)
        for source in search_run.sources:
            _raise_if_cancelled(session, search_run)
            name = source.source_name
            try:
                if ":" in name:
                    board = session.get(JobBoardORM, name)
                    if board is None:
                        raise ValueError("Board removed.")
                    source_jobs = fetch_board(name)
                    board.count = len(source_jobs)
                    board.last_success = utc_now()
                else:
                    source_jobs = fetch_jobs_for_source(name, request=fetch_request)
            except Exception as exc:
                if len(search_run.sources) == 1 and str(exc) == f"Unsupported source '{name}'.":
                    raise
                _raise_if_cancelled(session, search_run)
                source.status = "failed"
                source.error_message = "Source unavailable. Check board configuration and retry."
                append_search_run_event(
                    session,
                    search_run,
                    event_type="source_failed",
                    message=source.error_message,
                    payload_json={"source_name": name},
                )
                session.commit()
                continue
            _raise_if_cancelled(session, search_run)
            source.status = "completed"
            source.fetched_count = len(source_jobs)
            jobs.extend(source_jobs)
            fetched_counts[source.source_name] = len(source_jobs)
            append_search_run_event(
                session,
                search_run,
                event_type="source_fetched",
                payload_json={
                    "source_name": source.source_name,
                    "fetched_count": len(source_jobs),
                },
            )
            session.commit()

        if not fetched_counts:
            mark_search_run_failed(session, search_run, error_message="All sources failed.")
            return {"run_id": run_id, "status": "failed", "persisted_results": 0}
        profile = _build_candidate_profile(search_run.search_profile, search_run.resume_id)
        dedupe_result = deduplicate_postings(jobs)
        scored_jobs: list[dict[str, object]] = []
        scored_result_rows = []
        llm_enriched_jobs = 0
        llm_failed_jobs = 0
        excluded = {_normalize_company_name(name) for name in profile.blacklisted_companies}
        jobs_to_score = [
            job
            for job in dedupe_result.unique_postings
            if _normalize_company_name(job.company_name) not in excluded
        ]
        if effective_llm_gateway is not None and len(jobs_to_score) > job_limit:
            jobs_to_score = sorted(
                jobs_to_score, key=lambda item: score_job(item, profile).final_score, reverse=True
            )
        # Complete external requests before opening a long SQLite write transaction.
        prepared = []
        web_cache = {}
        for index, job in enumerate(jobs_to_score):
            _raise_if_cancelled(session, search_run)
            scored_job = job
            llm_extraction = None
            llm_error = None
            gateway = effective_llm_gateway if index < job_limit else None
            if gateway is not None:
                try:
                    llm_extraction = gateway.extract_job(job)
                    scored_job, enriched = _apply_job_extraction(job, llm_extraction)
                    # Employer and title identify the target for assisted applications.
                    if any(":" in name for name in fetched_counts):
                        scored_job.company_name = job.company_name
                        scored_job.title = job.title
                    if enriched:
                        llm_enriched_jobs += 1
                except JobExtractionError as exc:
                    llm_error = exc
                    llm_failed_jobs += 1
                except Exception:
                    llm_failed_jobs += 1

            score = score_job(scored_job, profile)
            _raise_if_cancelled(session, search_run)
            company_research = build_company_research(
                scored_job,
                research_gateway=gateway,
                web_cache=web_cache,
            )
            prepared.append((scored_job, score, company_research, llm_extraction, llm_error))

        _raise_if_cancelled(session, search_run)
        for scored_job, score, company_research, llm_extraction, llm_error in prepared:
            company = _persist_company_context(session, company_research)
            scored_jobs.append(
                {
                    "job_id": scored_job.external_job_id,
                    "score": score.final_score,
                    "fit_band": score.fit_band,
                }
            )
            result_row = _build_search_run_result(
                search_run,
                scored_job,
                score,
                company_id=company.id,
                company_research=company_research,
                llm_extraction=llm_extraction,
                llm_error=llm_error,
            )
            _attach_company_evidence(result_row, company, company_research)
            _attach_resume_match(result_row, score, resume_id=search_run.resume_id)
            locations_by_name = _persist_company_locations(session, company, company_research)
            _attach_evidence_claims(result_row, company, locations_by_name, company_research)
            scored_result_rows.append(result_row)

        replace_search_run_results(session, search_run, scored_result_rows)
        _raise_if_cancelled(session, search_run)

        fit_band_counts = Counter(row.fit_band for row in scored_result_rows)
        review_status_counts = Counter(row.review_status for row in scored_result_rows)

        summary = {
            "run_id": search_run.id,
            "status": "completed",
            "input_jobs": len(jobs),
            "unique_jobs": len(dedupe_result.unique_postings),
            "excluded_jobs": len(dedupe_result.unique_postings) - len(jobs_to_score),
            "duplicate_groups": len(dedupe_result.duplicate_groups),
            "persisted_results": len(scored_result_rows),
            "scored_jobs": scored_jobs,
            "llm_enabled": effective_llm_gateway is not None,
            "llm_enriched_jobs": llm_enriched_jobs,
            "llm_failed_jobs": llm_failed_jobs,
            "fit_band_counts": dict(fit_band_counts),
            "review_status_counts": dict(review_status_counts),
        }
        search_run = mark_search_run_completed(
            session,
            search_run,
            fetched_counts=fetched_counts,
            summary_json=summary,
        )
        summary["status"] = search_run.status
        return summary
    except SearchRunCancelledError:
        return {
            "run_id": search_run.id,
            "status": "cancelled",
            "input_jobs": 0,
            "unique_jobs": 0,
            "duplicate_groups": 0,
            "persisted_results": 0,
        }
    except Exception as exc:
        session.rollback()
        message = "Search failed. Check sources and retry."
        if isinstance(exc, ValueError) and str(exc).startswith("Unsupported source '"):
            message = str(exc)
        if search_run.status == "running":
            mark_search_run_failed(session, search_run, error_message=message)
        raise
