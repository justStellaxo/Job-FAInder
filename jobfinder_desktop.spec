# -*- mode: python ; coding: utf-8 -*-
"""PyInstaller spec for building the JobFINDER desktop application.

Build:
    pip install pyinstaller
    pyinstaller jobfinder_desktop.spec

Output:
    dist/JobFINDER/          — directory bundle
    dist/JobFINDER.tar.gz    — (optional) compressed archive

The resulting bundle includes:
- The PySide6 Qt runtime
- The FastAPI + SQLAlchemy backend
- Alembic migrations
- The static web assets (fallback)
- SQLite engine for local-first storage
"""

import os
from pathlib import Path

block_cipher = None

# Project root
project_root = Path(SPECPATH).parent if SPECPATH else Path.cwd()
src_dir = project_root / "src"

a = Analysis(
    [
        str(src_dir / "jobfinder_desktop" / "main.py"),
    ],
    pathex=[str(src_dir), str(project_root)],
    binaries=[],
    datas=[
        # Include alembic migrations
        (str(project_root / "alembic"), "alembic"),
        (str(project_root / "alembic.ini"), "."),
        # Include web assets as fallback
        (str(project_root / "apps" / "web"), "apps/web"),
    ],
    hiddenimports=[
        "jobfinder_api",
        "jobfinder_api.app",
        "jobfinder_api.config",
        "jobfinder_api.db",
        "jobfinder_api.models",
        "jobfinder_api.main",
        "jobfinder_api.services",
        "jobfinder_api.services.companies",
        "jobfinder_api.services.jobs",
        "jobfinder_api.services.resumes",
        "jobfinder_api.services.resume_enhancement",
        "jobfinder_api.services.review",
        "jobfinder_api.services.search_profiles",
        "jobfinder_api.services.search_runs",
        "jobfinder_api.schemas",
        "jobfinder_api.schemas.company",
        "jobfinder_api.schemas.external_search",
        "jobfinder_api.schemas.resumes",
        "jobfinder_api.schemas.review",
        "jobfinder_api.schemas.search_profiles",
        "jobfinder_api.schemas.search_runs",
        "jobfinder_api.schemas.sources",
        "jobfinder_core",
        "jobfinder_core.models",
        "jobfinder_core.scoring",
        "jobfinder_core.dedupe",
        "jobfinder_core.sample_data",
        "jobfinder_core.external_search",
        "jobfinder_core.statuses",
        "jobfinder_worker",
        "jobfinder_worker.main",
        "jobfinder_worker.ollama_agent",
        "jobfinder_worker.ollama_runtime",
        "jobfinder_worker.ollama_cookbook",
        "jobfinder_worker.llm_contracts",
        "jobfinder_worker.company_research",
        "jobfinder_worker.fetchers",
        "jobfinder_worker.search_runs",
        "jobfinder_worker.mock_sites",
        "jobfinder_worker.bootstrap_ollama",
        "jobfinder_worker.model_eval",
        "jobfinder_desktop",
        "jobfinder_desktop.main",
        "jobfinder_desktop.api_client",
        "jobfinder_desktop.workspace",
        "jobfinder_desktop.settings_dialog",
        "uvicorn",
        "uvicorn.logging",
        "uvicorn.loops",
        "uvicorn.loops.auto",
        "uvicorn.protocols",
        "uvicorn.protocols.http",
        "uvicorn.protocols.http.auto",
        "uvicorn.protocols.websockets",
        "uvicorn.protocols.websockets.auto",
        "uvicorn.lifespan",
        "uvicorn.lifespan.on",
        "sqlalchemy.dialects.sqlite",
        "sqlalchemy.dialects.postgresql",
        "alembic",
        "alembic.command",
        "alembic.config",
    ],
    hookspath=[],
    hooksconfig={},
    runtime_hooks=[],
    excludes=[
        "tkinter",
        "pytest",
        "httpx",
        "anyio",
    ],
    noarchive=False,
    cipher=block_cipher,
)

pyz = PYZ(a.pure, a.zipped_data, cipher=block_cipher)

exe = EXE(
    pyz,
    a.scripts,
    [],
    exclude_binaries=True,
    name="JobFINDER",
    debug=False,
    bootloader_ignore_signals=False,
    strip=False,
    upx=False,
    console=False,
    icon=None,  # TODO: add icon
)

coll = COLLECT(
    exe,
    a.binaries,
    a.zipfiles,
    a.datas,
    strip=False,
    upx=False,
    upx_exclude=[],
    name="JobFINDER",
)