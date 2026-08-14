from pydantic_settings import BaseSettings, SettingsConfigDict


class Settings(BaseSettings):
    app_name: str = "JobFINDER API"
    env: str = "development"
    desktop_mode: bool = False
    database_url: str = "postgresql+psycopg://jobfinder:jobfinder@localhost:5432/jobfinder"
    redis_url: str = "redis://localhost:6379/0"
    ollama_host: str = "http://localhost:11434"
    ollama_structured_model: str = "batiai/qwen3.6-35b:iq4"
    ollama_reasoning_model: str = "batiai/qwen3.6-35b:iq4"
    ollama_timeout_seconds: float = 180.0
    ollama_keep_alive: str = "30m"
    ollama_request_retries: int = 1
    ollama_runtime_enabled: bool = True
    ollama_pull_enabled: bool = True
    ollama_startup_timeout_seconds: float = 600.0
    ollama_poll_interval_seconds: float = 2.0
    resume_storage_path: str = "/tmp/jobfinder-resumes"
    resume_max_upload_bytes: int = 2_500_000
    resume_ocr_enabled: bool = False
    resume_ocr_max_pages: int = 3
    live_connectors_enabled: bool = False
    greenhouse_board_tokens: str = ""
    lever_site_names: str = ""
    company_careers_urls: str = ""
    connector_http_timeout_seconds: float = 20.0
    connector_user_agent: str = "JobFINDER local research bot"
    web_search_enabled: bool = False
    web_search_provider: str = "brave"
    brave_search_api_key: str = ""
    google_custom_search_api_key: str = ""
    google_custom_search_engine_id: str = ""
    serpapi_api_key: str = ""
    web_search_max_results: int = 10
    company_research_web_enabled: bool = False
    company_research_web_max_results: int = 5
    ollama_cookbook_enabled: bool = True
    ollama_custom_model_prefix: str = "jf-"

    model_config = SettingsConfigDict(env_prefix="JOBFINDER_", extra="ignore")


settings = Settings()
