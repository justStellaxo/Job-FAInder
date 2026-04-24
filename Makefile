.PHONY: lint test check web-check

lint:
	.venv/bin/ruff check src tests

test:
	.venv/bin/pytest -q

web-check:
	node --check apps/web/app.js

check: lint test web-check

