from __future__ import annotations

import sqlalchemy as sa

from alembic import op

revision = "0006_add_resume_and_evidence_workflow"
down_revision = "0005_add_company_intelligence_tables"
branch_labels = None
depends_on = None


def upgrade() -> None:
    op.create_table(
        "resumes",
        sa.Column("id", sa.String(length=36), primary_key=True, nullable=False),
        sa.Column("original_filename", sa.String(length=255), nullable=False),
        sa.Column("content_type", sa.String(length=120), nullable=False),
        sa.Column("storage_path", sa.Text(), nullable=False),
        sa.Column("checksum_sha256", sa.String(length=64), nullable=False),
        sa.Column("size_bytes", sa.Integer(), nullable=False),
        sa.Column("raw_text", sa.Text(), nullable=True),
        sa.Column("created_at", sa.DateTime(timezone=True), nullable=False),
        sa.Column("updated_at", sa.DateTime(timezone=True), nullable=False),
    )
    op.create_index("ix_resumes_checksum_sha256", "resumes", ["checksum_sha256"])

    with op.batch_alter_table("search_profiles") as batch_op:
        batch_op.add_column(sa.Column("active_resume_id", sa.String(length=36), nullable=True))
        batch_op.create_index("ix_search_profiles_active_resume_id", ["active_resume_id"])
        batch_op.create_foreign_key(
            "fk_search_profiles_active_resume_id",
            "resumes",
            ["active_resume_id"],
            ["id"],
            ondelete="SET NULL",
        )

    with op.batch_alter_table("search_runs") as batch_op:
        batch_op.add_column(sa.Column("resume_id", sa.String(length=36), nullable=True))
        batch_op.create_index("ix_search_runs_resume_id", ["resume_id"])
        batch_op.create_foreign_key(
            "fk_search_runs_resume_id",
            "resumes",
            ["resume_id"],
            ["id"],
            ondelete="SET NULL",
        )

    op.create_table(
        "profile_resumes",
        sa.Column("id", sa.String(length=36), primary_key=True, nullable=False),
        sa.Column("search_profile_id", sa.String(length=36), nullable=False),
        sa.Column("resume_id", sa.String(length=36), nullable=False),
        sa.Column("is_active", sa.Boolean(), nullable=False),
        sa.Column("created_at", sa.DateTime(timezone=True), nullable=False),
        sa.ForeignKeyConstraint(
            ["search_profile_id"],
            ["search_profiles.id"],
            name="fk_profile_resumes_search_profile_id",
            ondelete="CASCADE",
        ),
        sa.ForeignKeyConstraint(
            ["resume_id"],
            ["resumes.id"],
            name="fk_profile_resumes_resume_id",
            ondelete="CASCADE",
        ),
        sa.UniqueConstraint(
            "search_profile_id",
            "resume_id",
            name="uq_profile_resumes_profile_resume",
        ),
    )
    op.create_index(
        "ix_profile_resumes_search_profile_id",
        "profile_resumes",
        ["search_profile_id"],
    )
    op.create_index("ix_profile_resumes_resume_id", "profile_resumes", ["resume_id"])

    op.create_table(
        "resume_versions",
        sa.Column("id", sa.String(length=36), primary_key=True, nullable=False),
        sa.Column("resume_id", sa.String(length=36), nullable=False),
        sa.Column("version_label", sa.String(length=120), nullable=False),
        sa.Column("storage_path", sa.Text(), nullable=False),
        sa.Column("checksum_sha256", sa.String(length=64), nullable=False),
        sa.Column("created_at", sa.DateTime(timezone=True), nullable=False),
        sa.ForeignKeyConstraint(
            ["resume_id"],
            ["resumes.id"],
            name="fk_resume_versions_resume_id",
            ondelete="CASCADE",
        ),
    )
    op.create_index("ix_resume_versions_resume_id", "resume_versions", ["resume_id"])

    op.create_table(
        "resume_parses",
        sa.Column("id", sa.String(length=36), primary_key=True, nullable=False),
        sa.Column("resume_id", sa.String(length=36), nullable=False),
        sa.Column("parser_version", sa.String(length=64), nullable=False),
        sa.Column("raw_text", sa.Text(), nullable=False),
        sa.Column("structured_json", sa.JSON(), nullable=True),
        sa.Column("created_at", sa.DateTime(timezone=True), nullable=False),
        sa.ForeignKeyConstraint(
            ["resume_id"],
            ["resumes.id"],
            name="fk_resume_parses_resume_id",
            ondelete="CASCADE",
        ),
    )
    op.create_index("ix_resume_parses_resume_id", "resume_parses", ["resume_id"])

    op.create_table(
        "resume_facts",
        sa.Column("id", sa.String(length=36), primary_key=True, nullable=False),
        sa.Column("resume_id", sa.String(length=36), nullable=False),
        sa.Column("resume_parse_id", sa.String(length=36), nullable=True),
        sa.Column("fact_type", sa.String(length=64), nullable=False),
        sa.Column("fact_value", sa.Text(), nullable=False),
        sa.Column("normalized_value", sa.String(length=255), nullable=False),
        sa.Column("source_text", sa.Text(), nullable=True),
        sa.Column("source_start", sa.Integer(), nullable=True),
        sa.Column("source_end", sa.Integer(), nullable=True),
        sa.Column("confidence", sa.Float(), nullable=False),
        sa.Column("user_confirmed", sa.Boolean(), nullable=False),
        sa.Column("created_at", sa.DateTime(timezone=True), nullable=False),
        sa.ForeignKeyConstraint(
            ["resume_id"],
            ["resumes.id"],
            name="fk_resume_facts_resume_id",
            ondelete="CASCADE",
        ),
        sa.ForeignKeyConstraint(
            ["resume_parse_id"],
            ["resume_parses.id"],
            name="fk_resume_facts_resume_parse_id",
            ondelete="SET NULL",
        ),
    )
    op.create_index("ix_resume_facts_resume_id", "resume_facts", ["resume_id"])
    op.create_index("ix_resume_facts_resume_parse_id", "resume_facts", ["resume_parse_id"])
    op.create_index("ix_resume_facts_normalized_value", "resume_facts", ["normalized_value"])

    op.create_table(
        "company_locations",
        sa.Column("id", sa.String(length=36), primary_key=True, nullable=False),
        sa.Column("company_id", sa.String(length=36), nullable=False),
        sa.Column("location_name", sa.String(length=255), nullable=False),
        sa.Column("location_scope", sa.String(length=64), nullable=False),
        sa.Column("city", sa.String(length=120), nullable=True),
        sa.Column("region", sa.String(length=120), nullable=True),
        sa.Column("country", sa.String(length=120), nullable=True),
        sa.Column("confidence", sa.Float(), nullable=False),
        sa.Column("evidence_text", sa.Text(), nullable=True),
        sa.Column("source_url", sa.Text(), nullable=True),
        sa.Column("created_at", sa.DateTime(timezone=True), nullable=False),
        sa.ForeignKeyConstraint(
            ["company_id"],
            ["companies.id"],
            name="fk_company_locations_company_id",
            ondelete="CASCADE",
        ),
        sa.UniqueConstraint(
            "company_id",
            "location_name",
            "location_scope",
            name="uq_company_locations_scope",
        ),
    )
    op.create_index("ix_company_locations_company_id", "company_locations", ["company_id"])

    op.create_table(
        "evidence_claims",
        sa.Column("id", sa.String(length=36), primary_key=True, nullable=False),
        sa.Column("company_id", sa.String(length=36), nullable=True),
        sa.Column("company_location_id", sa.String(length=36), nullable=True),
        sa.Column("search_run_result_id", sa.String(length=36), nullable=True),
        sa.Column("web_evidence_id", sa.String(length=36), nullable=True),
        sa.Column("claim_type", sa.String(length=64), nullable=False),
        sa.Column("claim_subject", sa.String(length=255), nullable=False),
        sa.Column("claim_text", sa.Text(), nullable=False),
        sa.Column("location_scope", sa.String(length=64), nullable=True),
        sa.Column("confidence", sa.Float(), nullable=False),
        sa.Column("verification_status", sa.String(length=32), nullable=False),
        sa.Column("created_at", sa.DateTime(timezone=True), nullable=False),
        sa.ForeignKeyConstraint(
            ["company_id"],
            ["companies.id"],
            name="fk_evidence_claims_company_id",
            ondelete="CASCADE",
        ),
        sa.ForeignKeyConstraint(
            ["company_location_id"],
            ["company_locations.id"],
            name="fk_evidence_claims_company_location_id",
            ondelete="SET NULL",
        ),
        sa.ForeignKeyConstraint(
            ["search_run_result_id"],
            ["search_run_results.id"],
            name="fk_evidence_claims_search_run_result_id",
            ondelete="CASCADE",
        ),
        sa.ForeignKeyConstraint(
            ["web_evidence_id"],
            ["web_evidence.id"],
            name="fk_evidence_claims_web_evidence_id",
            ondelete="SET NULL",
        ),
    )
    op.create_index("ix_evidence_claims_company_id", "evidence_claims", ["company_id"])
    op.create_index(
        "ix_evidence_claims_company_location_id",
        "evidence_claims",
        ["company_location_id"],
    )
    op.create_index(
        "ix_evidence_claims_search_run_result_id",
        "evidence_claims",
        ["search_run_result_id"],
    )
    op.create_index("ix_evidence_claims_web_evidence_id", "evidence_claims", ["web_evidence_id"])

    op.create_table(
        "resume_matches",
        sa.Column("id", sa.String(length=36), primary_key=True, nullable=False),
        sa.Column("search_run_result_id", sa.String(length=36), nullable=False),
        sa.Column("resume_id", sa.String(length=36), nullable=True),
        sa.Column("resume_match_score", sa.Float(), nullable=False),
        sa.Column("summary", sa.Text(), nullable=True),
        sa.Column("created_at", sa.DateTime(timezone=True), nullable=False),
        sa.ForeignKeyConstraint(
            ["search_run_result_id"],
            ["search_run_results.id"],
            name="fk_resume_matches_search_run_result_id",
            ondelete="CASCADE",
        ),
        sa.ForeignKeyConstraint(
            ["resume_id"],
            ["resumes.id"],
            name="fk_resume_matches_resume_id",
            ondelete="SET NULL",
        ),
    )
    op.create_index(
        "ix_resume_matches_search_run_result_id",
        "resume_matches",
        ["search_run_result_id"],
        unique=True,
    )
    op.create_index("ix_resume_matches_resume_id", "resume_matches", ["resume_id"])

    op.create_table(
        "resume_requirement_matches",
        sa.Column("id", sa.String(length=36), primary_key=True, nullable=False),
        sa.Column("resume_match_id", sa.String(length=36), nullable=False),
        sa.Column("resume_fact_id", sa.String(length=36), nullable=True),
        sa.Column("requirement_type", sa.String(length=64), nullable=False),
        sa.Column("requirement_text", sa.Text(), nullable=False),
        sa.Column("match_status", sa.String(length=32), nullable=False),
        sa.Column("evidence_text", sa.Text(), nullable=True),
        sa.Column("confidence", sa.Float(), nullable=False),
        sa.ForeignKeyConstraint(
            ["resume_match_id"],
            ["resume_matches.id"],
            name="fk_resume_requirement_matches_resume_match_id",
            ondelete="CASCADE",
        ),
        sa.ForeignKeyConstraint(
            ["resume_fact_id"],
            ["resume_facts.id"],
            name="fk_resume_requirement_matches_resume_fact_id",
            ondelete="SET NULL",
        ),
    )
    op.create_index(
        "ix_resume_requirement_matches_resume_match_id",
        "resume_requirement_matches",
        ["resume_match_id"],
    )
    op.create_index(
        "ix_resume_requirement_matches_resume_fact_id",
        "resume_requirement_matches",
        ["resume_fact_id"],
    )

    op.create_table(
        "resume_enhancement_runs",
        sa.Column("id", sa.String(length=36), primary_key=True, nullable=False),
        sa.Column("search_run_result_id", sa.String(length=36), nullable=False),
        sa.Column("resume_id", sa.String(length=36), nullable=True),
        sa.Column("status", sa.String(length=32), nullable=False),
        sa.Column("summary", sa.Text(), nullable=True),
        sa.Column("created_at", sa.DateTime(timezone=True), nullable=False),
        sa.ForeignKeyConstraint(
            ["search_run_result_id"],
            ["search_run_results.id"],
            name="fk_resume_enhancement_runs_search_run_result_id",
            ondelete="CASCADE",
        ),
        sa.ForeignKeyConstraint(
            ["resume_id"],
            ["resumes.id"],
            name="fk_resume_enhancement_runs_resume_id",
            ondelete="SET NULL",
        ),
    )
    op.create_index(
        "ix_resume_enhancement_runs_search_run_result_id",
        "resume_enhancement_runs",
        ["search_run_result_id"],
    )
    op.create_index(
        "ix_resume_enhancement_runs_resume_id",
        "resume_enhancement_runs",
        ["resume_id"],
    )

    op.create_table(
        "resume_enhancement_suggestions",
        sa.Column("id", sa.String(length=36), primary_key=True, nullable=False),
        sa.Column("enhancement_run_id", sa.String(length=36), nullable=False),
        sa.Column("resume_fact_id", sa.String(length=36), nullable=True),
        sa.Column("requirement_text", sa.Text(), nullable=False),
        sa.Column("original_resume_text", sa.Text(), nullable=True),
        sa.Column("suggested_text", sa.Text(), nullable=False),
        sa.Column("reason", sa.Text(), nullable=False),
        sa.Column("confidence", sa.Float(), nullable=False),
        sa.Column("truthfulness_status", sa.String(length=32), nullable=False),
        sa.Column("user_decision", sa.String(length=32), nullable=False),
        sa.Column("created_at", sa.DateTime(timezone=True), nullable=False),
        sa.ForeignKeyConstraint(
            ["enhancement_run_id"],
            ["resume_enhancement_runs.id"],
            name="fk_resume_enhancement_suggestions_enhancement_run_id",
            ondelete="CASCADE",
        ),
        sa.ForeignKeyConstraint(
            ["resume_fact_id"],
            ["resume_facts.id"],
            name="fk_resume_enhancement_suggestions_resume_fact_id",
            ondelete="SET NULL",
        ),
    )
    op.create_index(
        "ix_resume_enhancement_suggestions_enhancement_run_id",
        "resume_enhancement_suggestions",
        ["enhancement_run_id"],
    )
    op.create_index(
        "ix_resume_enhancement_suggestions_resume_fact_id",
        "resume_enhancement_suggestions",
        ["resume_fact_id"],
    )

    op.create_table(
        "resume_drafts",
        sa.Column("id", sa.String(length=36), primary_key=True, nullable=False),
        sa.Column("enhancement_run_id", sa.String(length=36), nullable=False),
        sa.Column("status", sa.String(length=32), nullable=False),
        sa.Column("created_at", sa.DateTime(timezone=True), nullable=False),
        sa.ForeignKeyConstraint(
            ["enhancement_run_id"],
            ["resume_enhancement_runs.id"],
            name="fk_resume_drafts_enhancement_run_id",
            ondelete="CASCADE",
        ),
    )
    op.create_index("ix_resume_drafts_enhancement_run_id", "resume_drafts", ["enhancement_run_id"])

    op.create_table(
        "resume_draft_sections",
        sa.Column("id", sa.String(length=36), primary_key=True, nullable=False),
        sa.Column("resume_draft_id", sa.String(length=36), nullable=False),
        sa.Column("section_name", sa.String(length=120), nullable=False),
        sa.Column("section_text", sa.Text(), nullable=False),
        sa.Column("created_at", sa.DateTime(timezone=True), nullable=False),
        sa.ForeignKeyConstraint(
            ["resume_draft_id"],
            ["resume_drafts.id"],
            name="fk_resume_draft_sections_resume_draft_id",
            ondelete="CASCADE",
        ),
    )
    op.create_index(
        "ix_resume_draft_sections_resume_draft_id",
        "resume_draft_sections",
        ["resume_draft_id"],
    )


def downgrade() -> None:
    op.drop_index("ix_resume_draft_sections_resume_draft_id", table_name="resume_draft_sections")
    op.drop_table("resume_draft_sections")
    op.drop_index("ix_resume_drafts_enhancement_run_id", table_name="resume_drafts")
    op.drop_table("resume_drafts")
    op.drop_index(
        "ix_resume_enhancement_suggestions_resume_fact_id",
        table_name="resume_enhancement_suggestions",
    )
    op.drop_index(
        "ix_resume_enhancement_suggestions_enhancement_run_id",
        table_name="resume_enhancement_suggestions",
    )
    op.drop_table("resume_enhancement_suggestions")
    op.drop_index("ix_resume_enhancement_runs_resume_id", table_name="resume_enhancement_runs")
    op.drop_index(
        "ix_resume_enhancement_runs_search_run_result_id",
        table_name="resume_enhancement_runs",
    )
    op.drop_table("resume_enhancement_runs")
    op.drop_index(
        "ix_resume_requirement_matches_resume_fact_id",
        table_name="resume_requirement_matches",
    )
    op.drop_index(
        "ix_resume_requirement_matches_resume_match_id",
        table_name="resume_requirement_matches",
    )
    op.drop_table("resume_requirement_matches")
    op.drop_index("ix_resume_matches_resume_id", table_name="resume_matches")
    op.drop_index("ix_resume_matches_search_run_result_id", table_name="resume_matches")
    op.drop_table("resume_matches")
    op.drop_index("ix_evidence_claims_web_evidence_id", table_name="evidence_claims")
    op.drop_index("ix_evidence_claims_search_run_result_id", table_name="evidence_claims")
    op.drop_index("ix_evidence_claims_company_location_id", table_name="evidence_claims")
    op.drop_index("ix_evidence_claims_company_id", table_name="evidence_claims")
    op.drop_table("evidence_claims")
    op.drop_index("ix_company_locations_company_id", table_name="company_locations")
    op.drop_table("company_locations")
    op.drop_index("ix_resume_facts_normalized_value", table_name="resume_facts")
    op.drop_index("ix_resume_facts_resume_parse_id", table_name="resume_facts")
    op.drop_index("ix_resume_facts_resume_id", table_name="resume_facts")
    op.drop_table("resume_facts")
    op.drop_index("ix_resume_parses_resume_id", table_name="resume_parses")
    op.drop_table("resume_parses")
    op.drop_index("ix_resume_versions_resume_id", table_name="resume_versions")
    op.drop_table("resume_versions")
    op.drop_index("ix_profile_resumes_resume_id", table_name="profile_resumes")
    op.drop_index("ix_profile_resumes_search_profile_id", table_name="profile_resumes")
    op.drop_table("profile_resumes")
    with op.batch_alter_table("search_runs") as batch_op:
        batch_op.drop_constraint("fk_search_runs_resume_id", type_="foreignkey")
        batch_op.drop_index("ix_search_runs_resume_id")
        batch_op.drop_column("resume_id")
    with op.batch_alter_table("search_profiles") as batch_op:
        batch_op.drop_constraint("fk_search_profiles_active_resume_id", type_="foreignkey")
        batch_op.drop_index("ix_search_profiles_active_resume_id")
        batch_op.drop_column("active_resume_id")
    op.drop_index("ix_resumes_checksum_sha256", table_name="resumes")
    op.drop_table("resumes")
