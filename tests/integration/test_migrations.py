from __future__ import annotations

from sqlalchemy import inspect


def test_alembic_upgrade_creates_expected_tables(db_session) -> None:
    inspector = inspect(db_session.bind)

    tables = set(inspector.get_table_names())

    assert "search_profiles" in tables
    assert "job_boards" in tables
    assert "application_attempts" in tables
    assert "search_runs" in tables
    assert "search_run_sources" in tables
    assert "search_run_results" in tables
    assert "search_run_events" in tables
    assert "companies" in tables
    assert "company_relationships" in tables
    assert "web_evidence" in tables
    assert "resumes" in tables
    assert "resume_facts" in tables
    assert "company_locations" in tables
    assert "evidence_claims" in tables
    assert "resume_matches" in tables
    assert "resume_enhancement_runs" in tables


def test_search_profiles_table_has_expected_columns(db_session) -> None:
    inspector = inspect(db_session.bind)

    columns = {column["name"] for column in inspector.get_columns("search_profiles")}

    assert {
        "id",
        "name",
        "target_titles",
        "required_skills",
        "nice_to_have_skills",
        "priority_skills",
        "preferred_locations",
        "remote_preferences",
        "preferred_languages",
        "salary_min",
        "salary_max",
        "blacklisted_companies",
        "whitelisted_companies",
        "active_resume_id",
        "created_at",
        "updated_at",
    }.issubset(columns)


def test_search_run_results_table_has_expected_columns(db_session) -> None:
    inspector = inspect(db_session.bind)

    columns = {column["name"] for column in inspector.get_columns("search_run_results")}

    assert {
        "id",
        "search_run_id",
        "company_id",
        "source_name",
        "external_job_id",
        "canonical_url",
        "company_name",
        "title",
        "location_raw",
        "location_normalized",
        "remote_type",
        "description_text",
        "required_skills",
        "rules_score",
        "final_score",
        "fit_band",
        "matching_skills",
        "missing_skills",
        "reasons",
        "llm_model",
        "llm_task_type",
        "llm_route_name",
        "llm_prompt_version",
        "llm_latency_ms",
        "llm_validation_status",
        "llm_raw_response",
        "fit_explanation_summary",
        "company_summary",
        "company_domain",
        "company_headquarters",
        "company_relationship_summary",
        "review_status",
        "review_notes",
        "created_at",
    }.issubset(columns)


def test_search_runs_table_has_expected_columns(db_session) -> None:
    inspector = inspect(db_session.bind)

    columns = {column["name"] for column in inspector.get_columns("search_runs")}

    assert {
        "id",
        "search_profile_id",
        "resume_id",
        "status",
        "started_at",
        "completed_at",
        "error_message",
        "summary_json",
    }.issubset(columns)


def test_search_run_events_table_has_expected_columns(db_session) -> None:
    inspector = inspect(db_session.bind)

    columns = {column["name"] for column in inspector.get_columns("search_run_events")}

    assert {
        "id",
        "search_run_id",
        "event_type",
        "message",
        "payload_json",
        "created_at",
    }.issubset(columns)


def test_companies_table_has_expected_columns(db_session) -> None:
    inspector = inspect(db_session.bind)

    columns = {column["name"] for column in inspector.get_columns("companies")}

    assert {
        "id",
        "name",
        "normalized_name",
        "website_url",
        "industry",
        "product_domain",
        "headquarters",
        "size_hint",
        "summary",
        "hiring_relevance_notes",
        "created_at",
        "updated_at",
    }.issubset(columns)


def test_company_relationships_table_has_expected_columns(db_session) -> None:
    inspector = inspect(db_session.bind)

    columns = {column["name"] for column in inspector.get_columns("company_relationships")}

    assert {
        "id",
        "from_company_id",
        "to_company_id",
        "relationship_type",
        "confidence",
        "source_url",
        "evidence_text",
        "last_verified_at",
        "created_at",
    }.issubset(columns)


def test_web_evidence_table_has_expected_columns(db_session) -> None:
    inspector = inspect(db_session.bind)

    columns = {column["name"] for column in inspector.get_columns("web_evidence")}

    assert {
        "id",
        "company_id",
        "search_run_result_id",
        "evidence_kind",
        "source_url",
        "title",
        "snippet",
        "created_at",
    }.issubset(columns)


def test_resume_workflow_tables_have_expected_columns(db_session) -> None:
    inspector = inspect(db_session.bind)

    resume_columns = {column["name"] for column in inspector.get_columns("resumes")}
    fact_columns = {column["name"] for column in inspector.get_columns("resume_facts")}
    match_columns = {column["name"] for column in inspector.get_columns("resume_matches")}
    suggestion_columns = {
        column["name"] for column in inspector.get_columns("resume_enhancement_suggestions")
    }

    assert {
        "id",
        "original_filename",
        "content_type",
        "storage_path",
        "checksum_sha256",
        "size_bytes",
        "raw_text",
    }.issubset(resume_columns)
    assert {
        "id",
        "resume_id",
        "resume_parse_id",
        "fact_type",
        "fact_value",
        "normalized_value",
        "source_start",
        "source_end",
        "user_confirmed",
    }.issubset(fact_columns)
    assert {"id", "search_run_result_id", "resume_id", "resume_match_score"}.issubset(
        match_columns,
    )
    assert {
        "id",
        "enhancement_run_id",
        "resume_fact_id",
        "truthfulness_status",
        "user_decision",
    }.issubset(suggestion_columns)


def test_company_location_and_claim_tables_have_expected_columns(db_session) -> None:
    inspector = inspect(db_session.bind)

    location_columns = {column["name"] for column in inspector.get_columns("company_locations")}
    claim_columns = {column["name"] for column in inspector.get_columns("evidence_claims")}

    assert {
        "id",
        "company_id",
        "location_name",
        "location_scope",
        "confidence",
        "evidence_text",
        "source_url",
    }.issubset(location_columns)
    assert {
        "id",
        "company_id",
        "company_location_id",
        "search_run_result_id",
        "web_evidence_id",
        "claim_type",
        "claim_subject",
        "claim_text",
        "confidence",
        "verification_status",
    }.issubset(claim_columns)
