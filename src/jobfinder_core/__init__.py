from jobfinder_core.dedupe import DedupeResult, deduplicate_postings
from jobfinder_core.models import CandidateProfile, JobPosting, JobScore
from jobfinder_core.scoring import score_job

__all__ = [
    "CandidateProfile",
    "DedupeResult",
    "JobPosting",
    "JobScore",
    "deduplicate_postings",
    "score_job",
]

