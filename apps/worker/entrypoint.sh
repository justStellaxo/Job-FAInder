#!/bin/sh
set -eu

if [ "${JOBFINDER_OLLAMA_RUNTIME_ENABLED:-false}" = "true" ]; then
  python -m jobfinder_worker.bootstrap_ollama
fi

exec python -m jobfinder_worker.main --run-pending-loop
