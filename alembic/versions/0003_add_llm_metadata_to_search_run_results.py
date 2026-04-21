from __future__ import annotations

import sqlalchemy as sa

from alembic import op

revision = "0003_add_llm_metadata_to_search_run_results"
down_revision = "0002_add_search_run_results_and_indexes"
branch_labels = None
depends_on = None


def upgrade() -> None:
    op.add_column(
        "search_run_results",
        sa.Column("llm_model", sa.String(length=255), nullable=True),
    )
    op.add_column(
        "search_run_results",
        sa.Column("llm_task_type", sa.String(length=64), nullable=True),
    )
    op.add_column(
        "search_run_results",
        sa.Column("llm_route_name", sa.String(length=32), nullable=True),
    )
    op.add_column(
        "search_run_results",
        sa.Column("llm_prompt_version", sa.String(length=64), nullable=True),
    )
    op.add_column(
        "search_run_results",
        sa.Column("llm_latency_ms", sa.Float(), nullable=True),
    )
    op.add_column(
        "search_run_results",
        sa.Column("llm_validation_status", sa.String(length=32), nullable=True),
    )
    op.add_column(
        "search_run_results",
        sa.Column("llm_raw_response", sa.JSON(), nullable=True),
    )


def downgrade() -> None:
    op.drop_column("search_run_results", "llm_raw_response")
    op.drop_column("search_run_results", "llm_validation_status")
    op.drop_column("search_run_results", "llm_latency_ms")
    op.drop_column("search_run_results", "llm_prompt_version")
    op.drop_column("search_run_results", "llm_route_name")
    op.drop_column("search_run_results", "llm_task_type")
    op.drop_column("search_run_results", "llm_model")
