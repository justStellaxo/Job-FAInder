from __future__ import annotations

import hashlib
import re
from collections.abc import Sequence
from pathlib import Path

from sqlalchemy import select
from sqlalchemy.orm import Session, selectinload

from jobfinder_api.config import settings
from jobfinder_api.models import (
    ProfileResumeORM,
    ResumeFactORM,
    ResumeORM,
    ResumeParseORM,
    ResumeVersionORM,
    SearchProfileORM,
    utc_now,
)
from jobfinder_api.schemas.resumes import ResumeCreate
from jobfinder_api.services.resume_documents import extract_resume_text

RESUME_PARSER_VERSION = "deterministic_resume_parser_v1"


def _normalize(value: str) -> str:
    return " ".join(value.lower().strip().split())


def _checksum(content: bytes) -> str:
    return hashlib.sha256(content).hexdigest()


def _storage_root() -> Path:
    root = Path(settings.resume_storage_path)
    root.mkdir(parents=True, exist_ok=True)
    return root


def _write_resume_file(filename: str, content: bytes) -> tuple[str, str]:
    checksum = _checksum(content)
    safe_name = re.sub(r"[^A-Za-z0-9_.-]+", "_", filename).strip("_") or "resume.txt"
    path = _storage_root() / f"{checksum[:16]}_{safe_name}"
    path.write_bytes(content)
    return str(path), checksum


def create_resume_from_text(session: Session, payload: ResumeCreate) -> ResumeORM:
    content = payload.raw_text.encode("utf-8")
    return create_resume_from_bytes(
        session,
        filename=payload.original_filename,
        content_type=payload.content_type,
        content=content,
    )


def create_resume_from_bytes(
    session: Session,
    *,
    filename: str,
    content_type: str,
    content: bytes,
) -> ResumeORM:
    if not content:
        msg = "Resume upload must not be empty."
        raise ValueError(msg)
    if len(content) > settings.resume_max_upload_bytes:
        msg = "Resume upload exceeds configured size limit."
        raise ValueError(msg)

    extracted = extract_resume_text(
        content,
        content_type=content_type,
        filename=filename,
    )
    storage_path, checksum = _write_resume_file(filename, content)
    resume = ResumeORM(
        original_filename=filename,
        content_type=content_type,
        storage_path=storage_path,
        checksum_sha256=checksum,
        size_bytes=len(content),
        raw_text=extracted.raw_text,
    )
    resume.versions.append(
        ResumeVersionORM(
            version_label="original",
            storage_path=storage_path,
            checksum_sha256=checksum,
        )
    )
    session.add(resume)
    session.commit()
    session.refresh(resume)
    return resume


def list_resumes(session: Session) -> Sequence[ResumeORM]:
    statement = (
        select(ResumeORM)
        .options(selectinload(ResumeORM.versions), selectinload(ResumeORM.facts))
        .order_by(ResumeORM.created_at.desc())
    )
    return session.scalars(statement).all()


def get_resume(session: Session, resume_id: str) -> ResumeORM | None:
    statement = (
        select(ResumeORM)
        .options(
            selectinload(ResumeORM.versions),
            selectinload(ResumeORM.parses),
            selectinload(ResumeORM.facts),
            selectinload(ResumeORM.profile_links),
        )
        .where(ResumeORM.id == resume_id)
    )
    return session.scalar(statement)


def link_resume_to_profile(
    session: Session,
    profile: SearchProfileORM,
    resume: ResumeORM,
) -> ProfileResumeORM:
    statement = select(ProfileResumeORM).where(
        ProfileResumeORM.search_profile_id == profile.id,
        ProfileResumeORM.resume_id == resume.id,
    )
    link = session.scalar(statement)
    if link is None:
        link = ProfileResumeORM(search_profile_id=profile.id, resume_id=resume.id)
        session.add(link)
    session.commit()
    session.refresh(link)
    return link


def set_active_resume(
    session: Session,
    profile: SearchProfileORM,
    resume: ResumeORM | None,
) -> SearchProfileORM:
    if resume is None:
        profile.active_resume_id = None
        for link in profile.profile_resumes:
            link.is_active = False
        session.add(profile)
        session.commit()
        session.refresh(profile)
        return profile

    link_resume_to_profile(session, profile, resume)
    refreshed = session.get(SearchProfileORM, profile.id)
    if refreshed is None:
        msg = "Search profile could not be reloaded."
        raise RuntimeError(msg)
    refreshed.active_resume_id = resume.id
    for link in refreshed.profile_resumes:
        link.is_active = link.resume_id == resume.id
    session.add(refreshed)
    session.commit()
    session.refresh(refreshed)
    return refreshed


def parse_resume(session: Session, resume: ResumeORM) -> ResumeParseORM:
    content = Path(resume.storage_path).read_bytes()
    extracted = extract_resume_text(
        content,
        content_type=resume.content_type,
        filename=resume.original_filename,
    )
    raw_text = extracted.raw_text
    existing_parse = session.scalar(
        select(ResumeParseORM)
        .where(
            ResumeParseORM.resume_id == resume.id,
            ResumeParseORM.parser_version == RESUME_PARSER_VERSION,
            ResumeParseORM.raw_text == raw_text,
        )
        .order_by(ResumeParseORM.created_at.desc())
    )
    if existing_parse is not None:
        if resume.raw_text != raw_text:
            resume.raw_text = raw_text
            resume.updated_at = utc_now()
            session.add(resume)
            session.commit()
        return existing_parse

    facts, parser_metadata = _extract_resume_facts(raw_text)
    parsed = ResumeParseORM(
        resume_id=resume.id,
        parser_version=RESUME_PARSER_VERSION,
        raw_text=raw_text,
        structured_json={
            "parser": RESUME_PARSER_VERSION,
            "document_parser": extracted.parser_name,
            "page_count": extracted.page_count,
            "warning": extracted.warning,
            **parser_metadata,
        },
    )
    session.add(parsed)
    session.flush()

    existing_fact_keys = {
        (fact_type, normalized_value)
        for fact_type, normalized_value in session.execute(
            select(ResumeFactORM.fact_type, ResumeFactORM.normalized_value).where(
                ResumeFactORM.resume_id == resume.id,
            )
        )
    }
    for fact in facts:
        fact_type = str(fact["fact_type"])
        fact_value = str(fact["fact_value"])
        normalized_value = _normalize(fact_value)[:255]
        fact_key = (fact_type, normalized_value)
        if fact_key in existing_fact_keys:
            continue
        existing_fact_keys.add(fact_key)
        parsed.facts.append(
            ResumeFactORM(
                resume_id=resume.id,
                fact_type=fact_type,
                fact_value=fact_value,
                normalized_value=normalized_value,
                source_text=str(fact["source_text"]),
                source_start=int(fact["source_start"]),
                source_end=int(fact["source_end"]),
                confidence=float(fact["confidence"]),
                user_confirmed=True,
            )
        )

    resume.raw_text = raw_text
    resume.updated_at = utc_now()
    session.add(resume)
    session.commit()
    session.refresh(parsed)
    return parsed


def list_resume_facts(session: Session, resume_id: str) -> Sequence[ResumeFactORM]:
    statement = (
        select(ResumeFactORM)
        .where(ResumeFactORM.resume_id == resume_id)
        .order_by(ResumeFactORM.fact_type.asc(), ResumeFactORM.created_at.asc())
    )
    return session.scalars(statement).all()


def _extract_facts(raw_text: str) -> list[dict[str, object]]:
    facts: list[dict[str, object]] = []
    seen: set[tuple[str, str]] = set()
    skill_terms = [
        "python",
        "fastapi",
        "postgresql",
        "docker",
        "kubernetes",
        "sql",
        "redis",
        "playwright",
        "llm",
        "llmops",
    ]
    lower = raw_text.lower()
    for term in skill_terms:
        start = lower.find(term)
        if start == -1:
            continue
        value = raw_text[start : start + len(term)]
        key = ("skill", _normalize(value))
        if key in seen:
            continue
        seen.add(key)
        facts.append(
            {
                "fact_type": "skill",
                "fact_value": value,
                "source_text": value,
                "source_start": start,
                "source_end": start + len(term),
                "confidence": 0.95,
            }
        )

    for pattern, fact_type in [
        (
            r"(?im)^\s*(senior|staff|lead|backend|platform|software).{0,80}"
            r"(engineer|developer)\b",
            "title",
        ),
        (r"(?im)^\s*(berlin|munich|hamburg|germany|remote eu|remote)\b", "location"),
    ]:
        for match in re.finditer(pattern, raw_text):
            value = " ".join(match.group(0).split())
            key = (fact_type, _normalize(value))
            if key in seen:
                continue
            seen.add(key)
            facts.append(
                {
                    "fact_type": fact_type,
                    "fact_value": value,
                    "source_text": match.group(0),
                    "source_start": match.start(),
                    "source_end": match.end(),
                    "confidence": 0.8,
                }
            )
    return facts


def _extract_resume_facts(raw_text: str) -> tuple[list[dict[str, object]], dict[str, object]]:
    if not settings.ai_available:
        return _extract_facts(raw_text), {"parser_mode": "deterministic"}

    try:
        from jobfinder_worker.openai_agent import build_default_openai_gateway

        result = build_default_openai_gateway().parse_resume(raw_text)
    except Exception as exc:
        return _extract_facts(raw_text), {
            "parser_mode": "deterministic_fallback",
            "llm_error": getattr(exc, "validation_status", "request_failed"),
        }

    facts = [
        {
            "fact_type": fact.category,
            "fact_value": fact.text,
            "source_text": fact.source_span.text,
            "source_start": fact.source_span.start,
            "source_end": fact.source_span.end,
            "confidence": 0.85,
        }
        for fact in result.payload.facts
    ]
    routing = getattr(result.gateway_result, "routing", None)
    return facts, {
        "parser_mode": "openai",
        "llm_model": getattr(routing, "model_name", None)
        or getattr(result.gateway_result, "model", None),
        "llm_prompt_version": result.prompt_version,
        "llm_route_name": getattr(routing, "route_name", None)
        or getattr(result.gateway_result, "route_name", None),
        "llm_latency_ms": result.gateway_result.timing.latency_ms,
        "llm_validation_status": result.validation_status,
    }


def build_profile_values_from_resume(resume: ResumeORM) -> dict[str, object]:
    facts = list(resume.facts)
    skills = sorted({fact.normalized_value for fact in facts if fact.fact_type == "skill"})
    titles = [fact.fact_value for fact in facts if fact.fact_type == "title"]
    locations = [fact.fact_value for fact in facts if fact.fact_type == "location"]
    return {
        "target_titles": titles[:3] or ["Software Engineer"],
        "required_skills": skills[:8],
        "preferred_locations": locations[:4],
        "remote_preferences": ["remote", "hybrid"],
    }
