from __future__ import annotations

from typing import Literal

SearchRunStatus = Literal[
    "pending",
    "queued",
    "running",
    "partial",
    "completed",
    "failed",
    "cancelled",
]
SearchRunSourceStatus = Literal["pending", "running", "completed", "failed", "cancelled"]
ReviewStatus = Literal[
    "unreviewed",
    "saved",
    "shortlisted",
    "ignored",
    "applied",
    "interview",
    "offer",
    "rejected",
    "check_submission",
]
TruthfulnessStatus = Literal["supported", "needs_verification", "unsupported_do_not_claim"]
UserDecision = Literal["pending", "approved", "rejected"]
ResumeEnhancementStatus = Literal["completed", "failed"]
ResumeDraftStatus = Literal["created"]

SEARCH_RUN_STATUSES: set[str] = {
    "pending",
    "queued",
    "running",
    "partial",
    "completed",
    "failed",
    "cancelled",
}
SEARCH_RUN_SOURCE_STATUSES: set[str] = {
    "pending",
    "running",
    "completed",
    "failed",
    "cancelled",
}
REVIEW_STATUSES: set[str] = {
    "unreviewed",
    "saved",
    "shortlisted",
    "ignored",
    "check_submission",
    "applied",
    "interview",
    "offer",
    "rejected",
}
TRUTHFULNESS_STATUSES: set[str] = {
    "supported",
    "needs_verification",
    "unsupported_do_not_claim",
}
USER_DECISIONS: set[str] = {"pending", "approved", "rejected"}
FIT_BANDS: set[str] = {"low", "medium", "high"}
