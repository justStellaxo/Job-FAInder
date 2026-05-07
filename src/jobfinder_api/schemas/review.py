from __future__ import annotations

from pydantic import BaseModel, Field, field_validator

from jobfinder_core.statuses import REVIEW_STATUSES


class ReviewDecisionCreate(BaseModel):
    note: str | None = Field(default=None, max_length=2000)


class ReviewDecisionUpdate(ReviewDecisionCreate):
    review_status: str

    @field_validator("review_status")
    @classmethod
    def validate_review_status(cls, value: str) -> str:
        if value not in REVIEW_STATUSES:
            msg = "Invalid review status."
            raise ValueError(msg)
        return value
