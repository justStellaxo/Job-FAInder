"""Tests for the Ollama model cookbook module."""

from __future__ import annotations

from collections.abc import Mapping
from typing import Any
from unittest.mock import MagicMock, patch

import pytest

from jobfinder_worker.ollama_cookbook import (
    RECIPES,
    CookbookError,
    CookbookManager,
    CustomModelInfo,
    ModelRecipe,
    ModelTestResult,
)
from jobfinder_worker.ollama_runtime import OllamaRuntimeHttpClient, OllamaRuntimeError


# ---------------------------------------------------------------------------
# Recipe tests
# ---------------------------------------------------------------------------


class TestModelRecipe:
    def test_all_recipes_have_unique_ids(self) -> None:
        ids = [r.recipe_id for r in RECIPES]
        assert len(ids) == len(set(ids)), "Recipe IDs must be unique"

    def test_all_recipes_have_non_empty_fields(self) -> None:
        for r in RECIPES:
            assert r.recipe_id, "recipe_id must not be empty"
            assert r.name, "name must not be empty"
            assert r.base_model, "base_model must not be empty"
            assert r.system_prompt, "system_prompt must not be empty"
            assert 0.0 <= r.temperature <= 2.0, "temperature out of range"
            assert r.num_ctx > 0, "num_ctx must be positive"

    def test_build_modelfile_contains_required_directives(self) -> None:
        recipe = RECIPES[0]
        modelfile = recipe.build_modelfile()
        assert modelfile.startswith(f"FROM {recipe.base_model}")
        assert "SYSTEM" in modelfile
        assert "PARAMETER temperature" in modelfile
        assert "PARAMETER num_ctx" in modelfile
        assert "PARAMETER top_p" in modelfile

    def test_model_name_uses_prefix(self) -> None:
        recipe = RECIPES[0]
        name = recipe.model_name(prefix="jf-")
        assert name == f"jf-{recipe.recipe_id}"

    def test_model_name_uses_default_prefix_from_settings(self) -> None:
        recipe = RECIPES[0]
        name = recipe.model_name()
        assert name.startswith("jf-")

    def test_stop_parameters_rendered_in_modelfile(self) -> None:
        recipe = ModelRecipe(
            recipe_id="test-stop",
            name="Test Stop",
            description="test",
            base_model="test-model",
            system_prompt="test",
            stop=("END", "STOP"),
        )
        modelfile = recipe.build_modelfile()
        assert 'PARAMETER stop "END"' in modelfile
        assert 'PARAMETER stop "STOP"' in modelfile


# ---------------------------------------------------------------------------
# CookbookManager tests
# ---------------------------------------------------------------------------


class TestCookbookManager:
    def test_list_recipes_returns_all(self) -> None:
        manager = CookbookManager(client=MagicMock(spec=OllamaRuntimeHttpClient))
        recipes = manager.list_recipes()
        assert len(recipes) == len(RECIPES)

    def test_get_recipe_existing(self) -> None:
        manager = CookbookManager(client=MagicMock(spec=OllamaRuntimeHttpClient))
        recipe = manager.get_recipe("job-extractor")
        assert recipe is not None
        assert recipe.recipe_id == "job-extractor"

    def test_get_recipe_nonexistent(self) -> None:
        manager = CookbookManager(client=MagicMock(spec=OllamaRuntimeHttpClient))
        assert manager.get_recipe("nonexistent") is None

    def test_create_from_recipe_unknown_raises(self) -> None:
        manager = CookbookManager(client=MagicMock(spec=OllamaRuntimeHttpClient))
        with pytest.raises(CookbookError, match="Unknown recipe"):
            manager.create_from_recipe("nonexistent")

    def test_create_from_recipe_calls_create_model(self) -> None:
        mock_client = MagicMock(spec=OllamaRuntimeHttpClient)
        manager = CookbookManager(client=mock_client)
        info = manager.create_from_recipe("job-extractor")
        assert info.recipe_id == "job-extractor"
        assert info.name == "jf-job-extractor"
        mock_client.create_model.assert_called_once()
        call_args = mock_client.create_model.call_args
        assert call_args[0][0] == "jf-job-extractor"
        modelfile = call_args[0][1]
        assert "FROM" in modelfile
        assert "SYSTEM" in modelfile

    def test_create_custom_calls_create_model(self) -> None:
        mock_client = MagicMock(spec=OllamaRuntimeHttpClient)
        manager = CookbookManager(client=mock_client)
        info = manager.create_custom(
            name="my-model",
            base_model="llama3.2",
            system_prompt="You are a test model.",
        )
        assert info.name == "jf-my-model"
        assert info.base_model == "llama3.2"
        mock_client.create_model.assert_called_once()
        call_args = mock_client.create_model.call_args
        assert call_args[0][0] == "jf-my-model"

    def test_delete_model_calls_client(self) -> None:
        mock_client = MagicMock(spec=OllamaRuntimeHttpClient)
        manager = CookbookManager(client=mock_client)
        manager.delete_model("my-model")
        mock_client.delete_model.assert_called_once_with(
            "jf-my-model",
            timeout_s=None,
        )

    def test_delete_model_already_prefixed(self) -> None:
        mock_client = MagicMock(spec=OllamaRuntimeHttpClient)
        manager = CookbookManager(client=mock_client)
        manager.delete_model("jf-my-model")
        mock_client.delete_model.assert_called_once_with(
            "jf-my-model",
            timeout_s=None,
        )

    def test_list_custom_models_filters_by_prefix(self) -> None:
        mock_client = MagicMock(spec=OllamaRuntimeHttpClient)
        mock_client.list_models.return_value = (
            "jf-job-extractor",
            "llama3.2",
            "jf-resume-parser",
            "qwen3.6-35b:iq4",
        )
        mock_client.show_model.return_value = {"base_model": "qwen3.6-35b:iq4"}
        manager = CookbookManager(client=mock_client)
        custom = manager.list_custom_models()
        assert len(custom) == 2
        names = [m.name for m in custom]
        assert "jf-job-extractor" in names
        assert "jf-resume-parser" in names

    def test_list_custom_models_show_error_handled(self) -> None:
        mock_client = MagicMock(spec=OllamaRuntimeHttpClient)
        mock_client.list_models.return_value = ("jf-broken",)
        mock_client.show_model.side_effect = OllamaRuntimeError("boom")
        manager = CookbookManager(client=mock_client)
        custom = manager.list_custom_models()
        assert len(custom) == 1
        assert custom[0].name == "jf-broken"
        assert custom[0].base_model is None

    def test_test_model_success(self) -> None:
        mock_client = MagicMock(spec=OllamaRuntimeHttpClient)
        manager = CookbookManager(client=mock_client)
        with patch("jobfinder_worker.ollama_cookbook.CookbookManager.test_model") as mock_test:
            mock_test.return_value = ModelTestResult(
                model_name="jf-test",
                prompt="Hello",
                response="Hi there",
                success=True,
            )
            result = manager.test_model("test", "Hello")
            assert result.success is True
            assert result.response == "Hi there"

    def test_test_model_failure(self) -> None:
        mock_client = MagicMock(spec=OllamaRuntimeHttpClient)
        manager = CookbookManager(client=mock_client)
        with patch("jobfinder_worker.ollama_cookbook.CookbookManager.test_model") as mock_test:
            mock_test.return_value = ModelTestResult(
                model_name="jf-test",
                prompt="Hello",
                response="",
                success=False,
                error="connection refused",
            )
            result = manager.test_model("test", "Hello")
            assert result.success is False
            assert result.error == "connection refused"