import pytest
from pydantic import SecretStr, ValidationError

from jobfinder_api.config import Settings, settings
from jobfinder_worker.openai_agent import OpenAIGateway, ProviderError

pytestmark = pytest.mark.anyio


async def test_session_settings_hide_credentials(client, monkeypatch):
    monkeypatch.setattr(settings, "openai_model", "before")
    options = {"enabled": True, "model": "another-model", "job_limit": 7}
    response = await client.put(
        "/api/v1/ai/settings", json=options, headers={"X-Jobfinder-Api-Key": "private-value"}
    )
    assert response.status_code == 200
    assert response.json()["key_configured"]
    assert settings.api_key().get_secret_value() == "private-value"
    assert settings.openai_model == "another-model"
    assert settings.ai_job_limit == 7
    for url in ["/health", "/api/v1/ai/settings", "/openapi.json"]:
        assert "private-value" not in (await client.get(url)).text
    assert "private-value" not in response.text
    invalid = await client.put("/api/v1/ai/settings", json={**options, "job_limit": 101})
    assert invalid.status_code == 422
    assert settings.ai_job_limit == 7


async def test_key_is_bound_to_openai_endpoint(monkeypatch):
    monkeypatch.setattr(settings, "openai_base_url", "https://other.example/v1")
    monkeypatch.setattr(settings, "custom_api_key", SecretStr(""))
    assert not settings.api_key()
    with pytest.raises(ValidationError):
        Settings(openai_base_url="http://example.com/v1")


async def test_connection_errors_and_cross_origin(client, monkeypatch):
    assert (await client.post("/api/v1/ai/test")).status_code == 409
    monkeypatch.setattr(settings, "ai_enabled", True)
    monkeypatch.setattr(settings, "openai_api_key", SecretStr(""))
    assert (await client.post("/api/v1/ai/test")).status_code == 409
    monkeypatch.setattr(settings, "openai_api_key", SecretStr("test"))

    def fail(*args):
        raise ProviderError("OpenAI request failed (HTTP 401).")

    monkeypatch.setattr(OpenAIGateway, "generate", fail)
    assert (await client.post("/api/v1/ai/test")).status_code == 502
    request = await client.post("/api/v1/ai/test", headers={"origin": "https://other.example"})
    assert request.status_code == 403
