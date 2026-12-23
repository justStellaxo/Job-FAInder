"""Run only against an isolated, disposable Compose database in CI."""

import json
from urllib.request import Request, urlopen


def request(path, payload=None):
    data = json.dumps(payload).encode() if payload is not None else None
    req = Request("http://127.0.0.1:8000" + path, data, {"Content-Type": "application/json"})
    with urlopen(req, timeout=30) as response:
        return json.load(response)


if __name__ == "__main__":
    assert request("/health")["environment"] == "docker"
    assert not request("/api/v1/ai/settings")["key_configured"]
    assert request("/api/v1/boards") == []
    profile = request("/api/v1/search-profiles", {"name": "Compose smoke"})
    run = request(
        "/api/v1/search-runs",
        {"search_profile_id": profile["id"], "source_names": ["modern-platform"]},
    )
    base = f"/api/v1/search-runs/{run['id']}"
    assert request(base + "/execute?sync=true", {})["status"] == "completed"
    assert request(base + "/results")
