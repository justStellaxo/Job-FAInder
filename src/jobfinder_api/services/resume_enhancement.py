from __future__ import annotations

from sqlalchemy import select
from sqlalchemy.orm import Session, selectinload

from jobfinder_api.config import settings
from jobfinder_api.models import (
    ResumeDraftORM,
    ResumeDraftSectionORM,
    ResumeEnhancementRunORM,
    ResumeEnhancementSuggestionORM,
    ResumeFactORM,
    SearchRunResultORM,
)
from jobfinder_core.statuses import USER_DECISIONS


def get_enhancement_run(session: Session, run_id: str) -> ResumeEnhancementRunORM | None:
    statement = (
        select(ResumeEnhancementRunORM)
        .options(
            selectinload(ResumeEnhancementRunORM.suggestions),
            selectinload(ResumeEnhancementRunORM.drafts).selectinload(ResumeDraftORM.sections),
        )
        .where(ResumeEnhancementRunORM.id == run_id)
    )
    return session.scalar(statement)


def create_enhancement_run(
    session: Session,
    result: SearchRunResultORM,
    *,
    resume_id: str | None,
) -> ResumeEnhancementRunORM:
    run = ResumeEnhancementRunORM(
        search_run_result_id=result.id,
        resume_id=resume_id,
        status="completed",
        summary="Review suggestions against the selected job before creating a draft.",
    )
    facts = _facts_for_resume(session, resume_id)
    ai_suggestions = _build_ai_suggestions(result, facts)
    if ai_suggestions is not None:
        run.summary = "AI-generated suggestions constrained to parsed resume facts."
        run.suggestions.extend(ai_suggestions)
        session.add(run)
        session.commit()
        refreshed = get_enhancement_run(session, run.id)
        if refreshed is None:
            msg = "Enhancement run could not be reloaded."
            raise RuntimeError(msg)
        return refreshed

    fact_by_skill = {
        fact.normalized_value: fact
        for fact in facts
        if fact.fact_type == "skill" and fact.user_confirmed
    }
    for skill in result.required_skills:
        normalized = " ".join(skill.lower().strip().split())
        fact = fact_by_skill.get(normalized)
        if fact is None:
            run.suggestions.append(
                ResumeEnhancementSuggestionORM(
                    resume_fact_id=None,
                    requirement_text=skill,
                    original_resume_text=None,
                    suggested_text=f"Do not claim {skill} unless you can add real experience.",
                    reason="The selected resume does not currently support this requirement.",
                    confidence=0.4,
                    truthfulness_status="unsupported_do_not_claim",
                    user_decision="pending",
                )
            )
            continue

        run.suggestions.append(
            ResumeEnhancementSuggestionORM(
                resume_fact_id=fact.id,
                requirement_text=skill,
                original_resume_text=fact.source_text or fact.fact_value,
                suggested_text=(
                    f"Surface {fact.fact_value} in a relevant experience bullet for "
                    f"{result.title}."
                ),
                reason="The resume contains a matching confirmed fact for this requirement.",
                confidence=0.9,
                truthfulness_status="supported",
                user_decision="pending",
            )
        )
    session.add(run)
    session.commit()
    refreshed = get_enhancement_run(session, run.id)
    if refreshed is None:
        msg = "Enhancement run could not be reloaded."
        raise RuntimeError(msg)
    return refreshed


def update_suggestion_decision(
    session: Session,
    suggestion_id: str,
    *,
    user_decision: str,
) -> ResumeEnhancementSuggestionORM | None:
    suggestion = session.get(ResumeEnhancementSuggestionORM, suggestion_id)
    if suggestion is None:
        return None
    if user_decision not in USER_DECISIONS:
        msg = "Invalid suggestion decision."
        raise ValueError(msg)
    if (
        user_decision == "approved"
        and suggestion.truthfulness_status == "unsupported_do_not_claim"
    ):
        msg = "Unsupported suggestions cannot be approved."
        raise ValueError(msg)
    suggestion.user_decision = user_decision
    session.add(suggestion)
    session.commit()
    session.refresh(suggestion)
    return suggestion


def create_draft(session: Session, run: ResumeEnhancementRunORM) -> ResumeDraftORM:
    approved = [
        suggestion
        for suggestion in run.suggestions
        if suggestion.user_decision == "approved"
        and suggestion.truthfulness_status in {"supported", "needs_verification"}
    ]
    draft = ResumeDraftORM(enhancement_run_id=run.id)
    draft.sections.append(
        ResumeDraftSectionORM(
            section_name="Targeted Experience",
            section_text="\n".join(f"- {suggestion.suggested_text}" for suggestion in approved)
            or "No approved suggestions yet.",
        )
    )
    session.add(draft)
    session.commit()
    session.refresh(draft)
    return draft


def _facts_for_resume(session: Session, resume_id: str | None) -> list[ResumeFactORM]:
    if resume_id is None:
        return []
    statement = select(ResumeFactORM).where(ResumeFactORM.resume_id == resume_id)
    return list(session.scalars(statement).all())


def _build_ai_suggestions(
    result: SearchRunResultORM,
    facts: list[ResumeFactORM],
) -> list[ResumeEnhancementSuggestionORM] | None:
    if not settings.ollama_runtime_enabled or not facts:
        return None

    fact_by_id = {fact.id: fact for fact in facts}
    context = {
        "job": {
            "title": result.title,
            "company_name": result.company_name,
            "location": result.location_raw,
            "description_text": result.description_text,
            "required_skills": result.required_skills,
            "missing_skills": result.missing_skills,
        },
        "resume_fact_ids": list(fact_by_id),
        "resume_facts": [
            {
                "fact_id": fact.id,
                "category": fact.fact_type,
                "text": fact.fact_value,
                "source_text": fact.source_text,
            }
            for fact in facts
        ],
    }
    try:
        from jobfinder_worker.ollama_agent import build_default_ollama_gateway

        enhancement = build_default_ollama_gateway().enhance_resume_for_job(context)
    except Exception:
        return None

    suggestions: list[ResumeEnhancementSuggestionORM] = []
    for suggestion in enhancement.payload.suggestions:
        resume_fact = next(
            (
                fact_by_id[fact_id]
                for fact_id in suggestion.supporting_resume_fact_refs
                if fact_id in fact_by_id
            ),
            None,
        )
        suggestions.append(
            ResumeEnhancementSuggestionORM(
                resume_fact_id=resume_fact.id if resume_fact else None,
                requirement_text=suggestion.target_section,
                original_resume_text=(
                    resume_fact.source_text or resume_fact.fact_value if resume_fact else None
                ),
                suggested_text=suggestion.suggested_text,
                reason=suggestion.rationale
                or "Generated from the selected job and parsed resume facts.",
                confidence=0.75,
                truthfulness_status=suggestion.truthfulness_status,
                user_decision="pending",
            )
        )
    return suggestions
