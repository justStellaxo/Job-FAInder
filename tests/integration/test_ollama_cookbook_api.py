"""Tests for Ollama cookbook API endpoints."""

from __future__ import annotations

from unittest.mock import MagicMock, patch

import pytest
from fastapi.testclient import TestClient

from jobfinder_api.app import create_app
from jobfinder_worker.ollama_cookbook import CookbookError
from jobfinder_worker.ollama_runtime import OllamaRuntimeError


@pytest.fixture
def client() -> TestClient:
    app = create_app()
    return TestClient(app)


class TestRecipeEndpoints:
    def test_list_recipes_returns_all(self, client: TestClient) -> None:
        response = client.get("/api/v1/ollama/recipes")
        assert response.status_code == 200
        data = response.json()
        assert len(data) == 5
        ids = [r["recipe_id"] for r in data]
        assert "job-extractor" in ids
        assert "company-researcher" in ids
        assert "resume-parser" in ids
        assert "resume-enhancer" in ids
        assert "fit-explainer" in ids

    def test_get_recipe_detail(self, client: TestClient) -> None:
        response = client.get("/api/v1/ollama/recipes/job-extractor")
        assert response.status_code == 200
        data = response.json()
        assert data["recipe_id"] == "job-extractor"
        assert "FROM" in data["modelfile"]
        assert data["temperature"] == 0.1

    def test_get_recipe_not_found(self, client: TestClient) -> None:
        response = client.get("/api/v1/ollama/recipes/nonexistent")
        assert response.status_code == 404


class TestModelEndpoints:
    def test_list_models_offline(self, client: TestClient) -> None:
        with patch(
            "jobfinder_worker.ollama_runtime.OllamaRuntimeHttpClient.list_models",
            side_effect=OllamaRuntimeError("connection refused"),
        ):
            response = client.get("/api/v1/ollama/models")
            assert response.status_code == 503
            assert "unavailable" in response.json()["detail"].lower()

    def test_list_models_online(self, client: TestClient) -> None:
        with patch(
            "jobfinder_worker.ollama_runtime.OllamaRuntimeHttpClient.list_models",
            return_value=("jf-test", "llama3.2", "jf-other"),
        ):
            response = client.get("/api/v1/ollama/models")
            assert response.status_code == 200
            data = response.json()
            assert "jf-test" in data["custom_models"]
            assert "jf-other" in data["custom_models"]
            assert "llama3.2" in data["available_models"]
            assert data["custom_model_prefix"] == "jf-"

    def test_create_from_recipe_success(self, client: TestClient) -> None:
        mock_info = MagicMock()
        mock_info.name = "jf-job-extractor"
        mock_info.recipe_id = "job-extractor"
        mock_info.base_model = "qwen3.6-35b:iq4"
        mock_info.system_prompt = "You are..."
        mock_info.modelfile = "FROM qwen3.6-35b:iq4\nSYSTEM You are..."
        with patch(
            "jobfinder_worker.ollama_cookbook.CookbookManager.create_from_recipe",
            return_value=mock_info,
        ):
            response = client.post("/api/v1/ollama/models/from-recipe/job-extractor")
            assert response.status_code == 200
            data = response.json()
            assert data["name"] == "jf-job-extractor"
            assert data["recipe_id"] == "job-extractor"

    def test_create_from_recipe_unknown_recipe(self, client: TestClient) -> None:
        with patch(
            "jobfinder_worker.ollama_cookbook.CookbookManager.create_from_recipe",
            side_effect=CookbookError("Unknown recipe: nonexistent"),
        ):
            response = client.post("/api/v1/ollama/models/from-recipe/nonexistent")
            assert response.status_code == 404

    def test_create_custom_model(self, client: TestClient) -> None:
        mock_info = MagicMock()
        mock_info.name = "jf-my-model"
        mock_info.base_model = "llama3.2"
        mock_info.system_prompt = "You are a test."
        mock_info.modelfile = "FROM llama3.2\nSYSTEM You are a test."
        with patch(
            "jobfinder_worker.ollama_cookbook.CookbookManager.create_custom",
            return_value=mock_info,
        ):
            response = client.post(
                "/api/v1/ollama/models/custom",
                json={
                    "name": "my-model",
                    "base_model": "llama3.2",
                    "system_prompt": "You are a test.",
                },
            )
            assert response.status_code == 200
            data = response.json()
            assert data["name"] == "jf-my-model"

    def test_delete_model(self, client: TestClient) -> None:
        with patch(
            "jobfinder_worker.ollama_cookbook.CookbookManager.delete_model",
        ):
            response = client.delete("/api/v1/ollama/models/jf-test")
            assert response.status_code == 200
            assert response.json()["deleted"] == "jf-test"

    def test_test_model(self, client: TestClient) -> None:
        from jobfinder_worker.ollama_cookbook import ModelTestResult

        mock_result = ModelTestResult(
            model_name="jf-test",
            prompt="Hello",
            response="Hi there",
            success=True,
        )
        with patch(
            "jobfinder_worker.ollama_cookbook.CookbookManager.test_model",
            return_value=mock_result,
        ):
            response = client.post(
                "/api/v1/ollama/models/jf-test/test",
                json={"prompt": "Hello"},
            )
            assert response.status_code == 200
            data = response.json()
            assert data["success"] is True
            assert data["response"] == "Hi there"


class TestOllamaStatusEndpoint:
    def test_status_offline(self, client: TestClient) -> None:
        with patch(
            "jobfinder_worker.ollama_runtime.OllamaRuntimeHttpClient.list_models",
            side_effect=OllamaRuntimeError("connection refused"),
        ):
            response = client.get("/api/v1/ollama/status")
            assert response.status_code == 200
            data = response.json()
            assert data["online"] is False
            assert "error" in data

    def test_status_online(self, client: TestClient) -> None:
        with patch(
            "jobfinder_worker.ollama_runtime.OllamaRuntimeHttpClient.list_models",
            return_value=("llama3.2", "jf-test"),
        ), patch(
            "jobfinder_worker.ollama_runtime.OllamaRuntimeHttpClient.list_running_models",
            return_value=("llama3.2",),
        ):
            response = client.get("/api/v1/ollama/status")
            assert response.status_code == 200
            data = response.json()
            assert data["online"] is True
            assert "jf-test" in data["custom_models"]
            assert "llama3.2" in data["running_models"]