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
DFLASH2 = "vllm.v1.worker.gpu.spec_decode.dflash2.speculator.DFlash2Speculator"
RELEASE_SECONDS = 2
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


def memory_reserve(total):
    """Leave at least ten percent of device memory, and never less than 2 GiB."""
    return max(2 * GIB, (total + 9) // 10)


def memory_guard(free, total, fraction, context):
    """Conservative admission check. The engine must additionally profile real capacity."""
    # 13 global layers with scaled NVFP4. FP8 windows cover 39 target layers
    # with two KV heads and five assistant layers with eight KV heads each.
    # This lower bound does not include padding, allocator blocks or DFlash workspaces.
    kv = 13 * 2 * 2 * 128 * 9 * context // 16
    kv += (39 * 2 + 5 * 8) * 2 * 128 * min(context, 2048)
    budget = int(total * fraction)
    # Leave space for prefill, speculative decoding, vision buffers and kernels in
    # the allocation, and an independent reserve for concurrent system activity.
    if (
        context not in (STANDARD, LONG)
        or budget > 32 * GIB
        or budget < WEIGHT_BYTES + kv + 4 * GIB
        or free < budget + memory_reserve(total)
    ):
        raise InferenceError("insufficient_vram")
    return budget


def verify_engine(cfg, context, free_after, total, target, draft, fraction):
    cache = cfg.cache_config
    spec = cfg.speculative_config
    model = cfg.model_config
    if (
        model.model != target
        or model.tokenizer != target
        or model.revision != REVISION
        or model.tokenizer_revision != REVISION
        or model.max_model_len != context
        or model.quantization != "modelopt_mixed"
        or not model.is_nvfp4_quantized()
        or cfg.scheduler_config.max_num_seqs != 1
        or cache.gpu_memory_utilization != fraction
        or cache.cache_dtype != "nvfp4"
        or cache.sliding_window_cache_dtype != "fp8"
        or cache.enable_prefix_caching
        or not spec
        or spec.method != "dflash"
        # Both generations share the same method. Check the class vLLM resolves
        # from the draft checkpoint after configuring the model.
        or getattr(spec.speculator_config, "speculator_class", None) != DFLASH2
        or spec.model != draft
        or not spec.draft_model_config
        or spec.draft_model_config.model != draft
        or spec.num_speculative_tokens != 15
        or spec.draft_model_config.revision != DRAFT_REVISION
        or spec.draft_model_config.quantization != "modelopt_fp4"
        or not spec.draft_model_config.is_nvfp4_quantized()
        or cfg.structured_outputs_config.backend != "xgrammar"
        or cfg.structured_outputs_config.reasoning_parser
    ):
        raise InferenceError("unsupported_profile")
    # Require measured group-aware capacity. Counting KV blocks is insufficient
    # when layers use different cache layouts.
    if (
        not cache.kv_cache_size_tokens
        or cache.kv_cache_size_tokens < context
        or free_after < memory_reserve(total)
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


def supported(capability):
    """The pinned FlashInfer backend uses TRTLLM for SM10x and FA2 for SM12x.
    Its NVFP4 KV path excludes SM11x and caps support at 12.1."""
    major, minor = capability
    return major == 10 or (major, minor) in ((12, 0), (12, 1))


def device_profile(profile, context):
    """Check only the device and Torch, before model or kernel downloads."""
    try:
        if version("torch").split("+")[0] != "2.14.0":
            raise InferenceError("unsupported_runtime")
    except PackageNotFoundError:
        raise InferenceError("unsupported_runtime") from None
    import torch

    if torch.version.cuda != "13.2":
        raise InferenceError("unsupported_runtime")
    if not torch.cuda.is_available():
        raise InferenceError("unsupported_device")
    if not supported(torch.cuda.get_device_capability()):
        raise InferenceError("unsupported_device")
    free, total = torch.cuda.mem_get_info()
    if total <= 0 or not 0 < free <= total:
        raise InferenceError("insufficient_vram")
    fraction = profile["gpu_memory_utilization"]
    if "GPU_GLIMMER_CONFIG" not in os.environ:
        # A local desktop may have less total VRAM. Keep the 32 GiB ceiling.
        fraction = min(30 * GIB, free - memory_reserve(total)) / total
    memory_guard(free, total, fraction, context)
    return free, total, fraction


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
            or version("xgrammar") != "0.2.9"
            or version("flashinfer-python") != "0.7.7"
            or version("flashinfer-cubin").split("+")[0] != "0.7.7"
            or version("flashinfer-jit-cache").split("+")[0] != "0.7.7"
            or not find_spec("flashinfer_cubin")
        ):
            raise InferenceError("unsupported_runtime")
    except PackageNotFoundError:
        raise InferenceError("unsupported_runtime") from None
    context = LONG if local_long else STANDARD
    _, total, fraction = device_profile(profile, context)
    import torch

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
    core = None
    try:
        # The pinned AsyncLLM starts exactly one local EngineCore. Its
        # manager can force-kill it without raising in shutdown().
        try:
            (process,) = tuple(engine.engine_core.resources.engine_manager.processes)
            if type(process.pid) is not int or process.pid <= 0 or process.exitcode is not None:
                raise InferenceError("model_unavailable")
            core = process
        except (AttributeError, TypeError, ValueError):
            raise InferenceError("unsupported_runtime") from None
        verify_engine(
            engine.vllm_config,
            context,
            torch.cuda.mem_get_info()[0],
            total,
            target,
            draft,
            fraction,
        )
        yield engine
    finally:
        try:
            engine.shutdown(timeout=10.0)
        except Exception:  # noqa: BLE001 - do not forward private backend messages
            raise InferenceError("shutdown_failed") from None
        if core is not None:
            code = core.exitcode
            if type(code) is not int or code != 0:
                raise InferenceError("shutdown_failed")
            engine._glimmer_exitcode = code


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


def available(engine):
    """Health check for the service monitor, including failed cancellation."""
    return not (
        engine.errored
        or getattr(engine, "_glimmer_release_failed", False)
        or getattr(engine, "_glimmer_mismatch", False)
    )


def _discard_result(task):
    # Late library errors may contain private data. Never forward them to the loop.
    if not task.cancelled():
        task.exception()


async def _stage(engine, operation, *, interrupt):
    task = asyncio.create_task(operation)
    try:
        return await asyncio.shield(task)
    except asyncio.CancelledError:
        # Cancelling to_thread would leave its tokenizer running in the background.
        # The inference task, in contrast, must receive the cancellation promptly.
        if interrupt:
            task.cancel()
        task.add_done_callback(_discard_result)
        try:
            await asyncio.wait({task}, timeout=RELEASE_SECONDS)
        finally:
            if not task.done():
                engine._glimmer_release_failed = True
                task.cancel()
        raise


async def generate(engine, body):
    """Hold the single engine slot through tokenization, generation and cleanup."""
    if not available(engine) or getattr(engine, "_glimmer_busy", False):
        raise InferenceError("model_unavailable")
    engine._glimmer_busy = True
    try:
        context = engine.vllm_config.model_config.max_model_len
        ids = await _stage(
            engine,
            asyncio.to_thread(prompt, engine.get_tokenizer(), body, context),
            interrupt=False,
        )
        if not available(engine):
            raise InferenceError("model_unavailable")
        return await _stage(engine, _complete(engine, ids, sampling(body)), interrupt=True)
    finally:
        engine._glimmer_busy = False


async def _release(engine, ticket):
    # abort only sends the ticket. While the slot is still exclusive, wait for
    # EngineCore to synchronize the device and reset caches before resuming.
    confirmed = False
    try:
        async with asyncio.timeout(RELEASE_SECONDS):
            await engine.abort(ticket)
            await engine.pause_generation(mode="wait", clear_cache=True)
            await engine.resume_generation()
        confirmed = True
    except Exception:  # noqa: BLE001 - never disclose backend exceptions to callers
        raise InferenceError("model_unavailable") from None
    finally:
        if not confirmed:
            engine._glimmer_release_failed = True


async def _complete(engine, ids, params):
    ticket = uuid4().hex
    budget = params.max_tokens
    final = None
    try:
        async with aclosing(
            engine.generate({"prompt_token_ids": ids.copy()}, params, ticket, reasoning_ended=True)
        ) as stream:
            async for out in stream:
                # Compare the external request ID and the original token sequence
                # in memory. A foreign reply invalidates this shared engine.
                if (
                    getattr(out, "request_id", None) != ticket
                    or getattr(out, "prompt_token_ids", None) != ids
                ):
                    engine._glimmer_mismatch = True
                    raise InferenceError("invalid_response")
                if final is not None or out.finished is not True:
                    raise InferenceError("invalid_response")
                final = out
    finally:
        # Also cover cancellation while the asynchronous request is being registered.
        if final is None and not engine.errored:
            await _release(engine, ticket)
    if final is None or len(final.outputs) != 1:
        raise InferenceError("invalid_response")
    answer = final.outputs[0]
    if type(getattr(answer, "index", None)) is not int or answer.index != 0:
        raise InferenceError("invalid_response")
    if answer.finish_reason != "stop":
        raise InferenceError(
            {
                "length": "output_length_exceeded",
                "content_filter": "content_filtered",
            }.get(answer.finish_reason, "invalid_response")
        )
    if not answer.token_ids or len(answer.token_ids) > budget:
        raise InferenceError("invalid_response")
    return answer.text, len(final.prompt_token_ids), len(answer.token_ids)
