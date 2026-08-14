"""JobFINDER Desktop Application — PySide6-based native desktop UI.

This module provides a cross-platform desktop application that embeds the
FastAPI backend as a background thread and uses SQLite for local-first
storage. The UI is built with PySide6 (Qt6) and provides:

- A split-table job list with sortable columns
- A detail panel for the selected job
- A settings dialog with Ollama model cookbook management
- System tray integration with worker status

Usage:
    python -m jobfinder_desktop.main

Or with environment override:
    JOBFINDER_DESKTOP_MODE=true JOBFINDER_DATABASE_URL=sqlite:///jobfinder.db \
    python -m jobfinder_desktop.main
"""

from __future__ import annotations

from jobfinder_desktop.main import main

__all__ = ["main"]