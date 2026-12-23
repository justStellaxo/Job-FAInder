from __future__ import annotations

from datetime import UTC, datetime
from uuid import uuid4

from sqlalchemy import (
    JSON,
    Boolean,
    DateTime,
    Float,
    ForeignKey,
    Integer,
    String,
    Text,
    UniqueConstraint,
)
from sqlalchemy.orm import Mapped, mapped_column, relationship

from jobfinder_api.db import Base


def utc_now() -> datetime:
    return datetime.now(UTC)


class SearchProfileORM(Base):
    __tablename__ = "search_profiles"

    id: Mapped[str] = mapped_column(String(36), primary_key=True, default=lambda: str(uuid4()))
    name: Mapped[str] = mapped_column(String(120), unique=True, index=True)
    target_titles: Mapped[list[str]] = mapped_column(JSON, default=list)
    required_skills: Mapped[list[str]] = mapped_column(JSON, default=list)
    nice_to_have_skills: Mapped[list[str]] = mapped_column(JSON, default=list)
    priority_skills: Mapped[list[str]] = mapped_column(JSON, default=list)
    preferred_locations: Mapped[list[str]] = mapped_column(JSON, default=list)
    remote_preferences: Mapped[list[str]] = mapped_column(JSON, default=list)
    preferred_languages: Mapped[list[str]] = mapped_column(JSON, default=list)
    salary_min: Mapped[int | None] = mapped_column(Integer, nullable=True)
    salary_max: Mapped[int | None] = mapped_column(Integer, nullable=True)
    blacklisted_companies: Mapped[list[str]] = mapped_column(JSON, default=list)
    whitelisted_companies: Mapped[list[str]] = mapped_column(JSON, default=list)
    active_resume_id: Mapped[str | None] = mapped_column(
        ForeignKey("resumes.id", ondelete="SET NULL"),
        index=True,
        nullable=True,
    )
    created_at: Mapped[datetime] = mapped_column(DateTime(timezone=True), default=utc_now)
    updated_at: Mapped[datetime] = mapped_column(
        DateTime(timezone=True),
        default=utc_now,
        onupdate=utc_now,
    )

    search_runs: Mapped[list[SearchRunORM]] = relationship(
        back_populates="search_profile",
        cascade="all, delete-orphan",
    )
    profile_resumes: Mapped[list[ProfileResumeORM]] = relationship(
        back_populates="search_profile",
        cascade="all, delete-orphan",
        foreign_keys="ProfileResumeORM.search_profile_id",
    )
    active_resume: Mapped[ResumeORM | None] = relationship(
        foreign_keys=[active_resume_id],
    )


class ApplicationAttemptORM(Base):
    __tablename__ = "application_attempts"

    target: Mapped[str] = mapped_column(String(320), primary_key=True)
    profile_id: Mapped[str] = mapped_column(String(36))
    created_at: Mapped[datetime] = mapped_column(DateTime(timezone=True), default=utc_now)


class JobBoardORM(Base):
    __tablename__ = "job_boards"

    name: Mapped[str] = mapped_column(String(64), primary_key=True)
    last_success: Mapped[datetime] = mapped_column(DateTime(timezone=True))
    count: Mapped[int] = mapped_column(Integer)


class SearchRunORM(Base):
    __tablename__ = "search_runs"

    id: Mapped[str] = mapped_column(String(36), primary_key=True, default=lambda: str(uuid4()))
    search_profile_id: Mapped[str] = mapped_column(
        ForeignKey("search_profiles.id", ondelete="CASCADE"),
        index=True,
    )
    resume_id: Mapped[str | None] = mapped_column(
        ForeignKey("resumes.id", ondelete="SET NULL"),
        index=True,
        nullable=True,
    )
    status: Mapped[str] = mapped_column(String(32), default="pending")
    started_at: Mapped[datetime] = mapped_column(DateTime(timezone=True), default=utc_now)
    completed_at: Mapped[datetime | None] = mapped_column(DateTime(timezone=True), nullable=True)
    error_message: Mapped[str | None] = mapped_column(Text, nullable=True)
    summary_json: Mapped[dict[str, object] | None] = mapped_column(JSON, nullable=True)

    search_profile: Mapped[SearchProfileORM] = relationship(back_populates="search_runs")
    resume: Mapped[ResumeORM | None] = relationship()
    sources: Mapped[list[SearchRunSourceORM]] = relationship(
        back_populates="search_run",
        cascade="all, delete-orphan",
    )
    results: Mapped[list[SearchRunResultORM]] = relationship(
        back_populates="search_run",
        cascade="all, delete-orphan",
    )
    events: Mapped[list[SearchRunEventORM]] = relationship(
        back_populates="search_run",
        cascade="all, delete-orphan",
    )


class SearchRunSourceORM(Base):
    __tablename__ = "search_run_sources"

    id: Mapped[str] = mapped_column(String(36), primary_key=True, default=lambda: str(uuid4()))
    search_run_id: Mapped[str] = mapped_column(
        ForeignKey("search_runs.id", ondelete="CASCADE"),
        index=True,
    )
    source_name: Mapped[str] = mapped_column(String(64))
    status: Mapped[str] = mapped_column(String(32), default="pending")
    fetched_count: Mapped[int] = mapped_column(Integer, default=0)
    error_message: Mapped[str | None] = mapped_column(Text, nullable=True)

    search_run: Mapped[SearchRunORM] = relationship(back_populates="sources")


class SearchRunResultORM(Base):
    __tablename__ = "search_run_results"

    id: Mapped[str] = mapped_column(String(36), primary_key=True, default=lambda: str(uuid4()))
    search_run_id: Mapped[str] = mapped_column(
        ForeignKey("search_runs.id", ondelete="CASCADE"),
        index=True,
    )
    company_id: Mapped[str | None] = mapped_column(
        ForeignKey("companies.id", ondelete="SET NULL"),
        index=True,
        nullable=True,
    )
    source_name: Mapped[str] = mapped_column(String(64))
    external_job_id: Mapped[str] = mapped_column(String(255))
    canonical_url: Mapped[str] = mapped_column(Text)
    company_name: Mapped[str] = mapped_column(String(255))
    title: Mapped[str] = mapped_column(String(255))
    location_raw: Mapped[str] = mapped_column(String(255))
    location_normalized: Mapped[str | None] = mapped_column(String(255), nullable=True)
    remote_type: Mapped[str] = mapped_column(String(32))
    description_text: Mapped[str] = mapped_column(Text)
    required_skills: Mapped[list[str]] = mapped_column(JSON, default=list)
    rules_score: Mapped[float] = mapped_column(Float)
    final_score: Mapped[float] = mapped_column(Float)
    fit_band: Mapped[str] = mapped_column(String(16))
    matching_skills: Mapped[list[str]] = mapped_column(JSON, default=list)
    missing_skills: Mapped[list[str]] = mapped_column(JSON, default=list)
    reasons: Mapped[list[str]] = mapped_column(JSON, default=list)
    llm_model: Mapped[str | None] = mapped_column(String(255), nullable=True)
    llm_task_type: Mapped[str | None] = mapped_column(String(64), nullable=True)
    llm_route_name: Mapped[str | None] = mapped_column(String(32), nullable=True)
    llm_prompt_version: Mapped[str | None] = mapped_column(String(64), nullable=True)
    llm_latency_ms: Mapped[float | None] = mapped_column(Float, nullable=True)
    llm_validation_status: Mapped[str | None] = mapped_column(String(32), nullable=True)
    llm_raw_response: Mapped[dict[str, object] | None] = mapped_column(JSON, nullable=True)
    fit_explanation_summary: Mapped[str | None] = mapped_column(Text, nullable=True)
    company_summary: Mapped[str | None] = mapped_column(Text, nullable=True)
    company_domain: Mapped[str | None] = mapped_column(String(255), nullable=True)
    company_headquarters: Mapped[str | None] = mapped_column(String(255), nullable=True)
    company_relationship_summary: Mapped[str | None] = mapped_column(Text, nullable=True)
    review_status: Mapped[str] = mapped_column(String(32), default="unreviewed")
    review_notes: Mapped[str | None] = mapped_column(Text, nullable=True)
    created_at: Mapped[datetime] = mapped_column(DateTime(timezone=True), default=utc_now)

    search_run: Mapped[SearchRunORM] = relationship(back_populates="results")
    company: Mapped[CompanyORM | None] = relationship(back_populates="results")
    evidence_items: Mapped[list[WebEvidenceORM]] = relationship(
        back_populates="search_run_result",
        cascade="all, delete-orphan",
    )
    resume_match: Mapped[ResumeMatchORM | None] = relationship(
        back_populates="search_run_result",
        cascade="all, delete-orphan",
    )
    enhancement_runs: Mapped[list[ResumeEnhancementRunORM]] = relationship(
        back_populates="search_run_result",
        cascade="all, delete-orphan",
    )
    evidence_claims: Mapped[list[EvidenceClaimORM]] = relationship(
        back_populates="search_run_result",
        cascade="all, delete-orphan",
    )


class SearchRunEventORM(Base):
    __tablename__ = "search_run_events"

    id: Mapped[str] = mapped_column(String(36), primary_key=True, default=lambda: str(uuid4()))
    search_run_id: Mapped[str] = mapped_column(
        ForeignKey("search_runs.id", ondelete="CASCADE"),
        index=True,
    )
    event_type: Mapped[str] = mapped_column(String(64))
    message: Mapped[str | None] = mapped_column(Text, nullable=True)
    payload_json: Mapped[dict[str, object] | None] = mapped_column(JSON, nullable=True)
    created_at: Mapped[datetime] = mapped_column(DateTime(timezone=True), default=utc_now)

    search_run: Mapped[SearchRunORM] = relationship(back_populates="events")


class CompanyORM(Base):
    __tablename__ = "companies"

    id: Mapped[str] = mapped_column(String(36), primary_key=True, default=lambda: str(uuid4()))
    name: Mapped[str] = mapped_column(String(255))
    normalized_name: Mapped[str] = mapped_column(String(255), unique=True, index=True)
    website_url: Mapped[str | None] = mapped_column(Text, nullable=True)
    industry: Mapped[str | None] = mapped_column(String(120), nullable=True)
    product_domain: Mapped[str | None] = mapped_column(String(255), nullable=True)
    headquarters: Mapped[str | None] = mapped_column(String(255), nullable=True)
    size_hint: Mapped[str | None] = mapped_column(String(64), nullable=True)
    summary: Mapped[str | None] = mapped_column(Text, nullable=True)
    hiring_relevance_notes: Mapped[str | None] = mapped_column(Text, nullable=True)
    created_at: Mapped[datetime] = mapped_column(DateTime(timezone=True), default=utc_now)
    updated_at: Mapped[datetime] = mapped_column(
        DateTime(timezone=True),
        default=utc_now,
        onupdate=utc_now,
    )

    results: Mapped[list[SearchRunResultORM]] = relationship(back_populates="company")
    evidence_items: Mapped[list[WebEvidenceORM]] = relationship(
        back_populates="company",
        cascade="all, delete-orphan",
    )
    outgoing_relationships: Mapped[list[CompanyRelationshipORM]] = relationship(
        back_populates="from_company",
        cascade="all, delete-orphan",
        foreign_keys="CompanyRelationshipORM.from_company_id",
    )
    incoming_relationships: Mapped[list[CompanyRelationshipORM]] = relationship(
        back_populates="to_company",
        cascade="all, delete-orphan",
        foreign_keys="CompanyRelationshipORM.to_company_id",
    )
    locations: Mapped[list[CompanyLocationORM]] = relationship(
        back_populates="company",
        cascade="all, delete-orphan",
    )
    evidence_claims: Mapped[list[EvidenceClaimORM]] = relationship(
        back_populates="company",
        cascade="all, delete-orphan",
    )


class CompanyRelationshipORM(Base):
    __tablename__ = "company_relationships"

    id: Mapped[str] = mapped_column(String(36), primary_key=True, default=lambda: str(uuid4()))
    from_company_id: Mapped[str] = mapped_column(
        ForeignKey("companies.id", ondelete="CASCADE"),
        index=True,
    )
    to_company_id: Mapped[str] = mapped_column(
        ForeignKey("companies.id", ondelete="CASCADE"),
        index=True,
    )
    relationship_type: Mapped[str] = mapped_column(String(32))
    confidence: Mapped[float] = mapped_column(Float, default=0.0)
    source_url: Mapped[str | None] = mapped_column(Text, nullable=True)
    evidence_text: Mapped[str | None] = mapped_column(Text, nullable=True)
    last_verified_at: Mapped[datetime | None] = mapped_column(
        DateTime(timezone=True),
        nullable=True,
    )
    created_at: Mapped[datetime] = mapped_column(DateTime(timezone=True), default=utc_now)

    from_company: Mapped[CompanyORM] = relationship(
        back_populates="outgoing_relationships",
        foreign_keys=[from_company_id],
    )
    to_company: Mapped[CompanyORM] = relationship(
        back_populates="incoming_relationships",
        foreign_keys=[to_company_id],
    )


class WebEvidenceORM(Base):
    __tablename__ = "web_evidence"

    id: Mapped[str] = mapped_column(String(36), primary_key=True, default=lambda: str(uuid4()))
    company_id: Mapped[str | None] = mapped_column(
        ForeignKey("companies.id", ondelete="CASCADE"),
        index=True,
        nullable=True,
    )
    search_run_result_id: Mapped[str | None] = mapped_column(
        ForeignKey("search_run_results.id", ondelete="CASCADE"),
        index=True,
        nullable=True,
    )
    evidence_kind: Mapped[str] = mapped_column(String(32))
    source_url: Mapped[str] = mapped_column(Text)
    title: Mapped[str | None] = mapped_column(String(255), nullable=True)
    snippet: Mapped[str] = mapped_column(Text)
    created_at: Mapped[datetime] = mapped_column(DateTime(timezone=True), default=utc_now)

    company: Mapped[CompanyORM | None] = relationship(back_populates="evidence_items")
    search_run_result: Mapped[SearchRunResultORM | None] = relationship(
        back_populates="evidence_items",
    )
    claims: Mapped[list[EvidenceClaimORM]] = relationship(
        back_populates="web_evidence",
        cascade="all, delete-orphan",
    )


class ResumeORM(Base):
    __tablename__ = "resumes"

    id: Mapped[str] = mapped_column(String(36), primary_key=True, default=lambda: str(uuid4()))
    original_filename: Mapped[str] = mapped_column(String(255))
    content_type: Mapped[str] = mapped_column(String(120))
    storage_path: Mapped[str] = mapped_column(Text)
    checksum_sha256: Mapped[str] = mapped_column(String(64), index=True)
    size_bytes: Mapped[int] = mapped_column(Integer)
    raw_text: Mapped[str | None] = mapped_column(Text, nullable=True)
    created_at: Mapped[datetime] = mapped_column(DateTime(timezone=True), default=utc_now)
    updated_at: Mapped[datetime] = mapped_column(
        DateTime(timezone=True),
        default=utc_now,
        onupdate=utc_now,
    )

    profile_links: Mapped[list[ProfileResumeORM]] = relationship(
        back_populates="resume",
        cascade="all, delete-orphan",
        foreign_keys="ProfileResumeORM.resume_id",
    )
    versions: Mapped[list[ResumeVersionORM]] = relationship(
        back_populates="resume",
        cascade="all, delete-orphan",
    )
    parses: Mapped[list[ResumeParseORM]] = relationship(
        back_populates="resume",
        cascade="all, delete-orphan",
    )
    facts: Mapped[list[ResumeFactORM]] = relationship(
        back_populates="resume",
        cascade="all, delete-orphan",
    )


class ProfileResumeORM(Base):
    __tablename__ = "profile_resumes"
    __table_args__ = (
        UniqueConstraint(
            "search_profile_id",
            "resume_id",
            name="uq_profile_resumes_profile_resume",
        ),
    )

    id: Mapped[str] = mapped_column(String(36), primary_key=True, default=lambda: str(uuid4()))
    search_profile_id: Mapped[str] = mapped_column(
        ForeignKey("search_profiles.id", ondelete="CASCADE"),
        index=True,
    )
    resume_id: Mapped[str] = mapped_column(
        ForeignKey("resumes.id", ondelete="CASCADE"),
        index=True,
    )
    is_active: Mapped[bool] = mapped_column(Boolean, default=False)
    created_at: Mapped[datetime] = mapped_column(DateTime(timezone=True), default=utc_now)

    search_profile: Mapped[SearchProfileORM] = relationship(
        back_populates="profile_resumes",
        foreign_keys=[search_profile_id],
    )
    resume: Mapped[ResumeORM] = relationship(
        back_populates="profile_links",
        foreign_keys=[resume_id],
    )


class ResumeVersionORM(Base):
    __tablename__ = "resume_versions"

    id: Mapped[str] = mapped_column(String(36), primary_key=True, default=lambda: str(uuid4()))
    resume_id: Mapped[str] = mapped_column(
        ForeignKey("resumes.id", ondelete="CASCADE"),
        index=True,
    )
    version_label: Mapped[str] = mapped_column(String(120), default="original")
    storage_path: Mapped[str] = mapped_column(Text)
    checksum_sha256: Mapped[str] = mapped_column(String(64))
    created_at: Mapped[datetime] = mapped_column(DateTime(timezone=True), default=utc_now)

    resume: Mapped[ResumeORM] = relationship(back_populates="versions")


class ResumeParseORM(Base):
    __tablename__ = "resume_parses"

    id: Mapped[str] = mapped_column(String(36), primary_key=True, default=lambda: str(uuid4()))
    resume_id: Mapped[str] = mapped_column(
        ForeignKey("resumes.id", ondelete="CASCADE"),
        index=True,
    )
    parser_version: Mapped[str] = mapped_column(String(64))
    raw_text: Mapped[str] = mapped_column(Text)
    structured_json: Mapped[dict[str, object] | None] = mapped_column(JSON, nullable=True)
    created_at: Mapped[datetime] = mapped_column(DateTime(timezone=True), default=utc_now)

    resume: Mapped[ResumeORM] = relationship(back_populates="parses")
    facts: Mapped[list[ResumeFactORM]] = relationship(
        back_populates="parse",
        cascade="all, delete-orphan",
    )


class ResumeFactORM(Base):
    __tablename__ = "resume_facts"

    id: Mapped[str] = mapped_column(String(36), primary_key=True, default=lambda: str(uuid4()))
    resume_id: Mapped[str] = mapped_column(
        ForeignKey("resumes.id", ondelete="CASCADE"),
        index=True,
    )
    resume_parse_id: Mapped[str | None] = mapped_column(
        ForeignKey("resume_parses.id", ondelete="SET NULL"),
        index=True,
        nullable=True,
    )
    fact_type: Mapped[str] = mapped_column(String(64))
    fact_value: Mapped[str] = mapped_column(Text)
    normalized_value: Mapped[str] = mapped_column(String(255), index=True)
    source_text: Mapped[str | None] = mapped_column(Text, nullable=True)
    source_start: Mapped[int | None] = mapped_column(Integer, nullable=True)
    source_end: Mapped[int | None] = mapped_column(Integer, nullable=True)
    confidence: Mapped[float] = mapped_column(Float, default=1.0)
    user_confirmed: Mapped[bool] = mapped_column(Boolean, default=False)
    created_at: Mapped[datetime] = mapped_column(DateTime(timezone=True), default=utc_now)

    resume: Mapped[ResumeORM] = relationship(back_populates="facts")
    parse: Mapped[ResumeParseORM | None] = relationship(back_populates="facts")


class CompanyLocationORM(Base):
    __tablename__ = "company_locations"
    __table_args__ = (
        UniqueConstraint(
            "company_id",
            "location_name",
            "location_scope",
            name="uq_company_locations_scope",
        ),
    )

    id: Mapped[str] = mapped_column(String(36), primary_key=True, default=lambda: str(uuid4()))
    company_id: Mapped[str] = mapped_column(
        ForeignKey("companies.id", ondelete="CASCADE"),
        index=True,
    )
    location_name: Mapped[str] = mapped_column(String(255))
    location_scope: Mapped[str] = mapped_column(String(64), default="job_location")
    city: Mapped[str | None] = mapped_column(String(120), nullable=True)
    region: Mapped[str | None] = mapped_column(String(120), nullable=True)
    country: Mapped[str | None] = mapped_column(String(120), nullable=True)
    confidence: Mapped[float] = mapped_column(Float, default=0.0)
    evidence_text: Mapped[str | None] = mapped_column(Text, nullable=True)
    source_url: Mapped[str | None] = mapped_column(Text, nullable=True)
    created_at: Mapped[datetime] = mapped_column(DateTime(timezone=True), default=utc_now)

    company: Mapped[CompanyORM] = relationship(back_populates="locations")
    evidence_claims: Mapped[list[EvidenceClaimORM]] = relationship(
        back_populates="company_location",
    )


class EvidenceClaimORM(Base):
    __tablename__ = "evidence_claims"

    id: Mapped[str] = mapped_column(String(36), primary_key=True, default=lambda: str(uuid4()))
    company_id: Mapped[str | None] = mapped_column(
        ForeignKey("companies.id", ondelete="CASCADE"),
        index=True,
        nullable=True,
    )
    company_location_id: Mapped[str | None] = mapped_column(
        ForeignKey("company_locations.id", ondelete="SET NULL"),
        index=True,
        nullable=True,
    )
    search_run_result_id: Mapped[str | None] = mapped_column(
        ForeignKey("search_run_results.id", ondelete="CASCADE"),
        index=True,
        nullable=True,
    )
    web_evidence_id: Mapped[str | None] = mapped_column(
        ForeignKey("web_evidence.id", ondelete="SET NULL"),
        index=True,
        nullable=True,
    )
    claim_type: Mapped[str] = mapped_column(String(64))
    claim_subject: Mapped[str] = mapped_column(String(255))
    claim_text: Mapped[str] = mapped_column(Text)
    location_scope: Mapped[str | None] = mapped_column(String(64), nullable=True)
    confidence: Mapped[float] = mapped_column(Float, default=0.0)
    verification_status: Mapped[str] = mapped_column(String(32), default="uncertain")
    created_at: Mapped[datetime] = mapped_column(DateTime(timezone=True), default=utc_now)

    company: Mapped[CompanyORM | None] = relationship(back_populates="evidence_claims")
    company_location: Mapped[CompanyLocationORM | None] = relationship(
        back_populates="evidence_claims",
    )
    search_run_result: Mapped[SearchRunResultORM | None] = relationship(
        back_populates="evidence_claims",
    )
    web_evidence: Mapped[WebEvidenceORM | None] = relationship(back_populates="claims")


class ResumeMatchORM(Base):
    __tablename__ = "resume_matches"

    id: Mapped[str] = mapped_column(String(36), primary_key=True, default=lambda: str(uuid4()))
    search_run_result_id: Mapped[str] = mapped_column(
        ForeignKey("search_run_results.id", ondelete="CASCADE"),
        index=True,
        unique=True,
    )
    resume_id: Mapped[str | None] = mapped_column(
        ForeignKey("resumes.id", ondelete="SET NULL"),
        index=True,
        nullable=True,
    )
    resume_match_score: Mapped[float] = mapped_column(Float, default=0.0)
    summary: Mapped[str | None] = mapped_column(Text, nullable=True)
    created_at: Mapped[datetime] = mapped_column(DateTime(timezone=True), default=utc_now)

    search_run_result: Mapped[SearchRunResultORM] = relationship(back_populates="resume_match")
    requirement_matches: Mapped[list[ResumeRequirementMatchORM]] = relationship(
        back_populates="resume_match",
        cascade="all, delete-orphan",
    )


class ResumeRequirementMatchORM(Base):
    __tablename__ = "resume_requirement_matches"

    id: Mapped[str] = mapped_column(String(36), primary_key=True, default=lambda: str(uuid4()))
    resume_match_id: Mapped[str] = mapped_column(
        ForeignKey("resume_matches.id", ondelete="CASCADE"),
        index=True,
    )
    resume_fact_id: Mapped[str | None] = mapped_column(
        ForeignKey("resume_facts.id", ondelete="SET NULL"),
        index=True,
        nullable=True,
    )
    requirement_type: Mapped[str] = mapped_column(String(64), default="skill")
    requirement_text: Mapped[str] = mapped_column(Text)
    match_status: Mapped[str] = mapped_column(String(32))
    evidence_text: Mapped[str | None] = mapped_column(Text, nullable=True)
    confidence: Mapped[float] = mapped_column(Float, default=0.0)

    resume_match: Mapped[ResumeMatchORM] = relationship(back_populates="requirement_matches")


class ResumeEnhancementRunORM(Base):
    __tablename__ = "resume_enhancement_runs"

    id: Mapped[str] = mapped_column(String(36), primary_key=True, default=lambda: str(uuid4()))
    search_run_result_id: Mapped[str] = mapped_column(
        ForeignKey("search_run_results.id", ondelete="CASCADE"),
        index=True,
    )
    resume_id: Mapped[str | None] = mapped_column(
        ForeignKey("resumes.id", ondelete="SET NULL"),
        index=True,
        nullable=True,
    )
    status: Mapped[str] = mapped_column(String(32), default="completed")
    summary: Mapped[str | None] = mapped_column(Text, nullable=True)
    created_at: Mapped[datetime] = mapped_column(DateTime(timezone=True), default=utc_now)

    search_run_result: Mapped[SearchRunResultORM] = relationship(back_populates="enhancement_runs")
    suggestions: Mapped[list[ResumeEnhancementSuggestionORM]] = relationship(
        back_populates="enhancement_run",
        cascade="all, delete-orphan",
    )
    drafts: Mapped[list[ResumeDraftORM]] = relationship(
        back_populates="enhancement_run",
        cascade="all, delete-orphan",
    )


class ResumeEnhancementSuggestionORM(Base):
    __tablename__ = "resume_enhancement_suggestions"

    id: Mapped[str] = mapped_column(String(36), primary_key=True, default=lambda: str(uuid4()))
    enhancement_run_id: Mapped[str] = mapped_column(
        ForeignKey("resume_enhancement_runs.id", ondelete="CASCADE"),
        index=True,
    )
    resume_fact_id: Mapped[str | None] = mapped_column(
        ForeignKey("resume_facts.id", ondelete="SET NULL"),
        index=True,
        nullable=True,
    )
    requirement_text: Mapped[str] = mapped_column(Text)
    original_resume_text: Mapped[str | None] = mapped_column(Text, nullable=True)
    suggested_text: Mapped[str] = mapped_column(Text)
    reason: Mapped[str] = mapped_column(Text)
    confidence: Mapped[float] = mapped_column(Float, default=0.0)
    truthfulness_status: Mapped[str] = mapped_column(String(32))
    user_decision: Mapped[str] = mapped_column(String(32), default="pending")
    created_at: Mapped[datetime] = mapped_column(DateTime(timezone=True), default=utc_now)

    enhancement_run: Mapped[ResumeEnhancementRunORM] = relationship(back_populates="suggestions")


class ResumeDraftORM(Base):
    __tablename__ = "resume_drafts"

    id: Mapped[str] = mapped_column(String(36), primary_key=True, default=lambda: str(uuid4()))
    enhancement_run_id: Mapped[str] = mapped_column(
        ForeignKey("resume_enhancement_runs.id", ondelete="CASCADE"),
        index=True,
    )
    status: Mapped[str] = mapped_column(String(32), default="created")
    created_at: Mapped[datetime] = mapped_column(DateTime(timezone=True), default=utc_now)

    enhancement_run: Mapped[ResumeEnhancementRunORM] = relationship(back_populates="drafts")
    sections: Mapped[list[ResumeDraftSectionORM]] = relationship(
        back_populates="draft",
        cascade="all, delete-orphan",
    )


class ResumeDraftSectionORM(Base):
    __tablename__ = "resume_draft_sections"

    id: Mapped[str] = mapped_column(String(36), primary_key=True, default=lambda: str(uuid4()))
    resume_draft_id: Mapped[str] = mapped_column(
        ForeignKey("resume_drafts.id", ondelete="CASCADE"),
        index=True,
    )
    section_name: Mapped[str] = mapped_column(String(120))
    section_text: Mapped[str] = mapped_column(Text)
    created_at: Mapped[datetime] = mapped_column(DateTime(timezone=True), default=utc_now)

    draft: Mapped[ResumeDraftORM] = relationship(back_populates="sections")
