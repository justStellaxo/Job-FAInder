from __future__ import annotations

import sqlalchemy as sa

from alembic import op

revision = "0002_add_search_run_results_and_indexes"
down_revision = "0001_create_search_profiles_and_runs"
branch_labels = None
depends_on = None


def upgrade() -> None:
    op.create_index("ix_search_runs_search_profile_id", "search_runs", ["search_profile_id"])
    op.create_index("ix_search_run_sources_search_run_id", "search_run_sources", ["search_run_id"])

    op.create_table(
        "search_run_results",
        sa.Column("id", sa.String(length=36), primary_key=True, nullable=False),
        sa.Column("search_run_id", sa.String(length=36), nullable=False),
        sa.Column("source_name", sa.String(length=64), nullable=False),
        sa.Column("external_job_id", sa.String(length=255), nullable=False),
        sa.Column("canonical_url", sa.Text(), nullable=False),
        sa.Column("company_name", sa.String(length=255), nullable=False),
        sa.Column("title", sa.String(length=255), nullable=False),
        sa.Column("location_raw", sa.String(length=255), nullable=False),
        sa.Column("location_normalized", sa.String(length=255), nullable=True),
        sa.Column("remote_type", sa.String(length=32), nullable=False),
        sa.Column("description_text", sa.Text(), nullable=False),
        sa.Column("required_skills", sa.JSON(), nullable=False),
        sa.Column("rules_score", sa.Float(), nullable=False),
        sa.Column("final_score", sa.Float(), nullable=False),
        sa.Column("fit_band", sa.String(length=16), nullable=False),
        sa.Column("matching_skills", sa.JSON(), nullable=False),
        sa.Column("missing_skills", sa.JSON(), nullable=False),
        sa.Column("reasons", sa.JSON(), nullable=False),
        sa.Column("created_at", sa.DateTime(timezone=True), nullable=False),
        sa.ForeignKeyConstraint(
            ["search_run_id"],
            ["search_runs.id"],
            name="fk_search_run_results_search_run_id",
            ondelete="CASCADE",
        ),
    )
    op.create_index("ix_search_run_results_search_run_id", "search_run_results", ["search_run_id"])


def downgrade() -> None:
    op.drop_index("ix_search_run_results_search_run_id", table_name="search_run_results")
    op.drop_table("search_run_results")
    op.drop_index("ix_search_run_sources_search_run_id", table_name="search_run_sources")
    op.drop_index("ix_search_runs_search_profile_id", table_name="search_runs")
