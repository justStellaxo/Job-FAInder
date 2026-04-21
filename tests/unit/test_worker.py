import pytest

from jobfinder_api.schemas.search_profiles import SearchProfileCreate
from jobfinder_api.schemas.search_runs import SearchRunCreate
from jobfinder_api.services.search_profiles import create_search_profile
from jobfinder_api.services.search_runs import create_search_run, get_search_run
from jobfinder_worker.main import run_pipeline_preview, run_search_run


def test_worker_pipeline_preview_reports_expected_counts() -> None:
    result = run_pipeline_preview()

    assert result["input_jobs"] == 2
    assert result["unique_jobs"] == 1
    assert result["duplicate_groups"] == 1
    assert result["scored_jobs"][0]["score"] >= 75.0


def test_run_search_run_updates_persisted_statuses(db_session) -> None:
    profile = create_search_profile(
        db_session,
        SearchProfileCreate(
            name="Worker Run",
            target_titles=["Python Backend Developer"],
            required_skills=["python"],
        ),
    )
    search_run = create_search_run(
        db_session,
        SearchRunCreate(
            search_profile_id=profile.id,
            source_names=["greenhouse", "lever", "company-careers"],
        ),
    )

    result = run_search_run(search_run.id, session=db_session)

    assert result["status"] == "completed"
    assert result["input_jobs"] == 2
    assert result["unique_jobs"] == 1

    updated_run = get_search_run(db_session, search_run.id)
    assert updated_run is not None
    assert updated_run.status == "completed"
    assert updated_run.completed_at is not None
    source_counts = {source.source_name: source.fetched_count for source in updated_run.sources}
    assert source_counts == {
        "greenhouse": 1,
        "lever": 1,
        "company-careers": 0,
    }


def test_run_search_run_rejects_completed_runs(db_session) -> None:
    profile = create_search_profile(
        db_session,
        SearchProfileCreate(
            name="Worker Run Repeat",
            target_titles=["Python Backend Developer"],
            required_skills=["python"],
        ),
    )
    search_run = create_search_run(
        db_session,
        SearchRunCreate(
            search_profile_id=profile.id,
            source_names=["greenhouse"],
        ),
    )

    run_search_run(search_run.id, session=db_session)

    with pytest.raises(ValueError, match="not executable"):
        run_search_run(search_run.id, session=db_session)
