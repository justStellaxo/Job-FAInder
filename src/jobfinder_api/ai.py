"""AI controls for a single local server. Overrides expire on server restart."""

from fastapi import APIRouter, HTTPException, Request
from pydantic import BaseModel, ConfigDict, Field, SecretStr

from jobfinder_api.config import OPENAI_URL, settings
from jobfinder_worker.openai_agent import ProviderError, build_default_openai_gateway

router = APIRouter(prefix="/api/v1/ai", tags=["AI"])


class AIOptions(BaseModel):
    model_config = ConfigDict(extra="forbid")
    enabled: bool
    model: str = Field(pattern=r"^[\w./:-]{1,128}$")
    job_limit: int = Field(ge=0, le=100)


class AIStatus(AIOptions):
    base_url: str
    key_configured: bool


@router.get("/settings")
def ai_status() -> AIStatus:
    return AIStatus(
        enabled=settings.ai_enabled,
        model=settings.openai_model,
        job_limit=settings.ai_job_limit,
        base_url=settings.openai_base_url,
        key_configured=bool(settings.api_key()),
    )


@router.put("/settings")
def update_settings(options: AIOptions, request: Request) -> AIStatus:
    # Keep credentials out of URLs, JSON validation errors and response models.
    key = request.headers.get("x-jobfinder-api-key", "").strip()
    if key:
        if not key.isascii() or not key.isprintable() or " " in key or len(key) > 4096:
            raise HTTPException(400, "Invalid key format.")
        if settings.openai_base_url == OPENAI_URL:
            settings.openai_api_key = SecretStr(key)
        else:
            settings.custom_api_key = SecretStr(key)
    settings.openai_model = options.model
    settings.ai_job_limit = options.job_limit
    settings.ai_enabled = options.enabled
    return ai_status()


@router.post("/test")
def test_connection() -> dict[str, str]:
    if not settings.ai_available:
        raise HTTPException(409, "Enable AI and configure an API key first.")
    try:
        build_default_openai_gateway().generate("probe", "Reply with OK.")
    except ProviderError as exc:
        raise HTTPException(502, str(exc)) from None
    return {"status": "ok"}
