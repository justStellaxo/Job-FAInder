"""JobFINDER Desktop Application — main entry point.

Launches an embedded FastAPI server in a background thread and opens
a PySide6 main window with the split-table job workspace.
"""

from __future__ import annotations

import os
import sys
import threading
from pathlib import Path

# Set desktop mode defaults before importing app modules
os.environ.setdefault("JOBFINDER_DESKTOP_MODE", "true")
os.environ.setdefault(
    "JOBFINDER_DATABASE_URL",
    f"sqlite:///{Path.home() / '.jobfinder' / 'jobfinder.db'}",
)
os.environ.setdefault("JOBFINDER_OLLAMA_RUNTIME_ENABLED", "true")


def _ensure_data_dir() -> None:
    db_path = Path(os.environ["JOBFINDER_DATABASE_URL"].replace("sqlite:///", ""))
    db_path.parent.mkdir(parents=True, exist_ok=True)


def _run_migrations() -> None:
    """Apply Alembic migrations to the local SQLite database."""
    from alembic.config import Config

    from alembic import command

    config = Config("alembic.ini")
    config.set_main_option("sqlalchemy.url", os.environ["JOBFINDER_DATABASE_URL"])
    command.upgrade(config, "head")


def _start_api_server(port: int = 8001) -> threading.Thread:
    """Start the FastAPI server in a background daemon thread."""
    import uvicorn

    thread = threading.Thread(
        target=lambda: uvicorn.run(
            "jobfinder_api.main:app",
            host="127.0.0.1",
            port=port,
            log_level="warning",
        ),
        daemon=True,
    )
    thread.start()
    return thread


def main() -> None:
    """Entry point for the desktop application."""
    _ensure_data_dir()
    _run_migrations()

    # Start embedded API server
    api_port = int(os.environ.get("JOBFINDER_DESKTOP_API_PORT", "8001"))
    _start_api_server(port=api_port)

    # Import PySide6 after server is starting
    from PySide6.QtGui import QAction, QKeySequence
    from PySide6.QtWidgets import (
        QApplication,
        QMainWindow,
        QMessageBox,
        QStatusBar,
    )

    from jobfinder_desktop.api_client import ApiClient
    from jobfinder_desktop.settings_dialog import SettingsDialog
    from jobfinder_desktop.workspace import WorkspaceWidget

    def _open_settings(parent, api_client) -> None:
        dialog = SettingsDialog(parent=parent, api_client=api_client)
        dialog.exec()

    def _show_about(parent) -> None:
        QMessageBox.about(
            parent,
            "About JobFINDER",
            (
                "<h3>JobFINDER</h3>"
                "<p>Local-first, AI-assisted job search operations platform.</p>"
                "<p>Powered by Ollama + FastAPI + PySide6.</p>"
                "<p>Not an auto-apply system. Resume-aware job research "
                "workstation.</p>"
            ),
        )

    app = QApplication(sys.argv)
    app.setApplicationName("JobFINDER")
    app.setOrganizationName("JobFINDER")

    # Main window
    window = QMainWindow()
    window.setWindowTitle("JobFINDER — Resume-aware Job Search")
    window.resize(1400, 900)

    # Central workspace widget
    api_client = ApiClient(base_url=f"http://127.0.0.1:{api_port}")
    workspace = WorkspaceWidget(api_client=api_client)

    # Menu bar
    menubar = window.menuBar()
    file_menu = menubar.addMenu("&File")

    settings_action = QAction("&Settings...", window)
    settings_action.setShortcut(QKeySequence("Ctrl+,"))
    settings_action.triggered.connect(lambda: _open_settings(window, api_client))
    file_menu.addAction(settings_action)

    quit_action = QAction("&Quit", window)
    quit_action.setShortcut(QKeySequence("Ctrl+Q"))
    quit_action.triggered.connect(window.close)
    file_menu.addAction(quit_action)

    view_menu = menubar.addMenu("&View")
    refresh_action = QAction("&Refresh", window)
    refresh_action.setShortcut(QKeySequence("F5"))
    refresh_action.triggered.connect(workspace.refresh)
    view_menu.addAction(refresh_action)

    help_menu = menubar.addMenu("&Help")
    about_action = QAction("&About", window)
    about_action.triggered.connect(lambda: _show_about(window))
    help_menu.addAction(about_action)

    # Status bar
    status_bar = QStatusBar()
    window.setStatusBar(status_bar)
    status_bar.showMessage("Connecting to local API...")

    # Check API health
    def _check_health() -> None:
        try:
            health = api_client.get("/health")
            if health:
                status_bar.showMessage(f"API ready — {health.get('status', 'unknown')}")
                workspace.refresh()
            else:
                status_bar.showMessage("API not responding")
        except Exception:
            status_bar.showMessage("API connection failed — is Ollama running?")

    # Delayed health check to give the server time to start
    from PySide6.QtCore import QTimer

    QTimer.singleShot(2000, _check_health)

    window.setCentralWidget(workspace)
    window.show()

    sys.exit(app.exec())


if __name__ == "__main__":
    main()