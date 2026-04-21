from __future__ import annotations

import json
from collections.abc import Mapping
from dataclasses import dataclass, field
from math import ceil
from pathlib import Path
from statistics import mean, median
from time import perf_counter
from typing import Any, Protocol, TypeVar, runtime_checkable

from jobfinder_core.models import FitBand
from jobfinder_worker.ollama_agent import OllamaGateway

T = TypeVar("T")


@dataclass(frozen=True)
class ModelEvalResponse[T]:
    payload: T
    latency_ms: float | None = None


@dataclass(frozen=True)
class StructuredExtractionCase:
    case_id: str
    input_text: str
    expected: Mapping[str, Any]
    field_weights: Mapping[str, float] = field(default_factory=dict)


@dataclass(frozen=True)
class FitExplanationCase:
    case_id: str
    input_text: str
    expected_fit_band: FitBand | None = None
    expected_strengths: tuple[str, ...] = ()
    expected_gaps: tuple[str, ...] = ()
    expected_signals: tuple[str, ...] = ()
    forbidden_signals: tuple[str, ...] = ()


@runtime_checkable
class ModelEvalClient(Protocol):
    def extract_structured(
        self,
        case: StructuredExtractionCase,
    ) -> ModelEvalResponse[Mapping[str, Any]]:
        ...

    def explain_fit(
        self,
        case: FitExplanationCase,
    ) -> ModelEvalResponse[str | Mapping[str, Any]]:
        ...


@dataclass(frozen=True)
class MetricSummary:
    count: int
    mean: float
    median: float
    p95: float


@dataclass(frozen=True)
class CaseQuality:
    score: float
    matched_items: int
    total_items: int
    details: dict[str, Any] = field(default_factory=dict)


@dataclass(frozen=True)
class CaseResult:
    case_id: str
    case_type: str
    latency_ms: float
    quality: CaseQuality
    payload: str | Mapping[str, Any]


@dataclass(frozen=True)
class BenchmarkReport:
    case_results: tuple[CaseResult, ...]
    latency_ms: MetricSummary
    quality_score: MetricSummary
    quality_by_case: dict[str, float]


class OllamaModelEvalClient:
    def __init__(self, gateway: OllamaGateway) -> None:
        self._gateway = gateway

    def extract_structured(
        self,
        case: StructuredExtractionCase,
    ) -> ModelEvalResponse[Mapping[str, Any]]:
        result = self._gateway.generate(
            "extraction",
            case.input_text,
            system_prompt="Return only a JSON object that matches the requested schema.",
            options={"temperature": 0},
            output_format="json",
        )
        payload = _parse_json_payload(result.content)
        return ModelEvalResponse(payload=payload, latency_ms=result.timing.latency_ms)

    def explain_fit(
        self,
        case: FitExplanationCase,
    ) -> ModelEvalResponse[str | Mapping[str, Any]]:
        result = self._gateway.generate(
            "fit_explanation",
            case.input_text,
            system_prompt=(
                "Explain job fit succinctly. "
                "Prefer JSON with fit_band, strengths, gaps, and summary."
            ),
            options={"temperature": 0},
        )
        payload = _parse_json_payload(result.content, fallback_text=True)
        return ModelEvalResponse(payload=payload, latency_ms=result.timing.latency_ms)


def evaluate_model_client(
    client: ModelEvalClient,
    cases: list[StructuredExtractionCase | FitExplanationCase],
) -> BenchmarkReport:
    results: list[CaseResult] = []

    for case in cases:
        if isinstance(case, StructuredExtractionCase):
            response, latency_ms = _invoke_client(client.extract_structured, case)
            quality = _score_structured_extraction(case, response)
            case_type = "structured_extraction"
        elif isinstance(case, FitExplanationCase):
            response, latency_ms = _invoke_client(client.explain_fit, case)
            quality = _score_fit_explanation(case, response)
            case_type = "fit_explanation"
        else:
            msg = f"Unsupported case type: {type(case)!r}"
            raise TypeError(msg)

        results.append(
            CaseResult(
                case_id=case.case_id,
                case_type=case_type,
                latency_ms=latency_ms,
                quality=quality,
                payload=response,
            )
        )

    return BenchmarkReport(
        case_results=tuple(results),
        latency_ms=_summarize_metric(result.latency_ms for result in results),
        quality_score=_summarize_metric(result.quality.score for result in results),
        quality_by_case={result.case_id: result.quality.score for result in results},
    )


def benchmark_report_to_dict(report: BenchmarkReport) -> dict[str, Any]:
    return {
        "case_results": [
            {
                "case_id": result.case_id,
                "case_type": result.case_type,
                "latency_ms": result.latency_ms,
                "quality": {
                    "score": result.quality.score,
                    "matched_items": result.quality.matched_items,
                    "total_items": result.quality.total_items,
                    "details": result.quality.details,
                },
                "payload": result.payload,
            }
            for result in report.case_results
        ],
        "latency_ms": _metric_summary_to_dict(report.latency_ms),
        "quality_score": _metric_summary_to_dict(report.quality_score),
        "quality_by_case": report.quality_by_case,
    }


def write_benchmark_report(report: BenchmarkReport, output_path: str | Path) -> Path:
    path = Path(output_path)
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(
        json.dumps(benchmark_report_to_dict(report), indent=2, sort_keys=True),
        encoding="utf-8",
    )
    return path


def _invoke_client[T_case, T_response](
    fn: Any,
    case: T_case,
) -> tuple[T_response, float]:
    started_at = perf_counter()
    response = fn(case)
    elapsed_ms = (perf_counter() - started_at) * 1000.0
    latency_ms = response.latency_ms if response.latency_ms is not None else elapsed_ms
    return response.payload, latency_ms


def _parse_json_payload(content: str, *, fallback_text: bool = False) -> Mapping[str, Any] | str:
    try:
        parsed = json.loads(content)
    except json.JSONDecodeError:
        return content if fallback_text else {}
    return parsed if isinstance(parsed, Mapping) else (content if fallback_text else {})


def _summarize_metric(values: Any) -> MetricSummary:
    collected = [float(value) for value in values]
    if not collected:
        return MetricSummary(count=0, mean=0.0, median=0.0, p95=0.0)

    return MetricSummary(
        count=len(collected),
        mean=float(mean(collected)),
        median=float(median(collected)),
        p95=float(_percentile_nearest_rank(collected, 95.0)),
    )


def _metric_summary_to_dict(summary: MetricSummary) -> dict[str, float | int]:
    return {
        "count": summary.count,
        "mean": summary.mean,
        "median": summary.median,
        "p95": summary.p95,
    }


def _percentile_nearest_rank(values: list[float], percentile: float) -> float:
    ordered = sorted(values)
    if len(ordered) == 1:
        return ordered[0]

    rank = ceil((percentile / 100.0) * len(ordered))
    index = max(0, min(len(ordered) - 1, rank - 1))
    return ordered[index]


def _score_structured_extraction(
    case: StructuredExtractionCase,
    payload: str | Mapping[str, Any],
) -> CaseQuality:
    actual = payload if isinstance(payload, Mapping) else {}
    if not case.expected:
        return CaseQuality(score=100.0, matched_items=0, total_items=0, details={})

    weights = dict(case.field_weights)
    if not weights:
        weights = {field_name: 1.0 for field_name in case.expected}

    total_weight = sum(weights.get(field_name, 1.0) for field_name in case.expected)
    matched_weight = 0.0
    field_scores: dict[str, float] = {}
    field_matches: dict[str, bool] = {}

    for field_name, expected_value in case.expected.items():
        actual_value = actual.get(field_name)
        score = _value_similarity(expected_value, actual_value)
        weight = weights.get(field_name, 1.0)
        matched_weight += score * weight
        field_scores[field_name] = round(score * 100.0, 2)
        field_matches[field_name] = score >= 1.0

    score = 0.0 if total_weight == 0 else (matched_weight / total_weight) * 100.0
    return CaseQuality(
        score=round(score, 2),
        matched_items=sum(1 for matched in field_matches.values() if matched),
        total_items=len(case.expected),
        details={
            "field_scores": field_scores,
            "field_matches": field_matches,
            "missing_fields": [field for field in case.expected if field not in actual],
            "extra_fields": [field for field in actual if field not in case.expected],
        },
    )


def _score_fit_explanation(
    case: FitExplanationCase,
    payload: str | Mapping[str, Any],
) -> CaseQuality:
    actual_strings = _collect_strings(payload)
    actual_band = _extract_fit_band(payload)

    checks: list[tuple[str, bool]] = []
    details: dict[str, Any] = {
        "actual_fit_band": actual_band,
        "signals": sorted(actual_strings),
    }

    if case.expected_fit_band is not None:
        checks.append(("fit_band", actual_band == case.expected_fit_band))

    for strength in case.expected_strengths:
        checks.append((f"strength:{strength}", _contains_signal(actual_strings, strength)))

    for gap in case.expected_gaps:
        checks.append((f"gap:{gap}", _contains_signal(actual_strings, gap)))

    for signal in case.expected_signals:
        checks.append((f"signal:{signal}", _contains_signal(actual_strings, signal)))

    for forbidden in case.forbidden_signals:
        checks.append((f"forbidden:{forbidden}", not _contains_signal(actual_strings, forbidden)))

    if not checks:
        return CaseQuality(score=100.0, matched_items=0, total_items=0, details=details)

    matched = sum(1 for _, passed in checks if passed)
    total = len(checks)
    details["checks"] = {name: passed for name, passed in checks}
    return CaseQuality(
        score=round((matched / total) * 100.0, 2),
        matched_items=matched,
        total_items=total,
        details=details,
    )


def _contains_signal(haystack: set[str], needle: str) -> bool:
    normalized_needle = _normalize_text(needle)
    return any(
        normalized_needle == candidate or normalized_needle in candidate
        for candidate in haystack
    )


def _collect_strings(payload: str | Mapping[str, Any]) -> set[str]:
    if isinstance(payload, str):
        return {_normalize_text(payload)}

    strings: set[str] = set()
    for key in ("fit_band", "summary", "explanation", "reason", "reasons", "strengths", "gaps"):
        value = payload.get(key)
        strings.update(_flatten_strings(value))
    return {text for text in strings if text}


def _flatten_strings(value: Any) -> set[str]:
    if value is None:
        return set()
    if isinstance(value, str):
        return {_normalize_text(value)}
    if isinstance(value, Mapping):
        strings: set[str] = set()
        for nested_value in value.values():
            strings.update(_flatten_strings(nested_value))
        return strings
    if isinstance(value, (list, tuple, set, frozenset)):
        strings: set[str] = set()
        for nested_value in value:
            strings.update(_flatten_strings(nested_value))
        return strings
    return {_normalize_text(str(value))}


def _extract_fit_band(payload: str | Mapping[str, Any]) -> FitBand | None:
    if isinstance(payload, str):
        normalized = _normalize_text(payload)
        for band in ("low", "medium", "high"):
            if f"fit band: {band}" in normalized or normalized == band:
                return band  # type: ignore[return-value]
        return None

    band = payload.get("fit_band")
    if band in {"low", "medium", "high"}:
        return band  # type: ignore[return-value]
    return None


def _value_similarity(expected: Any, actual: Any) -> float:
    if isinstance(expected, Mapping) and isinstance(actual, Mapping):
        if not expected:
            return 1.0
        scores = [
            _value_similarity(expected_value, actual.get(field_name))
            for field_name, expected_value in expected.items()
        ]
        return sum(scores) / len(scores)

    if _is_collection(expected) and _is_collection(actual):
        expected_values = {_normalize_text(str(item)) for item in expected}
        actual_values = {_normalize_text(str(item)) for item in actual}
        if not expected_values and not actual_values:
            return 1.0
        union = expected_values | actual_values
        if not union:
            return 1.0
        return len(expected_values & actual_values) / len(union)

    if isinstance(expected, str) and isinstance(actual, str):
        return 1.0 if _normalize_text(expected) == _normalize_text(actual) else 0.0

    return 1.0 if expected == actual else 0.0


def _is_collection(value: Any) -> bool:
    return isinstance(value, (list, tuple, set, frozenset))


def _normalize_text(value: str) -> str:
    return " ".join(value.strip().lower().split())
