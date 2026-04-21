from __future__ import annotations

import sqlalchemy as sa

from alembic import op

revision = "0001_create_search_profiles_and_runs"
down_revision = None
branch_labels = None
depends_on = None


def upgrade() -> None:
    op.create_table(
        "search_profiles",
        sa.Column("id", sa.String(length=36), primary_key=True, nullable=False),
        sa.Column("name", sa.String(length=120), nullable=False),
        sa.Column("target_titles", sa.JSON(), nullable=False),
        sa.Column("required_skills", sa.JSON(), nullable=False),
        sa.Column("nice_to_have_skills", sa.JSON(), nullable=False),
        sa.Column("preferred_locations", sa.JSON(), nullable=False),
        sa.Column("remote_preferences", sa.JSON(), nullable=False),
        sa.Column("preferred_languages", sa.JSON(), nullable=False),
        sa.Column("salary_min", sa.Integer(), nullable=True),
        sa.Column("salary_max", sa.Integer(), nullable=True),
        sa.Column("blacklisted_companies", sa.JSON(), nullable=False),
        sa.Column("whitelisted_companies", sa.JSON(), nullable=False),
        sa.Column("created_at", sa.DateTime(timezone=True), nullable=False),
        sa.Column("updated_at", sa.DateTime(timezone=True), nullable=False),
        sa.UniqueConstraint("name", name="uq_search_profiles_name"),
    )
    op.create_index("ix_search_profiles_name", "search_profiles", ["name"], unique=False)

    op.create_table(
        "search_runs",
        sa.Column("id", sa.String(length=36), primary_key=True, nullable=False),
        sa.Column("search_profile_id", sa.String(length=36), nullable=False),
        sa.Column("status", sa.String(length=32), nullable=False),
        sa.Column("started_at", sa.DateTime(timezone=True), nullable=False),
        sa.Column("completed_at", sa.DateTime(timezone=True), nullable=True),
        sa.Column("error_message", sa.Text(), nullable=True),
        sa.ForeignKeyConstraint(
            ["search_profile_id"],
            ["search_profiles.id"],
            name="fk_search_runs_search_profile_id",
            ondelete="CASCADE",
        ),
    )

    op.create_table(
        "search_run_sources",
        sa.Column("id", sa.String(length=36), primary_key=True, nullable=False),
        sa.Column("search_run_id", sa.String(length=36), nullable=False),
        sa.Column("source_name", sa.String(length=64), nullable=False),
        sa.Column("status", sa.String(length=32), nullable=False),
        sa.Column("fetched_count", sa.Integer(), nullable=False, server_default="0"),
        sa.Column("error_message", sa.Text(), nullable=True),
        sa.ForeignKeyConstraint(
            ["search_run_id"],
            ["search_runs.id"],
            name="fk_search_run_sources_search_run_id",
            ondelete="CASCADE",
        ),
    )


def downgrade() -> None:
    op.drop_table("search_run_sources")
    op.drop_table("search_runs")
    op.drop_index("ix_search_profiles_name", table_name="search_profiles")
    op.drop_table("search_profiles")
