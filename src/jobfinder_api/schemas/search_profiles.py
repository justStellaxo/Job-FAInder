from __future__ import annotations

from datetime import datetime

from pydantic import BaseModel, ConfigDict, Field, model_validator


class SearchProfileBase(BaseModel):
    name: str = Field(min_length=1, max_length=120)
    target_titles: list[str] = Field(default_factory=list)
    required_skills: list[str] = Field(default_factory=list)
    nice_to_have_skills: list[str] = Field(default_factory=list)
    priority_skills: list[str] = Field(default_factory=list)
    preferred_locations: list[str] = Field(default_factory=list)
    remote_preferences: list[str] = Field(default_factory=list)
    preferred_languages: list[str] = Field(default_factory=list)
    salary_min: int | None = Field(default=None, ge=0)
    salary_max: int | None = Field(default=None, ge=0)
    blacklisted_companies: list[str] = Field(default_factory=list)
    whitelisted_companies: list[str] = Field(default_factory=list)
    active_resume_id: str | None = None

    @model_validator(mode="after")
    def validate_salary_range(self) -> SearchProfileBase:
        if (
            self.salary_min is not None
            and self.salary_max is not None
            and self.salary_min > self.salary_max
        ):
            msg = "salary_min must be less than or equal to salary_max"
            raise ValueError(msg)
        return self


class SearchProfileCreate(SearchProfileBase):
    pass


class SearchProfileUpdate(BaseModel):
    name: str | None = Field(default=None, min_length=1, max_length=120)
    target_titles: list[str] | None = None
    required_skills: list[str] | None = None
    nice_to_have_skills: list[str] | None = None
    priority_skills: list[str] | None = None
    preferred_locations: list[str] | None = None
    remote_preferences: list[str] | None = None
    preferred_languages: list[str] | None = None
    salary_min: int | None = Field(default=None, ge=0)
    salary_max: int | None = Field(default=None, ge=0)
    blacklisted_companies: list[str] | None = None
    whitelisted_companies: list[str] | None = None
    active_resume_id: str | None = None

    @model_validator(mode="after")
    def validate_salary_range(self) -> SearchProfileUpdate:
        if (
            self.salary_min is not None
            and self.salary_max is not None
            and self.salary_min > self.salary_max
        ):
            msg = "salary_min must be less than or equal to salary_max"
            raise ValueError(msg)
        return self


class SearchProfileRead(SearchProfileBase):
    model_config = ConfigDict(from_attributes=True)

    id: str
    created_at: datetime
    updated_at: datetime
