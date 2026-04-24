from __future__ import annotations

from sqlalchemy import select
from sqlalchemy.orm import Session, selectinload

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
