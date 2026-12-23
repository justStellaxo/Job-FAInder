from __future__ import annotations

from collections.abc import Sequence
from typing import Any

from sqlalchemy import select, update
from sqlalchemy.orm import Session, selectinload

from jobfinder_api.models import (
    ProfileResumeORM,
    ResumeORM,
    SearchProfileORM,
    SearchRunEventORM,
    SearchRunORM,
    SearchRunResultORM,
    SearchRunSourceORM,
    utc_now,
)
from jobfinder_api.schemas.search_runs import SearchRunCreate


def list_search_runs(
    session: Session,
    *,
    search_profile_id: str | None = None,
) -> Sequence[SearchRunORM]:
    statement = (
        select(SearchRunORM)
        .options(selectinload(SearchRunORM.sources))
        .order_by(SearchRunORM.started_at.desc())
    )
    if search_profile_id is not None:
        statement = statement.where(SearchRunORM.search_profile_id == search_profile_id)
    return session.scalars(statement).all()


def get_search_run(session: Session, run_id: str) -> SearchRunORM | None:
    statement = (
        select(SearchRunORM)
        .options(
            selectinload(SearchRunORM.search_profile),
            selectinload(SearchRunORM.search_profile)
            .selectinload(SearchProfileORM.profile_resumes)
            .selectinload(ProfileResumeORM.resume)
            .selectinload(ResumeORM.facts),
            selectinload(SearchRunORM.search_profile)
            .selectinload(SearchProfileORM.active_resume)
            .selectinload(ResumeORM.facts),
            selectinload(SearchRunORM.resume),
            selectinload(SearchRunORM.sources),
            selectinload(SearchRunORM.results).selectinload(SearchRunResultORM.company),
            selectinload(SearchRunORM.results).selectinload(SearchRunResultORM.evidence_items),
            selectinload(SearchRunORM.events),
        )
        .where(SearchRunORM.id == run_id)
    )
    return session.scalar(statement)


def list_search_run_results(session: Session, run_id: str) -> Sequence[SearchRunResultORM]:
    statement = (
        select(SearchRunResultORM)
        .options(
            selectinload(SearchRunResultORM.company),
            selectinload(SearchRunResultORM.evidence_items),
            selectinload(SearchRunResultORM.resume_match),
            selectinload(SearchRunResultORM.evidence_claims),
        )
        .where(SearchRunResultORM.search_run_id == run_id)
        .order_by(
            SearchRunResultORM.final_score.desc(),
            SearchRunResultORM.created_at.asc(),
            SearchRunResultORM.id.asc(),
        )
    )
    return session.scalars(statement).all()


def list_search_run_events(session: Session, run_id: str) -> Sequence[SearchRunEventORM]:
    statement = (
        select(SearchRunEventORM)
        .where(SearchRunEventORM.search_run_id == run_id)
        .order_by(
            SearchRunEventORM.created_at.asc(),
            SearchRunEventORM.id.asc(),
        )
    )
    return session.scalars(statement).all()


def get_latest_search_run_event(
    session: Session,
    run_id: str,
) -> SearchRunEventORM | None:
    statement = (
        select(SearchRunEventORM)
        .where(SearchRunEventORM.search_run_id == run_id)
        .order_by(
            SearchRunEventORM.created_at.desc(),
            SearchRunEventORM.id.desc(),
        )
        .limit(1)
    )
    return session.scalar(statement)


def append_search_run_event(
    session: Session,
    search_run: SearchRunORM,
    *,
    event_type: str,
    message: str | None = None,
    payload_json: dict[str, Any] | None = None,
) -> SearchRunEventORM:
    event = SearchRunEventORM(
        event_type=event_type,
        message=message,
        payload_json=payload_json,
    )
    event.search_run = search_run
    session.add(event)
    return event


def create_search_run(session: Session, payload: SearchRunCreate) -> SearchRunORM:
    search_run = SearchRunORM(
        search_profile_id=payload.search_profile_id,
        resume_id=payload.resume_id,
        sources=[
            SearchRunSourceORM(source_name=source_name) for source_name in payload.source_names
        ],
    )
    session.add(search_run)
    append_search_run_event(
        session,
        search_run,
        event_type="created",
        payload_json={"source_names": payload.source_names},
    )
    session.commit()

    created = get_search_run(session, search_run.id)
    if created is None:
        msg = "Created search run could not be reloaded."
        raise RuntimeError(msg)
    return created


def replace_search_run_results(
    session: Session,
    search_run: SearchRunORM,
    results: Sequence[SearchRunResultORM],
) -> Sequence[SearchRunResultORM]:
    with session.no_autoflush:
        existing_results = session.scalars(
            select(SearchRunResultORM)
            .options(
                selectinload(SearchRunResultORM.evidence_items),
                selectinload(SearchRunResultORM.resume_match),
                selectinload(SearchRunResultORM.evidence_claims),
                selectinload(SearchRunResultORM.enhancement_runs),
            )
            .where(SearchRunResultORM.search_run_id == search_run.id)
        ).all()
    existing_by_identity = {_result_identity(existing): existing for existing in existing_results}
    row = SearchRunResultORM
    previous = session.execute(
        select(row.source_name, row.external_job_id, row.review_status, row.review_notes)
        .join(SearchRunORM)
        .where(
            SearchRunORM.search_profile_id == search_run.search_profile_id,
            row.review_status != "unreviewed",
        )
        .order_by(row.created_at)
    )
    reviews = {(source, key): (status, note) for source, key, status, note in previous}
    persisted_results: list[SearchRunResultORM] = []
    for result in results:
        result.search_run_id = search_run.id
        existing = existing_by_identity.get(_result_identity(result))
        if existing is None:
            if review := reviews.get(_result_identity(result)):
                result.review_status, result.review_notes = review
            session.add(result)
            persisted_results.append(result)
            continue

        _update_existing_result(existing, result)
        persisted_results.append(existing)

    append_search_run_event(
        session,
        search_run,
        event_type="results_upserted",
        payload_json={
            "input_results": len(results),
            "updated_results": sum(1 for result in persisted_results if result in existing_results),
            "preserved_results": len(existing_results),
        },
    )
    session.commit()

    return list_search_run_results(session, search_run.id)


def _result_identity(result: SearchRunResultORM) -> tuple[str, str]:
    if result.external_job_id:
        return (result.source_name, result.external_job_id)
    return (result.source_name, result.canonical_url)


def _update_existing_result(
    existing: SearchRunResultORM,
    incoming: SearchRunResultORM,
) -> None:
    preserved_review_status = existing.review_status
    preserved_review_notes = existing.review_notes
    preserved_created_at = existing.created_at
    for field_name in (
        "company_id",
        "source_name",
        "external_job_id",
        "canonical_url",
        "company_name",
        "title",
        "location_raw",
        "location_normalized",
        "remote_type",
        "description_text",
        "required_skills",
        "rules_score",
        "final_score",
        "fit_band",
        "matching_skills",
        "missing_skills",
        "reasons",
        "llm_model",
        "llm_task_type",
        "llm_route_name",
        "llm_prompt_version",
        "llm_latency_ms",
        "llm_validation_status",
        "llm_raw_response",
        "fit_explanation_summary",
        "company_summary",
        "company_domain",
        "company_headquarters",
        "company_relationship_summary",
    ):
        setattr(existing, field_name, getattr(incoming, field_name))
    existing.review_status = preserved_review_status
    existing.review_notes = preserved_review_notes
    existing.created_at = preserved_created_at
    existing.company = incoming.company
    existing.evidence_items = incoming.evidence_items
    existing.resume_match = incoming.resume_match
    existing.evidence_claims = incoming.evidence_claims


def _transition(session: Session, run: SearchRunORM, target: str) -> None:
    changed = session.execute(
        update(SearchRunORM)
        .where(
            SearchRunORM.id == run.id,
            SearchRunORM.status == run.status,
            SearchRunORM.started_at == run.started_at,
        )
        .values(status=target)
        .execution_options(synchronize_session=False)
    )
    if changed.rowcount != 1:
        session.rollback()
        raise ValueError("Run changed in another request. Refresh its status.")
    run.status = target


def mark_search_run_running(session: Session, search_run: SearchRunORM) -> SearchRunORM:
    _transition(session, search_run, "running")
    search_run.started_at = utc_now()
    search_run.completed_at = None
    search_run.error_message = None
    search_run.summary_json = None
    for source in search_run.sources:
        source.status = "running"
        source.error_message = None
        source.fetched_count = 0

    session.add(search_run)
    append_search_run_event(session, search_run, event_type="running")
    session.commit()

    updated = get_search_run(session, search_run.id)
    if updated is None:
        msg = "Running search run could not be reloaded."
        raise RuntimeError(msg)
    return updated


def mark_search_run_queued(session: Session, search_run: SearchRunORM) -> SearchRunORM:
    _transition(session, search_run, "queued")
    search_run.completed_at = None
    search_run.error_message = None
    session.add(search_run)
    append_search_run_event(
        session,
        search_run,
        event_type="queued",
        message="Search run execution queued for a worker.",
    )
    session.commit()

    updated = get_search_run(session, search_run.id)
    if updated is None:
        msg = "Queued search run could not be reloaded."
        raise RuntimeError(msg)
    return updated


def mark_search_run_completed(
    session: Session,
    search_run: SearchRunORM,
    *,
    fetched_counts: dict[str, int],
    summary_json: dict[str, Any] | None = None,
) -> SearchRunORM:
    failures = [s for s in search_run.sources if s.status == "failed"]
    _transition(session, search_run, "partial" if failures else "completed")
    if summary_json is not None:
        summary_json["status"] = search_run.status
    search_run.completed_at = utc_now()
    search_run.error_message = None
    search_run.summary_json = summary_json
    for source in search_run.sources:
        if source.status == "failed":
            continue
        source.status = "completed"
        source.error_message = None
        source.fetched_count = fetched_counts.get(source.source_name, 0)

    session.add(search_run)
    append_search_run_event(
        session,
        search_run,
        event_type=search_run.status,
        payload_json=summary_json,
    )
    session.commit()

    updated = get_search_run(session, search_run.id)
    if updated is None:
        msg = "Completed search run could not be reloaded."
        raise RuntimeError(msg)
    return updated


def mark_search_run_cancelled(
    session: Session,
    search_run: SearchRunORM,
    *,
    message: str = "Search run cancelled.",
) -> SearchRunORM:
    _transition(session, search_run, "cancelled")
    search_run.completed_at = utc_now()
    search_run.error_message = None
    for source in search_run.sources:
        if source.status in {"pending", "running"}:
            source.status = "cancelled"
            source.error_message = message

    session.add(search_run)
    append_search_run_event(
        session,
        search_run,
        event_type="cancelled",
        message=message,
    )
    session.commit()

    updated = get_search_run(session, search_run.id)
    if updated is None:
        msg = "Cancelled search run could not be reloaded."
        raise RuntimeError(msg)
    return updated


def mark_search_run_failed(
    session: Session,
    search_run: SearchRunORM,
    *,
    error_message: str,
) -> SearchRunORM:
    _transition(session, search_run, "failed")
    search_run.completed_at = utc_now()
    search_run.error_message = error_message
    for source in search_run.sources:
        if source.status in {"completed", "failed"}:
            continue
        source.status = "failed"
        source.error_message = error_message

    session.add(search_run)
    append_search_run_event(
        session,
        search_run,
        event_type="failed",
        message=error_message,
    )
    session.commit()

    updated = get_search_run(session, search_run.id)
    if updated is None:
        msg = "Failed search run could not be reloaded."
        raise RuntimeError(msg)
    return updated
