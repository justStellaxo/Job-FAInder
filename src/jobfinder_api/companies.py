from __future__ import annotations

from typing import Annotated

from fastapi import (
    APIRouter,
    Depends,
    HTTPException,
    status,
)
from sqlalchemy.orm import Session

from jobfinder_api.db import get_session
from jobfinder_api.schemas.company import (
    CompanyDetailRead,
    CompanyLocationRead,
    CompanyRelationshipRead,
    CompanySummaryRead,
    EvidenceClaimRead,
    WebEvidenceRead,
)
from jobfinder_api.services.companies import get_company, list_company_relationships

SessionDependency = Annotated[Session, Depends(get_session)]
router = APIRouter(tags=["Companies"])


def _serialize_company_relationship(relationship) -> CompanyRelationshipRead:
    return CompanyRelationshipRead(
        id=relationship.id,
        from_company_id=relationship.from_company_id,
        from_company_name=relationship.from_company.name,
        to_company_id=relationship.to_company_id,
        to_company_name=relationship.to_company.name,
        relationship_type=relationship.relationship_type,
        confidence=relationship.confidence,
        source_url=relationship.source_url,
        evidence_text=relationship.evidence_text,
        last_verified_at=relationship.last_verified_at,
        created_at=relationship.created_at,
    )


@router.get("/api/v1/companies/{company_id}", response_model=CompanyDetailRead)
async def get_company_endpoint(
    company_id: str,
    session: SessionDependency,
) -> CompanyDetailRead:
    company = get_company(session, company_id)
    if company is None:
        raise HTTPException(
            status_code=status.HTTP_404_NOT_FOUND,
            detail="Company not found.",
        )
    return CompanyDetailRead(
        **CompanySummaryRead.model_validate(company).model_dump(),
        evidence_items=[
            WebEvidenceRead.model_validate(evidence) for evidence in company.evidence_items
        ],
        locations=[CompanyLocationRead.model_validate(location) for location in company.locations],
        evidence_claims=[
            EvidenceClaimRead.model_validate(claim) for claim in company.evidence_claims
        ],
        outgoing_relationships=[
            _serialize_company_relationship(relationship)
            for relationship in company.outgoing_relationships
        ],
        incoming_relationships=[
            _serialize_company_relationship(relationship)
            for relationship in company.incoming_relationships
        ],
    )


@router.get(
    "/api/v1/companies/{company_id}/relationships",
    response_model=list[CompanyRelationshipRead],
)
async def list_company_relationships_endpoint(
    company_id: str,
    session: SessionDependency,
) -> list[CompanyRelationshipRead]:
    company = get_company(session, company_id)
    if company is None:
        raise HTTPException(
            status_code=status.HTTP_404_NOT_FOUND,
            detail="Company not found.",
        )
    return [
        _serialize_company_relationship(relationship)
        for relationship in list_company_relationships(session, company_id)
    ]
