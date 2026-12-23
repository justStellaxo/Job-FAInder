from pathlib import Path

import yaml

ROOT = Path(__file__).resolve().parents[2]


def test_docker_compose_contains_required_services() -> None:
    compose = yaml.safe_load((ROOT / "docker-compose.yml").read_text())

    assert "services" in compose
    assert set(compose["services"]) == {"api", "postgres"}
    assert compose["services"]["api"]["ports"] == ["127.0.0.1:8000:8000"]


def test_api_dockerfile_runs_api_module() -> None:
    dockerfile = (ROOT / "apps" / "api" / "Dockerfile").read_text()

    assert "apps/api/entrypoint.sh" in dockerfile
    assert "COPY apps/web" in dockerfile
    assert "COPY tests/fixtures/mock_sites" in dockerfile
    assert "alembic upgrade head" in (ROOT / "apps" / "api" / "entrypoint.sh").read_text()


def test_worker_dockerfile_runs_worker_module() -> None:
    dockerfile = (ROOT / "apps" / "worker" / "Dockerfile").read_text()
    entrypoint = (ROOT / "apps" / "worker" / "entrypoint.sh").read_text()

    assert "apps/worker/entrypoint.sh" in dockerfile
    assert "jobfinder_worker.main" in entrypoint


def test_docker_compose_uses_external_key() -> None:
    compose = yaml.safe_load((ROOT / "docker-compose.yml").read_text())
    env = compose["services"]["api"]["environment"]
    assert env["JOBFINDER_OPENAI_API_KEY"] == "${JOBFINDER_OPENAI_API_KEY:-}"
    assert env["JOBFINDER_OPENAI_MODEL"] == "${JOBFINDER_OPENAI_MODEL:-gpt-6.2-sol}"
