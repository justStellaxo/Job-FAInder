from __future__ import annotations

from sqlalchemy import inspect


def test_alembic_upgrade_creates_expected_tables(db_session) -> None:
    inspector = inspect(db_session.bind)

    tables = set(inspector.get_table_names())

    assert "search_profiles" in tables
    assert "search_runs" in tables
    assert "search_run_sources" in tables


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
