"""Tests for Ollama runtime model management (create, delete, show)."""

from __future__ import annotations

from unittest.mock import MagicMock, patch

import pytest

from jobfinder_worker.ollama_runtime import OllamaRuntimeError, OllamaRuntimeHttpClient


class TestCreateModel:
    def test_create_model_sends_correct_payload(self) -> None:
        client = OllamaRuntimeHttpClient(base_url="http://test:11434")
        with patch.object(client, "_request_json", return_value={"status": "success"}) as mock_req:
            client.create_model("jf-test", "FROM llama3.2\nSYSTEM test")
            mock_req.assert_called_once()
            call_args = mock_req.call_args
            assert call_args[0][0] == "/api/create"
            payload = call_args[1]["payload"]
            assert payload["name"] == "jf-test"
            assert "FROM llama3.2" in payload["modelfile"]
            assert payload["stream"] is False

    def test_create_model_raises_on_error(self) -> None:
        client = OllamaRuntimeHttpClient(base_url="http://test:11434")
        with patch.object(client, "_request_json", return_value={"error": "model exists"}):
            with pytest.raises(OllamaRuntimeError, match="model exists"):
                client.create_model("jf-test", "FROM llama3.2")

    def test_create_model_returns_response_on_success(self) -> None:
        client = OllamaRuntimeHttpClient(base_url="http://test:11434")
        response = {"status": "success"}
        with patch.object(client, "_request_json", return_value=response):
            result = client.create_model("jf-test", "FROM llama3.2")
            assert result == response


class TestDeleteModel:
    def test_delete_model_sends_correct_payload(self) -> None:
        client = OllamaRuntimeHttpClient(base_url="http://test:11434")
        with patch.object(client, "_request_json", return_value={}) as mock_req:
            client.delete_model("jf-test")
            mock_req.assert_called_once()
            call_args = mock_req.call_args
            assert call_args[0][0] == "/api/delete"
            assert call_args[1]["payload"]["name"] == "jf-test"


class TestShowModel:
    def test_show_model_sends_correct_payload(self) -> None:
        client = OllamaRuntimeHttpClient(base_url="http://test:11434")
        response = {"modelfile": "FROM llama3.2\nSYSTEM test", "license": "MIT"}
        with patch.object(client, "_request_json", return_value=response) as mock_req:
            result = client.show_model("jf-test")
            assert result == response
            mock_req.assert_called_once()
            call_args = mock_req.call_args
            assert call_args[0][0] == "/api/show"
            assert call_args[1]["payload"]["name"] == "jf-test"

    def test_show_model_raises_on_error(self) -> None:
        client = OllamaRuntimeHttpClient(base_url="http://test:11434")
        with patch.object(client, "_request_json", return_value={"error": "not found"}):
            with pytest.raises(OllamaRuntimeError, match="not found"):
                client.show_model("nonexistent")