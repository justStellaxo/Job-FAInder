FROM python:3.12-slim

WORKDIR /app

COPY pyproject.toml README.md ./
COPY apps/worker/entrypoint.sh ./apps/worker/entrypoint.sh
COPY src ./src

RUN pip install --no-cache-dir .
RUN chmod +x ./apps/worker/entrypoint.sh

CMD ["./apps/worker/entrypoint.sh"]
