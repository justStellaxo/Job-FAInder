from __future__ import annotations

from jobfinder_core import deduplicate_postings, score_job
from jobfinder_core.sample_data import build_sample_jobs, build_sample_profile


def run_pipeline_preview() -> dict[str, object]:
    jobs = build_sample_jobs()
    profile = build_sample_profile()
    dedupe_result = deduplicate_postings(jobs)
    scored_jobs = [
        {
            "job_id": job.external_job_id,
            "score": score_job(job, profile).final_score,
        }
        for job in dedupe_result.unique_postings
    ]
    return {
        "input_jobs": len(jobs),
        "unique_jobs": len(dedupe_result.unique_postings),
        "duplicate_groups": len(dedupe_result.duplicate_groups),
        "scored_jobs": scored_jobs,
    }


def main() -> None:
    preview = run_pipeline_preview()
    print(preview)


if __name__ == "__main__":
    main()

