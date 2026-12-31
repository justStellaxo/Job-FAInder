"""Run one Rust client test against the real loopback service and a fake engine.

Both fixed profiles, vLLM and llama.cpp, go through the same client.
"""

import asyncio
import json
import os
from pathlib import Path

import llamacpp
import service
from aiohttp.test_utils import TestServer

CV = "Ich habe mit Rust Tests automatisiert."
ROOT = Path(__file__).resolve().parents[2]


async def check(identity):
    seen = []
    stopping = asyncio.Event()

    async def fictional(body):
        name = body["response_format"]["json_schema"]["name"]
        seen.append(name)
        if name == "probe":
            return '{"ok":true}'
        data = json.loads(body["messages"][-1]["content"])
        if data.get("cv") != CV:
            raise ValueError
        if name == "tailored_cv":
            return json.dumps(
                {
                    "edits": [
                        {
                            "cv_quote": CV,
                            "job_quote": data["job"],
                            "rewrite": "Tests mit Rust automatisiert.",
                        }
                    ]
                }
            )
        # Simulate an early service stop after admitting the final request.
        stopping.set()
        return json.dumps(
            {
                "hints": [
                    {
                        "category": "match",
                        "statement": "Ungeprüfte Behauptung.",
                        "job_quote": "Rust",
                        "cv_quote": "Rust",
                    }
                ]
            }
        )

    app = service.application(
        {"jobfainder": "fictional-local-jobfinder-fixture"},
        fictional,
        deadline=asyncio.get_running_loop().time() + 900,
        stop=stopping,
        **identity,
    )
    async with TestServer(app, host="127.0.0.1") as server:
        process = await asyncio.create_subprocess_exec(
            "cargo",
            "test",
            "--offline",
            "--locked",
            "--",
            "--exact",
            "ai::glimmer::tests::glimmer_client_accepts_only_validated_local_replies",
            cwd=ROOT,
            env={**os.environ, "JOBFINDER_FAKE_SERVICE_PORT": str(server.port)},
        )
        if await process.wait() or seen != ["probe", "tailored_cv", "job_hints"]:
            raise SystemExit("Fehler beim Abgleich von Rust-Client und lokalem Dienst.")


async def main():
    await check({})
    await check(
        {
            "checkpoint": llamacpp.MODEL,
            "profile": llamacpp.PROFILE,
            "speculative": llamacpp.SPECULATIVE if llamacpp.DFLASH else 0,
        }
    )


if __name__ == "__main__":
    asyncio.run(main())
