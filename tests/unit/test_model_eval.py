from __future__ import annotations

import json
from dataclasses import dataclass, field

import pytest

from jobfinder_worker.mock_sites import load_modern_platform_jobs
from jobfinder_worker.model_eval import (
    BenchmarkReport,
    FitExplanationCase,
    ModelEvalResponse,
    OllamaModelEvalClient,
    StructuredExtractionCase,
    benchmark_report_to_dict,
    evaluate_model_client,
    write_benchmark_report,
)
from jobfinder_worker.ollama_agent import OllamaGatewayResult, OllamaTiming, RoutingDecision


@dataclass
class FakeModelEvalClient:
    structured_responses: dict[str, ModelEvalResponse[dict[str, object]]]
    fit_responses: dict[str, ModelEvalResponse[dict[str, object] | str]]

    def extract_structured(
        self,
        case: StructuredExtractionCase,
    ) -> ModelEvalResponse[dict[str, object]]:
        return self.structured_responses[case.case_id]

    def explain_fit(
        self,
        case: FitExplanationCase,
    ) -> ModelEvalResponse[dict[str, object] | str]:
        return self.fit_responses[case.case_id]


@dataclass
class FakeOllamaGateway:
    responses: dict[str, OllamaGatewayResult]
    calls: list[
        tuple[str, str, str | None, dict[str, object] | None, str | dict[str, object] | None]
    ] = field(default_factory=list)

    def generate(
        self,
        task_type: str,
        prompt: str,
        *,
        system_prompt: str | None = None,
        options: dict[str, object] | None = None,
        output_format: str | dict[str, object] | None = None,
    ) -> OllamaGatewayResult:
        self.calls.append((task_type, prompt, system_prompt, options, output_format))
        return self.responses[task_type]


def test_evaluate_model_client_computes_latency_and_quality_summaries() -> None:
    client = FakeModelEvalClient(
        structured_responses={
            "extract-perfect": ModelEvalResponse(
                payload={
                    "title": "Python Backend Developer",
                    "skills": ["python", "fastapi"],
                    "meta": {"remote_type": "hybrid"},
                },
                latency_ms=12.0,
            ),
            "extract-partial": ModelEvalResponse(
                payload={
                    "company_name": "Acme",
                    "skills": ["python"],
                    "ignored": "value",
                },
                latency_ms=18.0,
            ),
        },
        fit_responses={
            "fit-partial": ModelEvalResponse(
                payload={
                    "fit_band": "high",
                    "strengths": ["python"],
                    "gaps": [],
                    "summary": "Strong backend role with PostgreSQL focus.",
                },
                latency_ms=30.0,
            ),
        },
    )

    report = evaluate_model_client(
        client,
        [
            StructuredExtractionCase(
                case_id="extract-perfect",
                input_text="Extract the job record.",
                expected={
                    "title": "Python Backend Developer",
                    "skills": ["python", "fastapi"],
                    "meta": {"remote_type": "hybrid"},
                },
            ),
            StructuredExtractionCase(
                case_id="extract-partial",
                input_text="Extract the company and skill list.",
                expected={
                    "company_name": "Acme",
                    "skills": ["python", "postgresql"],
                },
            ),
            FitExplanationCase(
                case_id="fit-partial",
                input_text="Explain the candidate fit.",
                expected_fit_band="high",
                expected_strengths=("python", "fastapi"),
                expected_gaps=("docker",),
                expected_signals=("postgresql",),
            ),
        ],
    )

    assert isinstance(report, BenchmarkReport)
    assert report.latency_ms.count == 3
    assert report.latency_ms.mean == pytest.approx(20.0)
    assert report.latency_ms.median == pytest.approx(18.0)
    assert report.latency_ms.p95 == pytest.approx(30.0)
    assert report.quality_by_case == {
        "extract-perfect": 100.0,
        "extract-partial": 75.0,
        "fit-partial": 60.0,
    }
    assert report.quality_score.mean == pytest.approx(78.3333333333)
    assert report.quality_score.median == pytest.approx(75.0)
    assert report.quality_score.p95 == pytest.approx(100.0)

    partial_extraction = report.case_results[1]
    assert partial_extraction.quality.score == pytest.approx(75.0)
    assert partial_extraction.quality.details["field_scores"]["skills"] == pytest.approx(50.0)
    assert partial_extraction.quality.details["extra_fields"] == ["ignored"]

    fit_result = report.case_results[2]
    assert fit_result.quality.score == pytest.approx(60.0)
    assert fit_result.quality.details["checks"]["fit_band"] is True
    assert fit_result.quality.details["checks"]["strength:fastapi"] is False
    assert fit_result.quality.details["checks"]["gap:docker"] is False


def test_evaluate_model_client_returns_zero_metrics_for_empty_cases() -> None:
    client = FakeModelEvalClient(structured_responses={}, fit_responses={})

    report = evaluate_model_client(client, [])

    assert report.case_results == ()
    assert report.latency_ms.count == 0
    assert report.latency_ms.mean == 0.0
    assert report.latency_ms.median == 0.0
    assert report.latency_ms.p95 == 0.0
    assert report.quality_score.count == 0
    assert report.quality_by_case == {}


def test_ollama_model_eval_client_adapts_gateway_results() -> None:
    gateway = FakeOllamaGateway(
        responses={
            "extraction": OllamaGatewayResult(
                task_type="extraction",
                prompt="Extract the job fields.",
                content='{"title":"Python Backend Developer","skills":["python","fastapi"]}',
                routing=RoutingDecision(
                    task_type="extraction",
                    model_name="batiai/qwen3.6-35b:iq4",
                    route_name="structured",
                    reason="task type maps to the structured extraction model",
                ),
                timing=OllamaTiming(started_at_s=1.0, finished_at_s=1.2, latency_ms=200.0),
                request_metadata={},
                response_metadata={},
            ),
            "fit_explanation": OllamaGatewayResult(
                task_type="fit_explanation",
                prompt="Explain the fit.",
                content='{"fit_band":"high","strengths":["python"],"gaps":["docker"]}',
                routing=RoutingDecision(
                    task_type="fit_explanation",
                    model_name="batiai/qwen3.6-35b:iq4",
                    route_name="reasoning",
                    reason="task type maps to the reasoning model",
                ),
                timing=OllamaTiming(started_at_s=2.0, finished_at_s=2.5, latency_ms=500.0),
                request_metadata={},
                response_metadata={},
            ),
        },
    )
    client = OllamaModelEvalClient(gateway)  # type: ignore[arg-type]

    extraction = client.extract_structured(
        StructuredExtractionCase(
            case_id="extract-case",
            input_text="Extract job fields as JSON.",
            expected={"title": "Python Backend Developer"},
        )
    )
    fit = client.explain_fit(
        FitExplanationCase(
            case_id="fit-case",
            input_text="Explain fit.",
            expected_fit_band="high",
        )
    )

    assert extraction.payload == {
        "title": "Python Backend Developer",
        "skills": ["python", "fastapi"],
    }
    assert extraction.latency_ms == pytest.approx(200.0)
    assert fit.payload == {
        "fit_band": "high",
        "strengths": ["python"],
        "gaps": ["docker"],
    }
    assert fit.latency_ms == pytest.approx(500.0)
    assert gateway.calls == [
        (
            "extraction",
            "Extract job fields as JSON.",
            "Return only a JSON object that matches the requested schema.",
            {"temperature": 0},
            "json",
        ),
        (
            "fit_explanation",
            "Explain fit.",
            "Explain job fit succinctly. Prefer JSON with fit_band, strengths, gaps, and summary.",
            {"temperature": 0},
            None,
        ),
    ]


def test_write_benchmark_report_persists_json_artifact(tmp_path) -> None:
    client = FakeModelEvalClient(
        structured_responses={
            "extract-only": ModelEvalResponse(
                payload={"company_name": "Acme"},
                latency_ms=12.0,
            ),
        },
        fit_responses={},
    )
    report = evaluate_model_client(
        client,
        [
            StructuredExtractionCase(
                case_id="extract-only",
                input_text="Extract company.",
                expected={"company_name": "Acme"},
            )
        ],
    )

    report_dict = benchmark_report_to_dict(report)
    output_path = write_benchmark_report(report, tmp_path / "reports" / "benchmark.json")
    persisted = json.loads(output_path.read_text(encoding="utf-8"))

    assert isinstance(report, BenchmarkReport)
    assert output_path.exists()
    assert persisted == report_dict
    assert persisted["latency_ms"]["count"] == 1
    assert persisted["quality_by_case"] == {"extract-only": 100.0}


def test_evaluate_model_client_scores_modern_platform_fixture_cases() -> None:
    jobs = load_modern_platform_jobs()
    client = FakeModelEvalClient(
        structured_responses={
            "mp-001-extraction": ModelEvalResponse(
                payload={
                    "title": "Staff Platform Engineer",
                    "company_name": "NextRole Labs",
                    "skills": ["python", "kubernetes", "distributed systems"],
                    "remote_type": "remote",
                },
                latency_ms=40.0,
            ),
            "mp-002-extraction": ModelEvalResponse(
                payload={
                    "title": "Applied AI Platform Engineer",
                    "company_name": "NextRole Labs",
                    "skills": ["python", "fastapi", "llmops"],
                    "remote_type": "hybrid",
                },
                latency_ms=60.0,
            ),
        },
        fit_responses={
            "mp-002-fit": ModelEvalResponse(
                payload={
                    "fit_band": "high",
                    "strengths": ["python", "llmops", "vector search"],
                    "gaps": [],
                    "summary": "Strong alignment with the applied AI platform scope.",
                },
                latency_ms=90.0,
            ),
        },
    )

    report = evaluate_model_client(
        client,
        [
            StructuredExtractionCase(
                case_id="mp-001-extraction",
                input_text=jobs[0].description_text,
                expected={
                    "title": "Staff Platform Engineer",
                    "company_name": "NextRole Labs",
                    "skills": ["python", "kubernetes", "distributed systems"],
                    "remote_type": "remote",
                },
            ),
            StructuredExtractionCase(
                case_id="mp-002-extraction",
                input_text=jobs[1].description_text,
                expected={
                    "title": "Applied AI Platform Engineer",
                    "company_name": "NextRole Labs",
                    "skills": ["python", "fastapi", "llmops", "vector search"],
                    "remote_type": "hybrid",
                },
            ),
            FitExplanationCase(
                case_id="mp-002-fit",
                input_text=jobs[1].description_text,
                expected_fit_band="high",
                expected_strengths=("python", "llmops"),
                expected_signals=("vector search",),
            ),
        ],
    )

    assert report.latency_ms.count == 3
    assert report.quality_by_case["mp-001-extraction"] == 100.0
    assert report.quality_by_case["mp-002-fit"] == 100.0
    assert report.quality_by_case["mp-002-extraction"] == 93.75
    assert report.quality_score.mean == pytest.approx(97.9166666667)
