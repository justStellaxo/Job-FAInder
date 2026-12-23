"""Rank a bounded shortlist and prepare evidence-linked suggestions in one request."""

import json

from pydantic import BaseModel, Field, ValidationError
from sqlalchemy.orm import Session

from jobfinder_api.config import settings
from jobfinder_api.models import ResumeEnhancementRunORM, ResumeEnhancementSuggestionORM
from jobfinder_worker.openai_agent import ProviderError, build_default_openai_gateway


class Highlight(BaseModel):
    fact: int = Field(strict=True, ge=0)
    text: str = Field(min_length=1, max_length=450)


class Choice(BaseModel):
    job: int = Field(strict=True, ge=0)
    reason: str = Field(min_length=1, max_length=500)
    highlights: list[Highlight] = Field(max_length=3)


class Ranking(BaseModel):
    picks: list[Choice] = Field(max_length=10)


def _rank(profile, rows, facts, limit):
    request = {
        "max_picks": limit,
        "titles": profile.target_titles,
        "locations": profile.preferred_locations,
        "work_modes": profile.remote_preferences,
        "desired_skills": profile.required_skills,
        "preferred_languages": profile.preferred_languages,
        "annual_salary_min_eur": profile.salary_min,
        "facts": [
            {"fact": i, "type": f.fact_type, "value": f.fact_value, "source": f.source_text[:350]}
            for i, f in enumerate(facts)
        ],
        "jobs": [
            {
                "job": i,
                "title": job.title,
                "company": job.company_name,
                "location": job.location_raw,
                "mode": job.remote_type,
                "skills": job.required_skills[:30],
                "excerpt": job.description_text[:1300],
            }
            for i, job in enumerate(rows)
        ],
    }
    result = build_default_openai_gateway().generate(
        "application_matches",
        json.dumps(request, ensure_ascii=False),
        system_prompt=(
            'Return JSON {"picks":[{"job":0,"reason":"...","highlights":'
            '[{"fact":0,"text":"..."}]}]}. Use only supplied numeric indices. '
            "Rank up to max_picks genuinely suitable openings by role, location eligibility, "
            "work mode, languages, salary and documented experience. Omit poor matches. "
            "Mention uncertainties. Do not assume pay, currency or work eligibility. "
            "For each, suggest 0-3 concise CV bullets in the language of the facts. "
            "Each bullet must be fully supported by its one cited fact and source text. "
            "Use accurate terminology from the ad without keyword stuffing. Never invent "
            "skills, dates, metrics, duties, eligibility, seniority or credentials."
        ),
        output_format="json",
    )
    ranking = Ranking.model_validate_json(result.content)
    indices = [pick.job for pick in ranking.picks]
    if len(indices) != len(set(indices)) or any(i >= len(rows) for i in indices):
        raise ValueError("Invalid selection")
    return ranking.picks[:limit]


def prepare_matches(session: Session, profile, rows, limit: int, use_ai: bool):
    facts = [f for f in profile.active_resume.facts if f.user_confirmed and f.source_text][:80]
    mode = "local"
    picks = None
    if use_ai and settings.ai_available and settings.ai_job_limit and facts and rows:
        try:
            picks = _rank(profile, rows, facts, limit)
            mode = "ai"
        except (ProviderError, ValidationError, ValueError):
            mode = "fallback"
    if picks is None:
        picks = [
            Choice(
                job=i,
                reason=(job.fit_explanation_summary or "Profile and resume score")[:500],
                highlights=[
                    Highlight(fact=n, text=f.fact_value)
                    for n, f in enumerate(facts)
                    if f.fact_type == "skill" and f.normalized_value in job.required_skills
                ][:3],
            )
            for i, job in enumerate(rows[:limit])
        ]
    prepared = []
    for pick in picks:
        result = rows[pick.job]
        run = ResumeEnhancementRunORM(
            search_run_result_id=result.id,
            resume_id=profile.active_resume_id,
            summary=f"{'AI' if mode == 'ai' else 'Local'} match: {pick.reason}",
        )
        for item in pick.highlights:
            if item.fact >= len(facts) or not item.text.strip():
                continue
            fact = facts[item.fact]
            run.suggestions.append(
                ResumeEnhancementSuggestionORM(
                    resume_fact_id=fact.id,
                    requirement_text=fact.fact_value,
                    original_resume_text=fact.source_text,
                    suggested_text=item.text.strip(),
                    reason=pick.reason,
                    confidence=fact.confidence,
                    truthfulness_status="supported",
                    user_decision="pending",
                )
            )
        session.add(run)
        prepared.append((result, run))
    session.commit()
    return mode, prepared
