from __future__ import annotations

from sqlalchemy import or_, select
from sqlalchemy.orm import Session, selectinload

from jobfinder_api.models import CompanyORM, CompanyRelationshipORM


def get_company(session: Session, company_id: str) -> CompanyORM | None:
    statement = (
        select(CompanyORM)
        .options(
            selectinload(CompanyORM.evidence_items),
            selectinload(CompanyORM.locations),
            selectinload(CompanyORM.evidence_claims),
            selectinload(CompanyORM.outgoing_relationships).selectinload(
                CompanyRelationshipORM.to_company,
            ),
            selectinload(CompanyORM.incoming_relationships).selectinload(
                CompanyRelationshipORM.from_company,
            ),
        )
        .where(CompanyORM.id == company_id)
    )
    return session.scalar(statement)


def list_company_relationships(
    session: Session,
    company_id: str,
) -> list[CompanyRelationshipORM]:
    statement = (
        select(CompanyRelationshipORM)
        .options(
            selectinload(CompanyRelationshipORM.from_company),
            selectinload(CompanyRelationshipORM.to_company),
        )
        .where(
            or_(
                CompanyRelationshipORM.from_company_id == company_id,
                CompanyRelationshipORM.to_company_id == company_id,
            )
        )
        .order_by(
            CompanyRelationshipORM.confidence.desc(),
            CompanyRelationshipORM.created_at.asc(),
        )
    )
    return list(session.scalars(statement).all())
