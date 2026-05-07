from __future__ import annotations

import sqlalchemy as sa

from alembic import op

revision = "0005_add_company_intelligence_tables"
down_revision = "0004_add_review_fields_and_run_events"
branch_labels = None
depends_on = None


def upgrade() -> None:
    op.create_table(
        "companies",
        sa.Column("id", sa.String(length=36), primary_key=True, nullable=False),
        sa.Column("name", sa.String(length=255), nullable=False),
        sa.Column("normalized_name", sa.String(length=255), nullable=False),
        sa.Column("website_url", sa.Text(), nullable=True),
        sa.Column("industry", sa.String(length=120), nullable=True),
        sa.Column("product_domain", sa.String(length=255), nullable=True),
        sa.Column("headquarters", sa.String(length=255), nullable=True),
        sa.Column("size_hint", sa.String(length=64), nullable=True),
        sa.Column("summary", sa.Text(), nullable=True),
        sa.Column("hiring_relevance_notes", sa.Text(), nullable=True),
        sa.Column("created_at", sa.DateTime(timezone=True), nullable=False),
        sa.Column("updated_at", sa.DateTime(timezone=True), nullable=False),
        sa.UniqueConstraint("normalized_name", name="uq_companies_normalized_name"),
    )
    op.create_index("ix_companies_normalized_name", "companies", ["normalized_name"])

    op.create_table(
        "company_relationships",
        sa.Column("id", sa.String(length=36), primary_key=True, nullable=False),
        sa.Column("from_company_id", sa.String(length=36), nullable=False),
        sa.Column("to_company_id", sa.String(length=36), nullable=False),
        sa.Column("relationship_type", sa.String(length=32), nullable=False),
        sa.Column("confidence", sa.Float(), nullable=False),
        sa.Column("source_url", sa.Text(), nullable=True),
        sa.Column("evidence_text", sa.Text(), nullable=True),
        sa.Column("last_verified_at", sa.DateTime(timezone=True), nullable=True),
        sa.Column("created_at", sa.DateTime(timezone=True), nullable=False),
        sa.ForeignKeyConstraint(
            ["from_company_id"],
            ["companies.id"],
            name="fk_company_relationships_from_company_id",
            ondelete="CASCADE",
        ),
        sa.ForeignKeyConstraint(
            ["to_company_id"],
            ["companies.id"],
            name="fk_company_relationships_to_company_id",
            ondelete="CASCADE",
        ),
    )
    op.create_index(
        "ix_company_relationships_from_company_id",
        "company_relationships",
        ["from_company_id"],
    )
    op.create_index(
        "ix_company_relationships_to_company_id",
        "company_relationships",
        ["to_company_id"],
    )

    op.add_column(
        "search_run_results",
        sa.Column("company_id", sa.String(length=36), nullable=True),
    )
    op.add_column(
        "search_run_results",
        sa.Column("company_summary", sa.Text(), nullable=True),
    )
    op.add_column(
        "search_run_results",
        sa.Column("company_domain", sa.String(length=255), nullable=True),
    )
    op.add_column(
        "search_run_results",
        sa.Column("company_headquarters", sa.String(length=255), nullable=True),
    )
    op.add_column(
        "search_run_results",
        sa.Column("company_relationship_summary", sa.Text(), nullable=True),
    )
    op.create_index("ix_search_run_results_company_id", "search_run_results", ["company_id"])

    op.create_table(
        "web_evidence",
        sa.Column("id", sa.String(length=36), primary_key=True, nullable=False),
        sa.Column("company_id", sa.String(length=36), nullable=True),
        sa.Column("search_run_result_id", sa.String(length=36), nullable=True),
        sa.Column("evidence_kind", sa.String(length=32), nullable=False),
        sa.Column("source_url", sa.Text(), nullable=False),
        sa.Column("title", sa.String(length=255), nullable=True),
        sa.Column("snippet", sa.Text(), nullable=False),
        sa.Column("created_at", sa.DateTime(timezone=True), nullable=False),
        sa.ForeignKeyConstraint(
            ["company_id"],
            ["companies.id"],
            name="fk_web_evidence_company_id",
            ondelete="CASCADE",
        ),
        sa.ForeignKeyConstraint(
            ["search_run_result_id"],
            ["search_run_results.id"],
            name="fk_web_evidence_search_run_result_id",
            ondelete="CASCADE",
        ),
    )
    op.create_index("ix_web_evidence_company_id", "web_evidence", ["company_id"])
    op.create_index(
        "ix_web_evidence_search_run_result_id",
        "web_evidence",
        ["search_run_result_id"],
    )


def downgrade() -> None:
    op.drop_index("ix_web_evidence_search_run_result_id", table_name="web_evidence")
    op.drop_index("ix_web_evidence_company_id", table_name="web_evidence")
    op.drop_table("web_evidence")

    op.drop_index("ix_search_run_results_company_id", table_name="search_run_results")
    op.drop_column("search_run_results", "company_relationship_summary")
    op.drop_column("search_run_results", "company_headquarters")
    op.drop_column("search_run_results", "company_domain")
    op.drop_column("search_run_results", "company_summary")
    op.drop_column("search_run_results", "company_id")

    op.drop_index("ix_company_relationships_to_company_id", table_name="company_relationships")
    op.drop_index("ix_company_relationships_from_company_id", table_name="company_relationships")
    op.drop_table("company_relationships")

    op.drop_index("ix_companies_normalized_name", table_name="companies")
    op.drop_table("companies")
