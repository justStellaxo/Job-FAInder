#!/bin/sh
set -eu

exec python -m jobfinder_worker.main --run-pending-loop
