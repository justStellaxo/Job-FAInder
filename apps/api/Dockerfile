FROM python:3.12-slim

WORKDIR /app

COPY pyproject.toml README.md ./
COPY alembic.ini ./
COPY alembic ./alembic
COPY apps/api/entrypoint.sh ./apps/api/entrypoint.sh
COPY apps/web ./apps/web
COPY tests/fixtures/mock_sites ./tests/fixtures/mock_sites
COPY src ./src

RUN pip install --no-cache-dir -e .
RUN sed -i 's/\r$//' ./apps/api/entrypoint.sh && chmod +x ./apps/api/entrypoint.sh

EXPOSE 8000

CMD ["./apps/api/entrypoint.sh"]
