"""Tests for the desktop API client."""

from __future__ import annotations

import json
from io import BytesIO
from unittest.mock import MagicMock, patch
from urllib import error

import pytest

from jobfinder_desktop.api_client import ApiClient, ApiClientError


def _mock_response(body: bytes = b'{"status": "ok"}'):
    """Create a mock response that works as a context manager."""
    mock_resp = MagicMock()
    mock_resp.read.return_value = body
    mock_resp.__enter__ = MagicMock(return_value=mock_resp)
    mock_resp.__exit__ = MagicMock(return_value=False)
    return mock_resp


class TestApiClient:
    @patch("jobfinder_desktop.api_client.request.urlopen")
    def test_get_calls_correct_url(self, mock_urlopen: MagicMock) -> None:
        mock_urlopen.return_value = _mock_response(b'{"status": "ok"}')
        client = ApiClient(base_url="http://test:8001")
        result = client.get("/health")
        assert result == {"status": "ok"}
        call_args = mock_urlopen.call_args
        req = call_args[0][0]
        assert req.full_url == "http://test:8001/health"
        assert req.method == "GET"

    @patch("jobfinder_desktop.api_client.request.urlopen")
    def test_post_sends_json_body(self, mock_urlopen: MagicMock) -> None:
        mock_urlopen.return_value = _mock_response(b'{"id": "123"}')
        client = ApiClient(base_url="http://test:8001")
        result = client.post("/api/v1/search-profiles", {"name": "test"})
        assert result == {"id": "123"}
        call_args = mock_urlopen.call_args
        req = call_args[0][0]
        assert req.method == "POST"
        body = json.loads(req.data.decode("utf-8"))
        assert body == {"name": "test"}

    @patch("jobfinder_desktop.api_client.request.urlopen")
    def test_delete_sends_delete_method(self, mock_urlopen: MagicMock) -> None:
        mock_urlopen.return_value = _mock_response(b'{"deleted": "model"}')
        client = ApiClient(base_url="http://test:8001")
        result = client.delete("/api/v1/ollama/models/test")
        assert result == {"deleted": "model"}
        call_args = mock_urlopen.call_args
        req = call_args[0][0]
        assert req.method == "DELETE"

    @patch("jobfinder_desktop.api_client.request.urlopen")
    def test_http_error_raises_api_error(self, mock_urlopen: MagicMock) -> None:
        mock_urlopen.side_effect = error.HTTPError(
            url="http://test:8001/test",
            code=404,
            msg="Not Found",
            hdrs={},  # type: ignore[arg-type]
            fp=BytesIO(b'{"detail": "not found"}'),
        )
        client = ApiClient(base_url="http://test:8001")
        with pytest.raises(ApiClientError, match="HTTP 404"):
            client.get("/test")

    @patch("jobfinder_desktop.api_client.request.urlopen")
    def test_url_error_raises_api_error(self, mock_urlopen: MagicMock) -> None:
        mock_urlopen.side_effect = error.URLError("connection refused")
        client = ApiClient(base_url="http://test:8001")
        with pytest.raises(ApiClientError, match="Connection failed"):
            client.get("/test")

    @patch("jobfinder_desktop.api_client.request.urlopen")
    def test_empty_response_returns_none(self, mock_urlopen: MagicMock) -> None:
        mock_urlopen.return_value = _mock_response(b"")
        client = ApiClient(base_url="http://test:8001")
        result = client.get("/test")
        assert result is None

    def test_base_url_strips_trailing_slash(self) -> None:
        client = ApiClient(base_url="http://test:8001/")
        assert client._base_url == "http://test:8001"