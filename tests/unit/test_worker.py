from jobfinder_worker.main import run_pipeline_preview


def test_worker_pipeline_preview_reports_expected_counts() -> None:
    result = run_pipeline_preview()

    assert result["input_jobs"] == 2
    assert result["unique_jobs"] == 1
    assert result["duplicate_groups"] == 1
    assert result["scored_jobs"][0]["score"] >= 75.0

