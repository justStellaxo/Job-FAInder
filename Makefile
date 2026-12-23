.PHONY: lint test check web-check

lint:
	.venv/bin/ruff check .

test:
	.venv/bin/pytest -q

web-check:
	node --check apps/web/app.js
	node --check apps/web/workspace.js

check: lint test web-check
