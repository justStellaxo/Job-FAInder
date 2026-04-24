from __future__ import annotations

from datetime import datetime

from pydantic import BaseModel, ConfigDict


class WebEvidenceRead(BaseModel):
    model_config = ConfigDict(from_attributes=True)

    id: str
    company_id: str | None
    search_run_result_id: str | None
    evidence_kind: str
    source_url: str
    title: str | None
    snippet: str
    created_at: datetime


class EvidenceClaimRead(BaseModel):
    model_config = ConfigDict(from_attributes=True)

    id: str
    company_id: str | None
    company_location_id: str | None
    search_run_result_id: str | None
    web_evidence_id: str | None
    claim_type: str
    claim_subject: str
    claim_text: str
    location_scope: str | None
    confidence: float
    verification_status: str
    created_at: datetime


class CompanyLocationRead(BaseModel):
    model_config = ConfigDict(from_attributes=True)

    id: str
    company_id: str
    location_name: str
    location_scope: str
    city: str | None
    region: str | None
    country: str | None
    confidence: float
    evidence_text: str | None
    source_url: str | None
    created_at: datetime


class CompanySummaryRead(BaseModel):
    model_config = ConfigDict(from_attributes=True)

    id: str
    name: str
    normalized_name: str
    website_url: str | None
    industry: str | None
    product_domain: str | None
    headquarters: str | None
    size_hint: str | None
    summary: str | None
    hiring_relevance_notes: str | None
    created_at: datetime
    updated_at: datetime


class CompanyRelationshipRead(BaseModel):
    id: str
    from_company_id: str
    from_company_name: str
    to_company_id: str
    to_company_name: str
    relationship_type: str
    confidence: float
    source_url: str | None
    evidence_text: str | None
    last_verified_at: datetime | None
    created_at: datetime


class CompanyDetailRead(CompanySummaryRead):
    evidence_items: list[WebEvidenceRead]
    locations: list[CompanyLocationRead]
    evidence_claims: list[EvidenceClaimRead]
    outgoing_relationships: list[CompanyRelationshipRead]
    incoming_relationships: list[CompanyRelationshipRead]
