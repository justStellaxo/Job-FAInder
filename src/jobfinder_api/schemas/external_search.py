from __future__ import annotations

from pydantic import BaseModel


class ExternalSearchProviderRead(BaseModel):
    provider_id: str
    name: str
    url: str
    integration_type: str
    note: str

