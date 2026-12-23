"""Reserve an application before opening the employer form."""

import sqlalchemy as sa

from alembic import op

revision = "0008_application_attempts"
down_revision = "0007_workspace"
branch_labels = None
depends_on = None


def upgrade():
    op.create_table(
        "application_attempts",
        sa.Column("target", sa.String(320), primary_key=True),
        sa.Column("profile_id", sa.String(36), nullable=False),
        sa.Column("created_at", sa.DateTime(timezone=True), nullable=False),
    )


def downgrade():
    op.drop_table("application_attempts")
