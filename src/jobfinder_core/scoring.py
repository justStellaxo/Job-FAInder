from __future__ import annotations

from jobfinder_core.models import CandidateProfile, JobPosting, JobScore, RequirementMatch


def _normalize(value: str) -> str:
    return value.strip().lower()


def _normalized_set(values: list[str]) -> set[str]:
    return {_normalize(value) for value in values if value.strip()}


def _title_match_score(job: JobPosting, profile: CandidateProfile) -> tuple[float, list[str]]:
    reasons: list[str] = []
    title = _normalize(job.title)
    targets = _normalized_set(profile.target_titles)
    if not targets:
        return 0.0, reasons

    if any(target in title or title in target for target in targets):
        reasons.append("Title matches target role.")
        return 30.0, reasons

    job_tokens = set(title.split())
    overlap = max((len(job_tokens & set(target.split())) for target in targets), default=0)
    if overlap >= 2:
        reasons.append("Title partially matches target role.")
        return 20.0, reasons
    return 0.0, reasons


def _location_score(job: JobPosting, profile: CandidateProfile) -> tuple[float, list[str]]:
    reasons: list[str] = []
    location = _normalize(job.location_normalized or job.location_raw)
    preferred_locations = _normalized_set(profile.preferred_locations)
    near = any(place in location for place in preferred_locations)
    if job.remote_type in profile.remote_preferences:
        reasons.append(f"Remote mode '{job.remote_type}' fits preferences.")
        if preferred_locations and not near and job.remote_type != "remote":
            reasons.append("Outside the preferred area.")
            return 5.0, reasons
        return 20.0, reasons

    if near:
        reasons.append("Location matches preferred region.")
        return 15.0, reasons

    if job.remote_type == "unknown":
        reasons.append("Remote mode is unknown, flagged for manual review.")
        return 5.0, reasons
    return 0.0, reasons


def _skill_score(
    job: JobPosting,
    profile: CandidateProfile,
) -> tuple[float, list[str], list[str], list[str]]:
    reasons: list[str] = []
    job_skills = _normalized_set(job.required_skills)
    must_have = _normalized_set(profile.must_have_skills)
    nice_to_have = _normalized_set(profile.nice_to_have_skills)

    matching_skills = sorted(skill for skill in must_have if skill in job_skills)
    missing_skills = sorted(skill for skill in must_have if skill not in job_skills)

    score = 0.0
    if must_have:
        coverage = len(matching_skills) / len(must_have)
        score += coverage * 35.0
        reasons.append(f"Must-have skill coverage is {coverage:.0%}.")

    nice_matches = sorted(skill for skill in nice_to_have if skill in job_skills)
    if nice_matches:
        score += min(len(nice_matches) * 2.5, 10.0)
        reasons.append("Nice-to-have skills are present.")

    return score, matching_skills, missing_skills, reasons


def _resume_requirement_matches(
    job: JobPosting,
    profile: CandidateProfile,
) -> tuple[float, list[RequirementMatch]]:
    facts_by_value = {
        _normalize(fact.normalized_value or fact.fact_value): fact
        for fact in profile.resume_facts
        if fact.fact_type == "skill"
    }
    matches: list[RequirementMatch] = []
    matched_count = 0
    for skill in _normalized_set(job.required_skills):
        fact = facts_by_value.get(skill)
        if fact is None:
            matches.append(
                RequirementMatch(
                    requirement_type="skill",
                    requirement_text=skill,
                    match_status="missing",
                    confidence=0.0,
                )
            )
            continue
        matched_count += 1
        matches.append(
            RequirementMatch(
                requirement_type="skill",
                requirement_text=skill,
                match_status="matched",
                resume_fact_id=fact.id,
                evidence_text=fact.source_text or fact.fact_value,
                confidence=fact.confidence,
            )
        )
    if not job.required_skills:
        return 0.0, matches
    return round((matched_count / len(_normalized_set(job.required_skills))) * 100.0, 2), matches


def score_job(job: JobPosting, profile: CandidateProfile) -> JobScore:
    if _normalize(job.company_name) in _normalized_set(profile.blacklisted_companies):
        return JobScore(
            rules_score=0.0,
            final_score=0.0,
            fit_band="low",
            matching_skills=[],
            missing_skills=sorted(_normalized_set(profile.must_have_skills)),
            reasons=["Company is blacklisted."],
            resume_match_score=0.0,
            requirement_matches=[],
        )

    title_score, title_reasons = _title_match_score(job, profile)
    location_score, location_reasons = _location_score(job, profile)
    skill_score, matching_skills, missing_skills, skill_reasons = _skill_score(job, profile)
    resume_match_score, requirement_matches = _resume_requirement_matches(job, profile)

    resume_bonus = resume_match_score * 0.1 if profile.resume_facts else 0.0
    rules_score = min(title_score + location_score + skill_score + resume_bonus, 100.0)
    if rules_score >= 75.0:
        fit_band = "high"
    elif rules_score >= 45.0:
        fit_band = "medium"
    else:
        fit_band = "low"

    return JobScore(
        rules_score=round(rules_score, 2),
        final_score=round(rules_score, 2),
        fit_band=fit_band,
        matching_skills=matching_skills,
        missing_skills=missing_skills,
        reasons=title_reasons + location_reasons + skill_reasons,
        resume_match_score=resume_match_score,
        requirement_matches=requirement_matches,
    )
