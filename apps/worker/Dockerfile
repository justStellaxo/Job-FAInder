FROM python:3.12-slim

WORKDIR /app

COPY pyproject.toml README.md ./
COPY apps/worker/entrypoint.sh ./apps/worker/entrypoint.sh
COPY src ./src
COPY tests/fixtures/mock_sites ./tests/fixtures/mock_sites

RUN pip install --no-cache-dir -e .
RUN sed -i 's/\r$//' ./apps/worker/entrypoint.sh && chmod +x ./apps/worker/entrypoint.sh

CMD ["./apps/worker/entrypoint.sh"]
