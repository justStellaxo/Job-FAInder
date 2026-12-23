import sys
from pathlib import Path
from urllib.parse import urlsplit

from pydantic import Field, SecretStr, field_validator
from pydantic_settings import BaseSettings, SettingsConfigDict

DATA_DIR = Path.home() / ".jobfinder"
RESOURCE_ROOT = Path(getattr(sys, "_MEIPASS", Path(__file__).resolve().parents[2]))
OPENAI_URL = "https://api.openai.com/v1"


class Settings(BaseSettings):
    app_name: str = "JobFINDER API"
    env: str = "development"
    port: int = Field(default=8000, ge=1, le=65535)
    desktop_mode: bool = False
    desktop_api_port: int = Field(default=8001, ge=1, le=65535)
    database_url: str = f"sqlite:///{(DATA_DIR / 'jobfinder.db').as_posix()}"
    ai_enabled: bool = True
    ai_job_limit: int = Field(default=5, ge=0, le=100)
    openai_model: str = Field(default="gpt-6.2-sol", pattern=r"^[\w./:-]{1,128}$")
    openai_base_url: str = OPENAI_URL
    openai_timeout_seconds: float = Field(default=60, gt=0, le=300)
    openai_api_key: SecretStr = SecretStr("")
    standard_key: SecretStr = Field(default=SecretStr(""), validation_alias="OPENAI_API_KEY")
    custom_api_key: SecretStr = SecretStr("")
    windows_vault: bool = False
    resume_storage_path: str = str(DATA_DIR / "resumes")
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
    model_config = SettingsConfigDict(
        env_prefix="JOBFINDER_",
        env_file=".env",
        env_file_encoding="utf-8",
        extra="ignore",
        hide_input_in_errors=True,
    )

    @field_validator("openai_base_url")
    @classmethod
    def validate_endpoint(cls, value: str) -> str:
        url = urlsplit(value)
        if (
            url.scheme != "https"
            or not url.hostname
            or url.username is not None
            or url.query
            or url.fragment
            or "\\" in value
        ):
            raise ValueError("Use an HTTPS base URL without credentials, query or fragment.")
        return value.rstrip("/")

    def api_key(self) -> SecretStr:
        if self.openai_base_url != OPENAI_URL:
            return self.custom_api_key
        key = self.openai_api_key or self.standard_key
        if not key and self.windows_vault and sys.platform == "win32":
            from keyring.backends.Windows import WinVaultKeyring
            from keyring.errors import KeyringError

            try:
                key = SecretStr(
                    WinVaultKeyring().get_password("JobFINDER / api.openai.com", "openai") or ""
                )
            except (KeyringError, OSError):
                return SecretStr("")
        return key

    @property
    def ai_available(self) -> bool:
        return self.ai_enabled and bool(self.api_key())


settings = Settings()
