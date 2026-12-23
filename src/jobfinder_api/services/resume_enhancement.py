from __future__ import annotations

import io

from docx import Document
from sqlalchemy import select
from sqlalchemy.orm import Session, selectinload

from jobfinder_api.config import settings
from jobfinder_api.models import (
    ResumeDraftORM,
    ResumeDraftSectionORM,
    ResumeEnhancementRunORM,
    ResumeEnhancementSuggestionORM,
    ResumeFactORM,
    ResumeORM,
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


def get_draft(session: Session, draft_id: str) -> ResumeDraftORM | None:
    statement = (
        select(ResumeDraftORM)
        .options(
            selectinload(ResumeDraftORM.sections),
            selectinload(ResumeDraftORM.enhancement_run),
        )
        .where(ResumeDraftORM.id == draft_id)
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
        summary="Local rule-based suggestions. Review them before creating a draft.",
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
                suggested_text=fact.fact_value,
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
    if user_decision == "approved":
        if not _supported(session, suggestion):
            raise ValueError("Approval requires evidence from a confirmed resume fact.")
    suggestion.user_decision = user_decision
    session.add(suggestion)
    session.commit()
    session.refresh(suggestion)
    return suggestion


def _supported(session: Session, suggestion: ResumeEnhancementSuggestionORM) -> bool:
    if suggestion.truthfulness_status != "supported" or not suggestion.resume_fact_id:
        return False
    fact = session.get(ResumeFactORM, suggestion.resume_fact_id)
    return bool(
        fact
        and fact.user_confirmed
        and fact.resume_id == suggestion.enhancement_run.resume_id
        and (fact.source_text or fact.fact_value) == suggestion.original_resume_text
    )


def create_draft(
    session: Session,
    run: ResumeEnhancementRunORM,
    *,
    approved_only: bool = True,
) -> ResumeDraftORM:
    approved = [
        suggestion
        for suggestion in run.suggestions
        if suggestion.user_decision == "approved" and _supported(session, suggestion)
    ]
    draft = ResumeDraftORM(enhancement_run_id=run.id)
    result = run.search_run_result
    resume = None
    if approved and approved[0].resume_fact_id:
        fact = session.get(ResumeFactORM, approved[0].resume_fact_id)
        resume = fact.resume if fact is not None else None
    if resume is None and run.resume_id is not None:
        resume = session.get(ResumeORM, run.resume_id)

    for section_name, section_text in _draft_sections(
        result,
        resume_raw_text=resume.raw_text if resume is not None else None,
        suggestions=approved,
        approved_only=approved_only,
    ):
        draft.sections.append(
            ResumeDraftSectionORM(
                section_name=section_name,
                section_text=section_text,
            )
        )
    session.add(draft)
    session.commit()
    session.refresh(draft)
    return draft


def update_draft_section(
    session: Session,
    section_id: str,
    *,
    section_text: str,
) -> ResumeDraftSectionORM | None:
    section = session.get(ResumeDraftSectionORM, section_id)
    if section is None:
        return None
    section.section_text = section_text
    session.add(section)
    session.commit()
    session.refresh(section)
    return section


def render_docx(draft: ResumeDraftORM) -> bytes:
    """Keep private planning notes and company research out of the application."""
    sections = {s.section_name: s.section_text.strip() for s in draft.sections}
    original = sections.get("Original Resume Snapshot", "")
    if not original or original == "No original resume text is attached.":
        raise ValueError("Attach a resume before exporting a Word document.")
    document = Document()
    document.core_properties.author = ""
    document.core_properties.comments = ""
    for line in original.splitlines():
        document.add_paragraph(line)
    highlights = sections.get("Targeted Experience", "")
    if highlights and not highlights.startswith(("- No approved", "- No supported")):
        document.add_heading("Relevant experience and skills", level=1)
        for line in highlights.splitlines():
            if line.strip():
                document.add_paragraph(line.removeprefix("- "), style="List Bullet")
    buffer = io.BytesIO()
    document.save(buffer)
    return buffer.getvalue()


def render_draft_export(draft: ResumeDraftORM, *, export_format: str) -> str:
    sections = sorted(draft.sections, key=lambda section: section.created_at)
    if export_format == "text":
        return "\n\n".join(
            f"{section.section_name.upper()}\n{section.section_text}".strip()
            for section in sections
        ).strip()
    if export_format != "markdown":
        msg = "Unsupported resume draft export format."
        raise ValueError(msg)
    return "\n\n".join(
        f"## {section.section_name}\n\n{section.section_text}".strip() for section in sections
    ).strip()


def _facts_for_resume(session: Session, resume_id: str | None) -> list[ResumeFactORM]:
    if resume_id is None:
        return []
    statement = select(ResumeFactORM).where(
        ResumeFactORM.resume_id == resume_id, ResumeFactORM.user_confirmed.is_(True)
    )
    return list(session.scalars(statement).all())


def _build_ai_suggestions(
    result: SearchRunResultORM,
    facts: list[ResumeFactORM],
) -> list[ResumeEnhancementSuggestionORM] | None:
    if not settings.ai_available or not facts:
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
        "company_context": {
            "summary": result.company_summary,
            "product_domain": result.company_domain,
            "headquarters": result.company_headquarters,
            "relationship_summary": result.company_relationship_summary,
            "evidence_claims": [
                {
                    "claim_type": claim.claim_type,
                    "claim_text": claim.claim_text,
                    "verification_status": claim.verification_status,
                    "confidence": claim.confidence,
                }
                for claim in result.evidence_claims[:8]
            ],
            "evidence_items": [
                {
                    "kind": evidence.evidence_kind,
                    "title": evidence.title,
                    "snippet": evidence.snippet,
                    "source_url": evidence.source_url,
                }
                for evidence in result.evidence_items[:8]
            ],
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
        from jobfinder_worker.openai_agent import build_default_openai_gateway

        enhancement = build_default_openai_gateway().enhance_resume_for_job(context)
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


def _draft_sections(
    result: SearchRunResultORM,
    *,
    resume_raw_text: str | None,
    suggestions: list[ResumeEnhancementSuggestionORM],
    approved_only: bool,
) -> list[tuple[str, str]]:
    targeted_bullets = [f"- {suggestion.suggested_text}" for suggestion in suggestions]
    if not targeted_bullets:
        targeted_bullets = [
            "- No approved supported suggestions yet."
            if approved_only
            else "- No supported suggestions were generated."
        ]

    skills = sorted(
        {suggestion.requirement_text for suggestion in suggestions if suggestion.requirement_text}
    )
    missing = sorted(set(result.missing_skills or []))
    company_lines = [
        result.company_summary,
        f"Product/domain: {result.company_domain}" if result.company_domain else None,
        f"Headquarters: {result.company_headquarters}" if result.company_headquarters else None,
        result.company_relationship_summary,
    ]
    company_text = "\n".join(line for line in company_lines if line) or (
        "No company context captured for this result."
    )
    truthfulness_lines = [
        "- Use only approved suggestions supported by confirmed facts.",
        "- Do not add missing skills unless the user can back them with real experience.",
    ]
    if missing:
        truthfulness_lines.append(f"- Missing or unsupported job skills: {', '.join(missing)}.")

    original_snapshot = (resume_raw_text or "No original resume text is attached.").strip()

    return [
        (
            "Target Role",
            "\n".join(
                [
                    f"{result.title} at {result.company_name}",
                    f"Location: {result.location_raw}",
                    f"Work mode: {result.remote_type}",
                    f"Fit: {result.fit_band} ({result.final_score:.0f})",
                ]
            ),
        ),
        ("Company Context", company_text),
        ("Targeted Experience", "\n".join(targeted_bullets)),
        (
            "Skills Alignment",
            "\n".join(
                [
                    "Supported target skills: "
                    f"{', '.join(skills) if skills else 'none approved yet'}",
                    "Job skills still needing proof: "
                    f"{', '.join(missing) if missing else 'none flagged'}",
                ]
            ),
        ),
        ("Truthfulness Review", "\n".join(truthfulness_lines)),
        ("Original Resume Snapshot", original_snapshot),
    ]
