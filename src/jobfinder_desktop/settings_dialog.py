"""Session settings shared with the local web dashboard."""

from PySide6.QtWidgets import (
    QCheckBox,
    QDialog,
    QDialogButtonBox,
    QFormLayout,
    QLabel,
    QLineEdit,
    QMessageBox,
    QSpinBox,
)

from jobfinder_desktop.api_client import ApiClient, ApiClientError


class SettingsDialog(QDialog):
    def __init__(self, parent, api_client: ApiClient) -> None:
        super().__init__(parent)
        self.setWindowTitle("OpenAI settings")
        self.api = api_client
        form = QFormLayout(self)
        try:
            config = self.api.get("/api/v1/ai/settings")
        except ApiClientError:
            form.addRow(QLabel("Start the local API first."))
            return
        self.enabled = QCheckBox("Enable AI for jobs and resume data")
        self.enabled.setChecked(config["enabled"])
        self.model = QLineEdit(config["model"])
        self.limit = QSpinBox()
        self.limit.setRange(0, 100)
        self.limit.setValue(config["job_limit"])
        form.addRow("Endpoint", QLabel(config["base_url"]))
        form.addRow("API key", QLabel("Configured" if config["key_configured"] else "Missing"))
        form.addRow(self.enabled)
        form.addRow("Model", self.model)
        form.addRow("AI jobs per search", self.limit)
        form.addRow(QLabel("Changes last until restart. Set permanent defaults in .env."))
        buttons = QDialogButtonBox(QDialogButtonBox.Save | QDialogButtonBox.Cancel)
        buttons.accepted.connect(self.save)
        buttons.rejected.connect(self.reject)
        form.addRow(buttons)

    def save(self):
        try:
            self.api.put(
                "/api/v1/ai/settings",
                {
                    "enabled": self.enabled.isChecked(),
                    "model": self.model.text().strip(),
                    "job_limit": self.limit.value(),
                },
            )
        except ApiClientError:
            QMessageBox.warning(self, "Settings", "Check the model ID and API connection.")
            return
        self.accept()
