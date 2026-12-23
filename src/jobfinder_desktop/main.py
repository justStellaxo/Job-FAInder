"""Local Qt window for the same search and resume workflow as /app."""

import socket
import sys
import threading
from pathlib import Path

import uvicorn
from filelock import Timeout
from PySide6.QtCore import QTimer, QUrl
from PySide6.QtGui import QDesktopServices
from PySide6.QtWebEngineWidgets import QWebEngineView
from PySide6.QtWidgets import QApplication, QFileDialog, QMessageBox

from jobfinder_api.__main__ import migrate, workspace_lock
from jobfinder_api.config import settings


def save_download(download):
    filename, _ = QFileDialog.getSaveFileName(
        None, "Save resume", Path(download.suggestedFileName()).name
    )
    if not filename:
        download.cancel()
        return
    download.setDownloadDirectory(str(Path(filename).parent))
    download.setDownloadFileName(Path(filename).name)
    download.accept()


def open_link(request):
    url = request.requestedUrl()
    if request.isUserInitiated() and url.scheme() in {"https", "http"}:
        QDesktopServices.openUrl(url)


def main():
    app = QApplication(sys.argv)
    app.setApplicationName("JobFINDER")
    try:
        with workspace_lock():
            return run_window(app)
    except Timeout:
        QMessageBox.information(
            None, "JobFINDER", "Workspace in use. Close the running API or other window first."
        )
        return 1


def run_window(app):
    host, port = "127.0.0.1", settings.desktop_api_port
    with socket.socket() as listener:
        try:
            listener.bind((host, port))
            migrate()
        except Exception:
            QMessageBox.critical(None, "Startup failed", "Check API port and database access.")
            return 1
        config = uvicorn.Config(
            "jobfinder_api.main:app", host=host, port=port, log_config=None, access_log=False
        )
        server = uvicorn.Server(config)
        thread = threading.Thread(target=server.run, kwargs={"sockets": [listener]}, daemon=True)
        thread.start()
        view = QWebEngineView()
        view.resize(1450, 960)
        view.setWindowTitle("JobFINDER")
        view.page().newWindowRequested.connect(open_link)
        view.page().profile().downloadRequested.connect(save_download)
        view.show()

        def ready():
            if server.started:
                view.load(QUrl(f"http://{host}:{port}/app"))
            elif thread.is_alive():
                QTimer.singleShot(100, ready)
            else:
                QMessageBox.critical(view, "JobFINDER", "The local API could not start.")
                app.exit(1)

        QTimer.singleShot(0, ready)
        code = app.exec()
        server.should_exit = True
        thread.join(timeout=5)
        return code


if __name__ == "__main__":
    sys.exit(main())
