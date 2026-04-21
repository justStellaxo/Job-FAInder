from pathlib import Path

import yaml

ROOT = Path(__file__).resolve().parents[2]


def test_docker_compose_contains_required_services() -> None:
    compose = yaml.safe_load((ROOT / "docker-compose.yml").read_text())

    assert "services" in compose
    for service_name in ["api", "worker", "postgres", "redis", "n8n", "ollama"]:
        assert service_name in compose["services"]


def test_api_dockerfile_runs_api_module() -> None:
    dockerfile = (ROOT / "apps" / "api" / "Dockerfile").read_text()

    assert "apps/api/entrypoint.sh" in dockerfile
    assert "alembic upgrade head" in (ROOT / "apps" / "api" / "entrypoint.sh").read_text()


def test_worker_dockerfile_runs_worker_module() -> None:
    dockerfile = (ROOT / "apps" / "worker" / "Dockerfile").read_text()
    entrypoint = (ROOT / "apps" / "worker" / "entrypoint.sh").read_text()

    assert "apps/worker/entrypoint.sh" in dockerfile
    assert "jobfinder_worker.bootstrap_ollama" in entrypoint
    assert "jobfinder_worker.main" in entrypoint


def test_docker_compose_enables_worker_ollama_runtime() -> None:
    compose = yaml.safe_load((ROOT / "docker-compose.yml").read_text())
    worker_env = compose["services"]["worker"]["environment"]

    assert worker_env["JOBFINDER_OLLAMA_RUNTIME_ENABLED"] == "true"
    assert worker_env["JOBFINDER_OLLAMA_PULL_ENABLED"] == "true"
