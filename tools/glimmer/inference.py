"""Offline text inference. Importing this module never initializes a model or CUDA."""

import asyncio
import os
from contextlib import aclosing, asynccontextmanager
from importlib.metadata import PackageNotFoundError, version
from importlib.util import find_spec
from uuid import uuid4

import prepare

MODEL = prepare.MODEL
REVISION = prepare.REVISION
DRAFT_REVISION = prepare.DRAFT_REVISION
VLLM = "0.36.0rc1.dev912+g96f243f7f"
STANDARD = 32768
LONG = 524288
GIB = 1024**3
# Combined size of all six pinned safetensors files, including vision and DFlash.
WEIGHT_BYTES = 4453729620 + 4486716256 + 4486716240 + 2243357852 + 1730909928 + 1870223840


class InferenceError(RuntimeError):
    """Fixed names only. Model and tokenizer exceptions may contain private input."""


def standard_profile():
    return {
        "model": MODEL,
        "max_model_len": STANDARD,
        "max_num_seqs": 1,
        "gpu_memory_utilization": 0.30,
        "kv_cache_dtype": "nvfp4_swa_fp8",
        "speculative_config": {
            "method": "dflash",
            "model": MODEL + "-assistant",
            "num_speculative_tokens": 15,
        },
    }


def memory_guard(free, total, fraction, context):
    """Conservative admission check. The engine must additionally profile real capacity."""
    # 13 global layers with scaled NVFP4, 39 sliding windows in FP8.
    # This lower bound does not include padding, allocator blocks or DFlash workspaces.
    kv = 13 * 2 * 2 * 128 * 9 * context // 16 + 39 * 2 * 2 * 128 * min(context, 2048)
    budget = int(total * fraction)
    # Leave space for prefill, speculative decoding, vision buffers and kernels in
    # the allocation, and an independent reserve for concurrent system activity.
    if (
        context not in (STANDARD, LONG)
        or budget > 32 * GIB
        or budget < WEIGHT_BYTES + kv + 4 * GIB
        or free < budget + 2 * GIB
    ):
        raise InferenceError("insufficient_vram")
    return budget


def verify_engine(cfg, context, free_after, target, draft):
    cache = cfg.cache_config
    spec = cfg.speculative_config
    model = cfg.model_config
    if (
        model.model != target
        or model.tokenizer != target
        or model.revision != REVISION
        or model.tokenizer_revision != REVISION
        or model.max_model_len != context
        or cfg.scheduler_config.max_num_seqs != 1
        or cache.cache_dtype != "nvfp4"
        or cache.sliding_window_cache_dtype != "fp8"
        or cache.enable_prefix_caching
        or not spec
        or spec.method != "dflash"
        or spec.model != draft
        or spec.draft_model_config.model != draft
        or spec.num_speculative_tokens != 15
        or spec.draft_model_config.revision != DRAFT_REVISION
        or cfg.structured_outputs_config.reasoning_parser
    ):
        raise InferenceError("unsupported_profile")
    # Require measured group-aware capacity. Counting KV blocks is insufficient
    # when layers use different cache layouts.
    if (
        not cache.kv_cache_size_tokens
        or cache.kv_cache_size_tokens < context
        or free_after < 2 * GIB
    ):
        raise InferenceError("insufficient_vram")


def offline():
    os.environ.update(
        HF_HUB_OFFLINE="1",
        HF_HUB_DISABLE_TELEMETRY="1",
        HF_HUB_DISABLE_IMPLICIT_TOKEN="1",
        VLLM_NO_USAGE_STATS="1",
        VLLM_PLUGINS="",
        DO_NOT_TRACK="1",
        VLLM_DO_NOT_TRACK="1",
        VLLM_WORKER_MULTIPROC_METHOD="spawn",
        VLLM_LOGGING_LEVEL="ERROR",
        TOKENIZERS_PARALLELISM="false",
    )


@asynccontextmanager
async def worker(profile, *, local_long=False):
    """Load one pinned model once per bounded session. No model or profile fallback."""
    if profile != standard_profile() or (local_long and "GPU_GLIMMER_CONFIG" in os.environ):
        raise InferenceError("unsupported_profile")
    offline()
    # Missing precompiled kernels can make vLLM try a remote download.
    try:
        if (
            version("vllm") != VLLM
            or version("transformers") != "5.27.0"
            or version("flashinfer-python") != "0.7.7"
            or version("flashinfer-cubin").split("+")[0] != "0.7.7"
            or version("flashinfer-jit-cache").split("+")[0] != "0.7.7"
            or not find_spec("flashinfer_cubin")
            or version("torch").split("+")[0] != "2.14.0"
        ):
            raise InferenceError("unsupported_runtime")
    except PackageNotFoundError:
        raise InferenceError("unsupported_runtime") from None
    import torch

    if torch.version.cuda != "13.2":
        raise InferenceError("unsupported_runtime")
    if not torch.cuda.is_available() or torch.cuda.get_device_capability()[0] < 10:
        raise InferenceError("unsupported_device")
    free, total = torch.cuda.mem_get_info()
    context = LONG if local_long else STANDARD
    fraction = profile["gpu_memory_utilization"]
    if "GPU_GLIMMER_CONFIG" not in os.environ:
        # A local desktop may have less total VRAM. Keep the 32 GiB ceiling.
        fraction = min(0.9, 30 * GIB / total)
    memory_guard(free, total, fraction, context)

    # vLLM resolves identifiers to local paths in offline mode. Provide
    # the exact pair we verified, including the tokenizer and assistant.
    try:
        target, draft = prepare.prepare(download=False)
    except (OSError, ValueError):
        raise InferenceError("missing_model") from None

    from vllm import AsyncEngineArgs
    from vllm.config import StructuredOutputsConfig
    from vllm.v1.engine.async_llm import AsyncLLM

    config = dict(profile, model=target, tokenizer=target)
    config["max_model_len"] = context
    config["gpu_memory_utilization"] = fraction
    config["speculative_config"] = dict(
        config["speculative_config"], model=draft, revision=DRAFT_REVISION
    )
    args = AsyncEngineArgs(
        **config,
        revision=REVISION,
        tokenizer_revision=REVISION,
        enable_prefix_caching=False,
        trust_remote_code=False,
        structured_outputs_config=StructuredOutputsConfig(backend="xgrammar"),
        enable_log_requests=False,
        disable_log_stats=True,
    )
    engine = AsyncLLM.from_engine_args(args)
    try:
        verify_engine(engine.vllm_config, context, torch.cuda.mem_get_info()[0], target, draft)
        yield engine
    finally:
        engine.shutdown(timeout=10.0)


def prompt(tokenizer, body, context):
    """Use the model's own escaping, BOS and output channel. Never truncate."""
    budget = body["max_tokens"]
    if type(budget) is not int or budget < 1 or budget >= context:
        raise InferenceError("context_length_exceeded")
    text = tokenizer.apply_chat_template(
        body["messages"],
        tokenize=False,
        add_generation_prompt=True,
        reasoning_effort="low",
        response_format=body["response_format"],
    )
    if not text.endswith("<|start|>assistant"):
        raise InferenceError("unexpected_template")
    ids = tokenizer.encode(text + " to=user<|message|>", add_special_tokens=False)
    if not ids or ids[0] != 200000:
        raise InferenceError("unexpected_template")
    if len(ids) + budget > context:
        raise InferenceError("context_length_exceeded")
    return ids


def sampling(body):
    from vllm import SamplingParams
    from vllm.sampling_params import RequestOutputKind, StructuredOutputsParams

    return SamplingParams(
        n=1,
        temperature=0,
        max_tokens=body["max_tokens"],
        stop_token_ids=[200001, 200008],
        output_kind=RequestOutputKind.FINAL_ONLY,
        structured_outputs=StructuredOutputsParams(
            json=body["response_format"]["json_schema"]["schema"]
        ),
    )


async def generate(engine, body):
    """One generation. Neither request IDs nor conversations are shared across projects."""
    ids = await asyncio.to_thread(
        prompt, engine.get_tokenizer(), body, engine.vllm_config.model_config.max_model_len
    )
    params = sampling(body)
    ticket = uuid4().hex
    final = None
    try:
        async with aclosing(
            engine.generate({"prompt_token_ids": ids}, params, ticket, reasoning_ended=True)
        ) as stream:
            async for out in stream:
                if final is not None or not out.finished:
                    raise InferenceError("invalid_response")
                final = out
    finally:
        # Also cover cancellation while the asynchronous request is being registered.
        if final is None and not engine.errored:
            await engine.abort(ticket)
    if final is None or len(final.outputs) != 1:
        raise InferenceError("invalid_response")
    answer = final.outputs[0]
    if answer.finish_reason != "stop":
        raise InferenceError(
            {
                "length": "output_length_exceeded",
                "content_filter": "content_filtered",
            }.get(answer.finish_reason, "invalid_response")
        )
    return answer.text, len(ids), len(answer.token_ids)
