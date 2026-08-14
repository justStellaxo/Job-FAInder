"""Ollama model cookbook — predefined recipes and custom model management.

This module provides recipe templates for creating specialized Ollama models
tailored to JobFINDER's tasks (job extraction, company research, resume parsing,
etc.) and a manager to create, delete, test, and list custom models through
the Ollama API.
"""

from __future__ import annotations

from collections.abc import Mapping
from dataclasses import dataclass, field
from typing import Any

from jobfinder_api.config import settings
from jobfinder_worker.ollama_runtime import OllamaRuntimeHttpClient, OllamaRuntimeError


@dataclass(frozen=True)
class ModelRecipe:
    """A predefined Modelfile recipe for a specialized JobFINDER model."""

    recipe_id: str
    name: str
    description: str
    base_model: str
    system_prompt: str
    temperature: float = 0.2
    num_ctx: int = 8192
    top_p: float = 0.9
    stop: tuple[str, ...] = ()

    def build_modelfile(self) -> str:
        """Render the recipe into an Ollama Modelfile string."""
        lines: list[str] = [
            f"FROM {self.base_model}",
            f'SYSTEM """{self.system_prompt}"""',
            f"PARAMETER temperature {self.temperature}",
            f"PARAMETER num_ctx {self.num_ctx}",
            f"PARAMETER top_p {self.top_p}",
        ]
        if self.stop:
            for s in self.stop:
                lines.append(f'PARAMETER stop "{s}"')
        return "\n".join(lines)

    def model_name(self, prefix: str | None = None) -> str:
        """Return the full model name with the configured prefix."""
        p = prefix if prefix is not None else settings.ollama_custom_model_prefix
        return f"{p}{self.recipe_id}"


# ---------------------------------------------------------------------------
# Predefined recipes
# ---------------------------------------------------------------------------

RECIPES: tuple[ModelRecipe, ...] = (
    ModelRecipe(
        recipe_id="job-extractor",
        name="Job Extractor",
        description=(
            "Extracts structured job data from raw posting text. "
            "Returns JSON only — no prose, no commentary."
        ),
        base_model="qwen3.6-35b:iq4",
        system_prompt=(
            "You are a job posting extraction engine. "
            "Given raw job posting text, extract company name, title, location, "
            "remote type, required skills, and a concise summary. "
            "Return valid JSON only. Do not include prose or explanations."
        ),
        temperature=0.1,
        num_ctx=8192,
    ),
    ModelRecipe(
        recipe_id="company-researcher",
        name="Company Researcher",
        description=(
            "Researches company facts from web evidence. "
            "Separates global company facts from location-specific facts."
        ),
        base_model="qwen3.6-35b:iq4",
        system_prompt=(
            "You are a company research analyst. "
            "Given web search evidence about a company, produce a structured summary. "
            "Separate global company facts (industry, size, products) from "
            "location-specific facts (office, regional presence). "
            "Never present unverified claims as facts — mark them as uncertain."
        ),
        temperature=0.3,
        num_ctx=8192,
    ),
    ModelRecipe(
        recipe_id="resume-parser",
        name="Resume Parser",
        description=(
            "Extracts structured resume facts. Never invents information. "
            "Marks uncertain extractions explicitly."
        ),
        base_model="qwen3.6-35b:iq4",
        system_prompt=(
            "You are a resume parsing engine. "
            "Extract structured facts from resume text: skills, experience, education, "
            "certifications, project highlights. "
            "Never invent information that is not in the text. "
            "Mark uncertain extractions with confidence='low'. "
            "Return valid JSON only."
        ),
        temperature=0.1,
        num_ctx=8192,
    ),
    ModelRecipe(
        recipe_id="resume-enhancer",
        name="Resume Enhancer",
        description=(
            "Suggests resume improvements for a specific job. "
            "Blocks unsupported claims. Only suggests what the resume can back up."
        ),
        base_model="qwen3.6-35b:iq4",
        system_prompt=(
            "You are a resume enhancement advisor. "
            "Given a set of resume facts and a job's requirements, suggest improvements "
            "that align the resume with the job without inventing experience. "
            "Every suggestion must reference a source resume fact. "
            "Flag any suggestion that cannot be supported as 'unsupported_do_not_claim'."
        ),
        temperature=0.4,
        num_ctx=8192,
    ),
    ModelRecipe(
        recipe_id="fit-explainer",
        name="Fit Explainer",
        description=(
            "Explains job fit by comparing resume facts to job requirements. "
            "Be concrete, cite specific requirements."
        ),
        base_model="qwen3.6-35b:iq4",
        system_prompt=(
            "You are a job fit analyst. "
            "Given resume facts and job requirements, explain the fit: "
            "strengths, gaps, and overall fit band. "
            "Be concrete — cite specific requirements and resume facts. "
            "Do not be vague. Do not inflate. If something is missing, say so."
        ),
        temperature=0.3,
        num_ctx=8192,
    ),
)

RECIPES_BY_ID: dict[str, ModelRecipe] = {r.recipe_id: r for r in RECIPES}


# ---------------------------------------------------------------------------
# Cookbook manager
# ---------------------------------------------------------------------------


@dataclass(frozen=True)
class CustomModelInfo:
    name: str
    recipe_id: str | None
    base_model: str | None
    system_prompt: str | None
    modelfile: str | None
    size: int | None = None


@dataclass(frozen=True)
class ModelTestResult:
    model_name: str
    prompt: str
    response: str
    success: bool
    error: str | None = None


class CookbookManager:
    """Manages custom Ollama models derived from recipes."""

    def __init__(self, client: OllamaRuntimeHttpClient | None = None) -> None:
        self._client = client or OllamaRuntimeHttpClient(base_url=settings.ollama_host)
        self._prefix = settings.ollama_custom_model_prefix

    # -- recipes --

    def list_recipes(self) -> tuple[ModelRecipe, ...]:
        return RECIPES

    def get_recipe(self, recipe_id: str) -> ModelRecipe | None:
        return RECIPES_BY_ID.get(recipe_id)

    # -- model CRUD --

    def create_from_recipe(
        self,
        recipe_id: str,
        *,
        timeout_s: float | None = None,
    ) -> CustomModelInfo:
        recipe = self.get_recipe(recipe_id)
        if recipe is None:
            msg = f"Unknown recipe: {recipe_id}"
            raise CookbookError(msg)
        return self._create_model(recipe, timeout_s=timeout_s)

    def create_custom(
        self,
        name: str,
        base_model: str,
        system_prompt: str,
        *,
        temperature: float = 0.2,
        num_ctx: int = 8192,
        top_p: float = 0.9,
        timeout_s: float | None = None,
    ) -> CustomModelInfo:
        full_name = self._prefixed_name(name)
        modelfile_lines = [
            f"FROM {base_model}",
            f'SYSTEM """{system_prompt}"""',
            f"PARAMETER temperature {temperature}",
            f"PARAMETER num_ctx {num_ctx}",
            f"PARAMETER top_p {top_p}",
        ]
        modelfile = "\n".join(modelfile_lines)
        self._client.create_model(full_name, modelfile, timeout_s=timeout_s)
        return CustomModelInfo(
            name=full_name,
            recipe_id=None,
            base_model=base_model,
            system_prompt=system_prompt,
            modelfile=modelfile,
        )

    def delete_model(self, name: str, *, timeout_s: float | None = None) -> None:
        self._client.delete_model(self._prefixed_name(name), timeout_s=timeout_s)

    def list_custom_models(self, *, timeout_s: float | None = None) -> list[CustomModelInfo]:
        all_models = self._client.list_models(timeout_s=timeout_s)
        custom: list[CustomModelInfo] = []
        for model_name in all_models:
            if not model_name.startswith(self._prefix):
                continue
            recipe_id = model_name[len(self._prefix) :]
            info = self._safe_show_model(model_name, recipe_id, timeout_s=timeout_s)
            custom.append(info)
        return custom

    def test_model(
        self,
        name: str,
        prompt: str,
        *,
        timeout_s: float | None = None,
    ) -> ModelTestResult:
        import json
        from urllib import error as urllib_error
        from urllib import request as urllib_request

        full_name = self._prefixed_name(name)
        url = f"{settings.ollama_host.rstrip('/')}/api/generate"
        payload = json.dumps(
            {"model": full_name, "prompt": prompt, "stream": False},
            ensure_ascii=False,
        ).encode("utf-8")
        req = urllib_request.Request(
            url,
            data=payload,
            headers={"Content-Type": "application/json"},
            method="POST",
        )
        try:
            with urllib_request.urlopen(req, timeout=timeout_s) as response:
                body = response.read().decode("utf-8")
            parsed = json.loads(body)
            if isinstance(parsed, Mapping) and isinstance(parsed.get("error"), str):
                return ModelTestResult(
                    model_name=full_name,
                    prompt=prompt,
                    response="",
                    success=False,
                    error=parsed["error"],
                )
            text = parsed.get("response", "") if isinstance(parsed, Mapping) else ""
            return ModelTestResult(
                model_name=full_name,
                prompt=prompt,
                response=str(text),
                success=True,
            )
        except Exception as exc:
            return ModelTestResult(
                model_name=full_name,
                prompt=prompt,
                response="",
                success=False,
                error=str(exc),
            )

    # -- internals --

    def _create_model(
        self,
        recipe: ModelRecipe,
        *,
        timeout_s: float | None = None,
    ) -> CustomModelInfo:
        full_name = recipe.model_name(self._prefix)
        modelfile = recipe.build_modelfile()
        self._client.create_model(full_name, modelfile, timeout_s=timeout_s)
        return CustomModelInfo(
            name=full_name,
            recipe_id=recipe.recipe_id,
            base_model=recipe.base_model,
            system_prompt=recipe.system_prompt,
            modelfile=modelfile,
        )

    def _prefixed_name(self, name: str) -> str:
        if name.startswith(self._prefix):
            return name
        return f"{self._prefix}{name}"

    def _safe_show_model(
        self,
        model_name: str,
        recipe_id: str,
        *,
        timeout_s: float | None = None,
    ) -> CustomModelInfo:
        try:
            detail = self._client.show_model(model_name, timeout_s=timeout_s)
            return CustomModelInfo(
                name=model_name,
                recipe_id=recipe_id,
                base_model=_extract_str(detail, "base_model"),
                system_prompt=_extract_str(detail, "system"),
                modelfile=_extract_str(detail, "modelfile"),
                size=_extract_int(detail, "size"),
            )
        except (OllamaRuntimeError, Exception):
            return CustomModelInfo(
                name=model_name,
                recipe_id=recipe_id,
                base_model=None,
                system_prompt=None,
                modelfile=None,
            )


class CookbookError(ValueError):
    pass


def _extract_str(payload: Mapping[str, Any], key: str) -> str | None:
    value = payload.get(key)
    if isinstance(value, str) and value.strip():
        return value.strip()
    return None


def _extract_int(payload: Mapping[str, Any], key: str) -> int | None:
    value = payload.get(key)
    if isinstance(value, int | float):
        return int(value)
    return None