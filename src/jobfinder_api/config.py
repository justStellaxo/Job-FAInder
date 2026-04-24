from pydantic_settings import BaseSettings, SettingsConfigDict


class Settings(BaseSettings):
    app_name: str = "JobFINDER API"
    env: str = "development"
    database_url: str = "postgresql+psycopg://jobfinder:jobfinder@localhost:5432/jobfinder"
    redis_url: str = "redis://localhost:6379/0"
    ollama_host: str = "http://localhost:11434"
    ollama_structured_model: str = "batiai/qwen3.6-35b:iq4"
    ollama_reasoning_model: str = "qwen3.6:27b"
    ollama_timeout_seconds: float = 180.0
    ollama_keep_alive: str = "30m"
    ollama_request_retries: int = 1
    ollama_runtime_enabled: bool = False
    ollama_pull_enabled: bool = True
    ollama_startup_timeout_seconds: float = 600.0
    ollama_poll_interval_seconds: float = 2.0
    resume_storage_path: str = "/tmp/jobfinder-resumes"
    resume_max_upload_bytes: int = 2_500_000

    model_config = SettingsConfigDict(env_prefix="JOBFINDER_", extra="ignore")


settings = Settings()
