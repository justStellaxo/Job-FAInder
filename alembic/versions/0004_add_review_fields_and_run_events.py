from __future__ import annotations

import sqlalchemy as sa

from alembic import op

revision = "0004_add_review_fields_and_run_events"
down_revision = "0003_add_llm_metadata_to_search_run_results"
branch_labels = None
depends_on = None


def upgrade() -> None:
    op.add_column(
        "search_profiles",
        sa.Column("priority_skills", sa.JSON(), nullable=False, server_default="[]"),
    )
    op.add_column(
        "search_runs",
        sa.Column("summary_json", sa.JSON(), nullable=True),
    )
    op.add_column(
        "search_run_results",
        sa.Column("fit_explanation_summary", sa.Text(), nullable=True),
    )
    op.add_column(
        "search_run_results",
        sa.Column(
            "review_status",
            sa.String(length=32),
            nullable=False,
            server_default="unreviewed",
        ),
    )
    op.add_column(
        "search_run_results",
        sa.Column("review_notes", sa.Text(), nullable=True),
    )

    op.create_table(
        "search_run_events",
        sa.Column("id", sa.String(length=36), primary_key=True, nullable=False),
        sa.Column("search_run_id", sa.String(length=36), nullable=False),
        sa.Column("event_type", sa.String(length=64), nullable=False),
        sa.Column("message", sa.Text(), nullable=True),
        sa.Column("payload_json", sa.JSON(), nullable=True),
        sa.Column("created_at", sa.DateTime(timezone=True), nullable=False),
        sa.ForeignKeyConstraint(
            ["search_run_id"],
            ["search_runs.id"],
            name="fk_search_run_events_search_run_id",
            ondelete="CASCADE",
        ),
    )
    op.create_index("ix_search_run_events_search_run_id", "search_run_events", ["search_run_id"])


def downgrade() -> None:
    op.drop_index("ix_search_run_events_search_run_id", table_name="search_run_events")
    op.drop_table("search_run_events")
    op.drop_column("search_run_results", "review_notes")
    op.drop_column("search_run_results", "review_status")
    op.drop_column("search_run_results", "fit_explanation_summary")
    op.drop_column("search_runs", "summary_json")
    op.drop_column("search_profiles", "priority_skills")
