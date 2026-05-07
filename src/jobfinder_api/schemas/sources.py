from __future__ import annotations

from pydantic import BaseModel


class SourceRead(BaseModel):
    source_name: str
    connector_kind: str
    live: bool
    rate_limit_per_minute: int | None
    robots_policy: str
    terms_policy: str
    status: str
    description: str

