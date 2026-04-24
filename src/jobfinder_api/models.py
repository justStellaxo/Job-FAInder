from __future__ import annotations

from datetime import UTC, datetime
from uuid import uuid4

from sqlalchemy import JSON, DateTime, Float, ForeignKey, Integer, String, Text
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


class SearchRunORM(Base):
    __tablename__ = "search_runs"

    id: Mapped[str] = mapped_column(String(36), primary_key=True, default=lambda: str(uuid4()))
    search_profile_id: Mapped[str] = mapped_column(
        ForeignKey("search_profiles.id", ondelete="CASCADE"),
        index=True,
    )
    status: Mapped[str] = mapped_column(String(32), default="pending")
    started_at: Mapped[datetime] = mapped_column(DateTime(timezone=True), default=utc_now)
    completed_at: Mapped[datetime | None] = mapped_column(DateTime(timezone=True), nullable=True)
    error_message: Mapped[str | None] = mapped_column(Text, nullable=True)
    summary_json: Mapped[dict[str, object] | None] = mapped_column(JSON, nullable=True)

    search_profile: Mapped[SearchProfileORM] = relationship(back_populates="search_runs")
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
