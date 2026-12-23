"""HTTP client for the embedded FastAPI server.

Wraps urllib requests with simple JSON parsing.
"""

from __future__ import annotations

import json
from collections.abc import Mapping
from typing import Any
from urllib import error, request


class ApiClient:
    """Thin HTTP client for the JobFINDER API."""

    def __init__(self, base_url: str = "http://127.0.0.1:8001") -> None:
        self._base_url = base_url.rstrip("/")

    def get(self, path: str, *, timeout: float = 30.0) -> Any:
        return self._request("GET", path, timeout=timeout)

    def post(
        self, path: str, body: Mapping[str, Any] | None = None, *, timeout: float = 30.0
    ) -> Any:
        return self._request("POST", path, body=body, timeout=timeout)

    def delete(self, path: str, *, timeout: float = 30.0) -> Any:
        return self._request("DELETE", path, timeout=timeout)

    def put(self, path: str, body: Mapping[str, Any]) -> Any:
        return self._request("PUT", path, body=body, timeout=30.0)

    def patch(
        self, path: str, body: Mapping[str, Any] | None = None, *, timeout: float = 30.0
    ) -> Any:
        return self._request("PATCH", path, body=body, timeout=timeout)

    def _request(
        self,
        method: str,
        path: str,
        *,
        body: Mapping[str, Any] | None = None,
        timeout: float = 30.0,
    ) -> Any:
        url = f"{self._base_url}{path}"
        data = None
        headers: dict[str, str] = {"Accept": "application/json"}
        if body is not None:
            data = json.dumps(body, ensure_ascii=False).encode("utf-8")
            headers["Content-Type"] = "application/json"
        req = request.Request(url, data=data, headers=headers, method=method)
        try:
            with request.urlopen(req, timeout=timeout) as response:
                raw = response.read().decode("utf-8")
        except error.HTTPError as exc:
            detail = exc.read().decode("utf-8", errors="replace")
            raise ApiClientError(f"HTTP {exc.code}: {detail}") from exc
        except error.URLError as exc:
            raise ApiClientError(f"Connection failed: {exc.reason}") from exc
        if not raw:
            return None
        return json.loads(raw)


class ApiClientError(RuntimeError):
    pass
