from __future__ import annotations

from jobfinder_api.config import settings
from jobfinder_worker.ollama_runtime import ensure_ollama_runtime, format_runtime_status


def main() -> None:
    if not settings.ollama_runtime_enabled:
        print("Ollama runtime disabled; skipping bootstrap.")
        return

    status = ensure_ollama_runtime()
    print(format_runtime_status(status))


if __name__ == "__main__":
    main()
