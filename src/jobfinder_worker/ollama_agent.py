from __future__ import annotations

import json
from collections.abc import Callable, Mapping
from dataclasses import dataclass
from time import perf_counter
from typing import Any, Protocol, runtime_checkable
from urllib import error, request

from jobfinder_api.config import settings
from jobfinder_core import JobPosting
from jobfinder_worker.llm_contracts import (
    JOB_EXTRACTION_PROMPT_VERSION,
    RESUME_ENHANCEMENT_PROMPT_VERSION,
    RESUME_PARSE_PROMPT_VERSION,
    JobExtractionPayload,
    LlmContractError,
    ResumeEnhancementPayload,
    ResumeParsePayload,
    validate_job_extraction_payload,
    validate_resume_enhancement_payload,
    validate_resume_parse_payload,
)
from jobfinder_worker.ollama_runtime import OllamaRuntimeHttpClient


def _normalize_fact_ref(value: Any) -> str:
    return "_".join(str(value).strip().lower().split())


_STRUCTURED_TASK_HINTS = ("extract", "extraction")
_REASONING_TASK_HINTS = (
    "fit_explanation",
    "company_summary",
    "relationship_inference",
    "summary",
    "explain",
    "inference",
    "infer",
    "relationship",
)


@runtime_checkable
class JsonHttpClient(Protocol):
    def post_json(
        self,
        url: str,
        payload: Mapping[str, Any],
        timeout_s: float | None = None,
    ) -> Mapping[str, Any]:
        ...


@dataclass(frozen=True)
class RoutingDecision:
    task_type: str
    model_name: str
    route_name: str
    reason: str


@dataclass(frozen=True)
class OllamaTiming:
    started_at_s: float
    finished_at_s: float
    latency_ms: float


@dataclass(frozen=True)
class OllamaGatewayResult:
    task_type: str
    prompt: str
    content: str
    routing: RoutingDecision
    timing: OllamaTiming
    request_metadata: dict[str, Any]
    response_metadata: dict[str, Any]


@dataclass(frozen=True)
class JobExtractionResult:
    payload: JobExtractionPayload
    prompt_version: str
    validation_status: str
    gateway_result: OllamaGatewayResult


@dataclass(frozen=True)
class ResumeParseResult:
    payload: ResumeParsePayload
    prompt_version: str
    validation_status: str
    gateway_result: OllamaGatewayResult


@dataclass(frozen=True)
class ResumeEnhancementResult:
    payload: ResumeEnhancementPayload
    prompt_version: str
    validation_status: str
    gateway_result: OllamaGatewayResult


class JobExtractionError(RuntimeError):
    def __init__(
        self,
        message: str,
        *,
        prompt_version: str,
        validation_status: str,
        gateway_result: OllamaGatewayResult | None = None,
    ) -> None:
        super().__init__(message)
        self.prompt_version = prompt_version
        self.validation_status = validation_status
        self.gateway_result = gateway_result


class ResumeParseError(RuntimeError):
    def __init__(
        self,
        message: str,
        *,
        prompt_version: str,
        validation_status: str,
        gateway_result: OllamaGatewayResult | None = None,
    ) -> None:
        super().__init__(message)
        self.prompt_version = prompt_version
        self.validation_status = validation_status
        self.gateway_result = gateway_result


class ResumeEnhancementError(RuntimeError):
    def __init__(
        self,
        message: str,
        *,
        prompt_version: str,
        validation_status: str,
        gateway_result: OllamaGatewayResult | None = None,
    ) -> None:
        super().__init__(message)
        self.prompt_version = prompt_version
        self.validation_status = validation_status
        self.gateway_result = gateway_result


class UrllibJsonHttpClient:
    def post_json(
        self,
        url: str,
        payload: Mapping[str, Any],
        timeout_s: float | None = None,
    ) -> Mapping[str, Any]:
        data = json.dumps(payload, ensure_ascii=False).encode("utf-8")
        req = request.Request(
            url,
            data=data,
            headers={"Content-Type": "application/json"},
            method="POST",
        )

        try:
            with request.urlopen(req, timeout=timeout_s) as response:
                body = response.read().decode("utf-8")
        except error.HTTPError as exc:
            detail = exc.read().decode("utf-8", errors="replace")
            msg = f"Ollama request failed with status {exc.code}: {detail}"
            raise RuntimeError(msg) from exc

        if not body:
            return {}

        parsed = json.loads(body)
        if not isinstance(parsed, dict):
            msg = "Ollama response must be a JSON object."
            raise ValueError(msg)
        return parsed


class OllamaGateway:
    def __init__(
        self,
        base_url: str,
        structured_model: str,
        reasoning_model: str,
        *,
        client: JsonHttpClient | None = None,
        timeout_s: float | None = 60.0,
        keep_alive: str | None = None,
        request_retries: int = 0,
        clock: Callable[[], float] = perf_counter,
    ) -> None:
        self._base_url = base_url.rstrip("/")
        self._structured_model = structured_model
        self._reasoning_model = reasoning_model
        self._client = client or UrllibJsonHttpClient()
        self._timeout_s = timeout_s
        self._keep_alive = keep_alive
        self._request_retries = max(request_retries, 0)
        self._clock = clock

    def route(self, task_type: str) -> RoutingDecision:
        normalized_task = self._normalize_task_type(task_type)
        if self._is_structured_task(normalized_task):
            return RoutingDecision(
                task_type=normalized_task,
                model_name=self._structured_model,
                route_name="structured",
                reason="task type maps to the structured extraction model",
            )

        return RoutingDecision(
            task_type=normalized_task,
            model_name=self._reasoning_model,
            route_name="reasoning",
            reason="task type maps to the reasoning model",
        )

    def generate(
        self,
        task_type: str,
        prompt: str,
        *,
        system_prompt: str | None = None,
        options: Mapping[str, Any] | None = None,
        output_format: str | Mapping[str, Any] | None = None,
    ) -> OllamaGatewayResult:
        routing = self.route(task_type)
        request_started_at = self._clock()

        payload: dict[str, Any] = {
            "model": routing.model_name,
            "prompt": prompt,
            "stream": False,
        }
        if self._keep_alive is not None:
            payload["keep_alive"] = self._keep_alive
        if system_prompt is not None:
            payload["system"] = system_prompt
        if options is not None:
            payload["options"] = dict(options)
        if output_format is not None:
            payload["format"] = output_format

        response: Mapping[str, Any] | None = None
        last_error: Exception | None = None
        for _attempt in range(self._request_retries + 1):
            try:
                response = self._client.post_json(
                    f"{self._base_url}/api/generate",
                    payload,
                    timeout_s=self._timeout_s,
                )
                break
            except Exception as exc:
                last_error = exc
                if self._is_resource_limited_error(exc):
                    self._unload_running_models()

        if response is None:
            assert last_error is not None
            raise last_error
        request_finished_at = self._clock()

        content = self._extract_content(response)
        timing = OllamaTiming(
            started_at_s=request_started_at,
            finished_at_s=request_finished_at,
            latency_ms=round((request_finished_at - request_started_at) * 1000.0, 3),
        )
        request_metadata = {
            "base_url": self._base_url,
            "endpoint": "/api/generate",
            "model": routing.model_name,
            "task_type": routing.task_type,
            "route_name": routing.route_name,
            "prompt_length": len(prompt),
            "has_system_prompt": system_prompt is not None,
            "keep_alive": self._keep_alive,
            "option_keys": sorted(options.keys()) if options is not None else [],
            "request_retries": self._request_retries,
        }
        response_metadata = {
            key: value for key, value in response.items() if key not in {"response", "message"}
        }
        response_metadata["raw_response"] = response

        return OllamaGatewayResult(
            task_type=routing.task_type,
            prompt=prompt,
            content=content,
            routing=routing,
            timing=timing,
            request_metadata=request_metadata,
            response_metadata=response_metadata,
        )

    def extract_job(self, job: JobPosting) -> JobExtractionResult:
        prompt = self._build_job_extraction_prompt(job)
        try:
            result = self.generate(
                "job_extraction",
                prompt,
                system_prompt=(
                    "You extract structured job metadata for ranking. "
                    "Return only a JSON object with company_name, title, location_raw, "
                    "remote_type, required_skills, and summary."
                ),
                options={"temperature": 0},
                output_format="json",
            )
        except Exception as exc:
            msg = f"Job extraction request failed: {exc}"
            raise JobExtractionError(
                msg,
                prompt_version=JOB_EXTRACTION_PROMPT_VERSION,
                validation_status="request_failed",
            ) from exc

        try:
            payload = validate_job_extraction_payload(self._parse_json_content(result.content))
        except (LlmContractError, ValueError) as exc:
            msg = f"Job extraction response failed validation: {exc}"
            raise JobExtractionError(
                msg,
                prompt_version=JOB_EXTRACTION_PROMPT_VERSION,
                validation_status="invalid_payload",
                gateway_result=result,
            ) from exc
        return JobExtractionResult(
            payload=payload,
            prompt_version=JOB_EXTRACTION_PROMPT_VERSION,
            validation_status="validated",
            gateway_result=result,
        )

    def parse_resume(self, raw_text: str) -> ResumeParseResult:
        prompt = self._build_resume_parse_prompt(raw_text)
        try:
            result = self.generate(
                "resume_extraction",
                prompt,
                system_prompt=(
                    "You extract resume facts for downstream resume tailoring. "
                    "Return only a JSON object with a facts array. Each fact must include "
                    "fact_id, category, text, and source_span with start, end, and text copied "
                    "exactly from the resume."
                ),
                options={"temperature": 0},
                output_format="json",
            )
        except Exception as exc:
            msg = f"Resume parse request failed: {exc}"
            raise ResumeParseError(
                msg,
                prompt_version=RESUME_PARSE_PROMPT_VERSION,
                validation_status="request_failed",
            ) from exc

        try:
            payload = validate_resume_parse_payload(
                self._parse_json_content(result.content),
                source_text=raw_text,
            )
        except (LlmContractError, ValueError) as exc:
            msg = f"Resume parse response failed validation: {exc}"
            raise ResumeParseError(
                msg,
                prompt_version=RESUME_PARSE_PROMPT_VERSION,
                validation_status="invalid_payload",
                gateway_result=result,
            ) from exc
        return ResumeParseResult(
            payload=payload,
            prompt_version=RESUME_PARSE_PROMPT_VERSION,
            validation_status="validated",
            gateway_result=result,
        )

    def enhance_resume_for_job(self, context: Mapping[str, Any]) -> ResumeEnhancementResult:
        prompt = self._build_resume_enhancement_prompt(context)
        try:
            result = self.generate(
                "resume_enhancement",
                prompt,
                system_prompt=(
                    "You suggest truthful resume improvements for a specific job. "
                    "Return only a JSON object with a suggestions array. Mark unsupported "
                    "claims as unsupported_do_not_claim. All other suggestions must cite "
                    "supporting_resume_fact_refs from the supplied resume facts."
                ),
                options={"temperature": 0},
                output_format="json",
            )
        except Exception as exc:
            msg = f"Resume enhancement request failed: {exc}"
            raise ResumeEnhancementError(
                msg,
                prompt_version=RESUME_ENHANCEMENT_PROMPT_VERSION,
                validation_status="request_failed",
            ) from exc

        try:
            payload = validate_resume_enhancement_payload(
                self._parse_json_content(result.content),
                resume_fact_ids=self._extract_resume_fact_ids(context),
            )
        except (LlmContractError, ValueError) as exc:
            msg = f"Resume enhancement response failed validation: {exc}"
            raise ResumeEnhancementError(
                msg,
                prompt_version=RESUME_ENHANCEMENT_PROMPT_VERSION,
                validation_status="invalid_payload",
                gateway_result=result,
            ) from exc
        return ResumeEnhancementResult(
            payload=payload,
            prompt_version=RESUME_ENHANCEMENT_PROMPT_VERSION,
            validation_status="validated",
            gateway_result=result,
        )

    @staticmethod
    def _normalize_task_type(task_type: str) -> str:
        return task_type.strip().lower()

    @staticmethod
    def _is_structured_task(task_type: str) -> bool:
        return any(hint in task_type for hint in _STRUCTURED_TASK_HINTS) and not any(
            hint in task_type for hint in _REASONING_TASK_HINTS
        )

    @staticmethod
    def _extract_content(response: Mapping[str, Any]) -> str:
        response_text = response.get("response")
        if isinstance(response_text, str):
            return response_text

        message = response.get("message")
        if isinstance(message, Mapping):
            content = message.get("content")
            if isinstance(content, str):
                return content

        return ""

    @staticmethod
    def _parse_json_content(content: str) -> Mapping[str, Any]:
        try:
            parsed = json.loads(content)
        except json.JSONDecodeError as exc:
            msg = "Ollama extraction did not return valid JSON."
            raise ValueError(msg) from exc
        if not isinstance(parsed, Mapping):
            msg = "Ollama extraction response must be a JSON object."
            raise ValueError(msg)
        return parsed

    @staticmethod
    def _build_job_extraction_prompt(job: JobPosting) -> str:
        required_skills = ", ".join(job.required_skills) if job.required_skills else "none"
        return (
            "Extract normalized job metadata from this posting.\n"
            f"source_name: {job.source_name}\n"
            f"external_job_id: {job.external_job_id}\n"
            f"company_name: {job.company_name}\n"
            f"title: {job.title}\n"
            f"location_raw: {job.location_raw}\n"
            f"remote_type: {job.remote_type}\n"
            f"required_skills: {required_skills}\n"
            f"description_text: {job.description_text}\n"
        )

    @staticmethod
    def _build_resume_parse_prompt(raw_text: str) -> str:
        return (
            "Extract atomic, truthful facts from this resume.\n"
            "For each fact, include a stable fact_id, category, concise normalized text, "
            "and a source_span whose start/end offsets point into resume_text and whose "
            "text is copied exactly from that span.\n"
            f"resume_text:\n{raw_text}\n"
        )

    @staticmethod
    def _build_resume_enhancement_prompt(context: Mapping[str, Any]) -> str:
        return (
            "Suggest targeted resume enhancements for the supplied job context.\n"
            "Do not invent credentials, employers, dates, tools, responsibilities, or results.\n"
            "Every supported or needs_verification suggestion must cite one or more "
            "supporting_resume_fact_refs. Put claims that should not be made under "
            "truthfulness_status unsupported_do_not_claim.\n"
            f"context:\n{json.dumps(context, ensure_ascii=False, default=str)}\n"
        )

    @staticmethod
    def _extract_resume_fact_ids(context: Mapping[str, Any]) -> set[str] | None:
        direct_fact_ids = context.get("resume_fact_ids")
        if isinstance(direct_fact_ids, list | tuple | set):
            return {_normalize_fact_ref(item) for item in direct_fact_ids}

        facts = context.get("facts") or context.get("resume_facts")
        if facts is None and isinstance(context.get("resume_parse_payload"), Mapping):
            facts = context["resume_parse_payload"].get("facts")
        elif facts is None and isinstance(context.get("resume_parse_payload"), ResumeParsePayload):
            facts = context["resume_parse_payload"].facts

        if not isinstance(facts, list | tuple):
            return None

        fact_ids: set[str] = set()
        for fact in facts:
            if isinstance(fact, Mapping):
                fact_id = fact.get("fact_id")
            else:
                fact_id = getattr(fact, "fact_id", None)
            if fact_id is not None:
                fact_ids.add(_normalize_fact_ref(fact_id))
        return fact_ids

    @staticmethod
    def _is_resource_limited_error(exc: Exception) -> bool:
        message = str(exc).lower()
        return "resource limitations" in message or "model failed to load" in message

    def _unload_running_models(self) -> None:
        runtime_client = OllamaRuntimeHttpClient(base_url=self._base_url)
        try:
            running_models = runtime_client.list_running_models(timeout_s=self._timeout_s)
        except Exception:
            return
        for model_name in running_models:
            try:
                runtime_client.unload_model(model_name, timeout_s=self._timeout_s)
            except Exception:
                continue


def build_default_ollama_gateway(
    *,
    client: JsonHttpClient | None = None,
    clock: Callable[[], float] = perf_counter,
) -> OllamaGateway:
    return OllamaGateway(
        base_url=settings.ollama_host,
        structured_model=settings.ollama_structured_model,
        reasoning_model=settings.ollama_reasoning_model,
        client=client,
        timeout_s=settings.ollama_timeout_seconds,
        keep_alive=settings.ollama_keep_alive,
        request_retries=settings.ollama_request_retries,
        clock=clock,
    )
