from __future__ import annotations

from sqlalchemy import inspect


def test_alembic_upgrade_creates_expected_tables(db_session) -> None:
    inspector = inspect(db_session.bind)

    tables = set(inspector.get_table_names())

    assert "search_profiles" in tables
    assert "search_runs" in tables
    assert "search_run_sources" in tables
    assert "search_run_results" in tables


def test_search_profiles_table_has_expected_columns(db_session) -> None:
    inspector = inspect(db_session.bind)

    columns = {column["name"] for column in inspector.get_columns("search_profiles")}

    assert {
        "id",
        "name",
        "target_titles",
        "required_skills",
        "nice_to_have_skills",
        "preferred_locations",
        "remote_preferences",
        "preferred_languages",
        "salary_min",
        "salary_max",
        "blacklisted_companies",
        "whitelisted_companies",
        "created_at",
        "updated_at",
    }.issubset(columns)


def test_search_run_results_table_has_expected_columns(db_session) -> None:
    inspector = inspect(db_session.bind)

    columns = {column["name"] for column in inspector.get_columns("search_run_results")}

    assert {
        "id",
        "search_run_id",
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
        "created_at",
    }.issubset(columns)
