"""Persistent public boards and lookup index for repeat searches."""

import sqlalchemy as sa

from alembic import op

revision = "0007_workspace"
down_revision = "0006_add_resume_and_evidence_workflow"
branch_labels = None
depends_on = None


def upgrade():
    op.create_table(
        "job_boards",
        sa.Column("name", sa.String(64), primary_key=True),
        sa.Column("last_success", sa.DateTime(timezone=True), nullable=False),
        sa.Column("count", sa.Integer(), nullable=False),
    )
    op.create_index("ix_posting_identity", "search_run_results", ["source_name", "external_job_id"])


def downgrade():
    op.drop_index("ix_posting_identity", table_name="search_run_results")
    op.drop_table("job_boards")
