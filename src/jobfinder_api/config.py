from pydantic_settings import BaseSettings, SettingsConfigDict


class Settings(BaseSettings):
    app_name: str = "JobFINDER API"
    env: str = "development"
    database_url: str = "postgresql+psycopg://jobfinder:jobfinder@localhost:5432/jobfinder"
    redis_url: str = "redis://localhost:6379/0"
    ollama_host: str = "http://localhost:11434"

    model_config = SettingsConfigDict(env_prefix="JOBFINDER_", extra="ignore")


settings = Settings()
