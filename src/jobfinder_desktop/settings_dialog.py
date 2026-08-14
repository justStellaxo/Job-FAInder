"""Settings dialog with Ollama model cookbook management.

Provides:
- Connection settings (Ollama host, models)
- Model cookbook tab (list recipes, create custom models, test, delete)
- Source configuration
"""

from __future__ import annotations

from typing import Any

from PySide6.QtCore import Qt
from PySide6.QtWidgets import (
    QDialog,
    QDoubleSpinBox,
    QFormLayout,
    QGroupBox,
    QHBoxLayout,
    QInputDialog,
    QLabel,
    QLineEdit,
    QListWidget,
    QListWidgetItem,
    QMessageBox,
    QPushButton,
    QSpinBox,
    QTabWidget,
    QTextEdit,
    QVBoxLayout,
    QWidget,
)


class SettingsDialog(QDialog):
    """Multi-tab settings dialog for the desktop application."""

    def __init__(self, api_client: Any, parent: QWidget | None = None) -> None:
        super().__init__(parent)
        self._api = api_client
        self.setWindowTitle("JobFINDER Settings")
        self.resize(700, 550)

        layout = QVBoxLayout(self)
        tabs = QTabWidget()
        tabs.addTab(self._build_connection_tab(), "Connection")
        tabs.addTab(self._build_cookbook_tab(), "Model Cookbook")
        tabs.addTab(self._build_sources_tab(), "Sources")
        layout.addWidget(tabs)

        # Close button
        button_bar = QHBoxLayout()
        close_button = QPushButton("Close")
        close_button.clicked.connect(self.accept)
        button_bar.addStretch()
        button_bar.addWidget(close_button)
        layout.addLayout(button_bar)

        # Load initial data
        self._load_ollama_status()

    # ------------------------------------------------------------------
    # Connection tab
    # ------------------------------------------------------------------

    def _build_connection_tab(self) -> QWidget:
        tab = QWidget()
        layout = QFormLayout(tab)

        self._ollama_host_label = QLabel("Checking...")
        layout.addRow("Ollama Host:", self._ollama_host_label)

        self._structured_model_label = QLabel("Checking...")
        layout.addRow("Structured Model:", self._structured_model_label)

        self._reasoning_model_label = QLabel("Checking...")
        layout.addRow("Reasoning Model:", self._reasoning_model_label)

        self._available_models_label = QLabel("Checking...")
        self._available_models_label.setWordWrap(True)
        layout.addRow("Available Models:", self._available_models_label)

        self._running_models_label = QLabel("Checking...")
        self._running_models_label.setWordWrap(True)
        layout.addRow("Running Models:", self._running_models_label)

        refresh_button = QPushButton("Refresh Status")
        refresh_button.clicked.connect(self._load_ollama_status)
        layout.addRow(refresh_button)

        return tab

    def _load_ollama_status(self) -> None:
        try:
            status = self._api.get("/api/v1/ollama/status")
        except Exception as e:
            self._ollama_host_label.setText(f"Error: {e}")
            return

        if not status or not status.get("online"):
            self._ollama_host_label.setText(f"Offline: {status.get('error', 'unknown')}")
            return

        self._ollama_host_label.setText(status.get("host", "?"))
        self._structured_model_label.setText(status.get("structured_model", "?"))
        self._reasoning_model_label.setText(status.get("reasoning_model", "?"))
        models = status.get("available_models", [])
        self._available_models_label.setText(", ".join(models) if models else "none")
        running = status.get("running_models", [])
        self._running_models_label.setText(", ".join(running) if running else "none")

    # ------------------------------------------------------------------
    # Cookbook tab
    # ------------------------------------------------------------------

    def _build_cookbook_tab(self) -> QWidget:
        tab = QWidget()
        layout = QVBoxLayout(tab)

        # Recipe list
        recipe_group = QGroupBox("Predefined Recipes")
        recipe_layout = QVBoxLayout(recipe_group)

        self._recipe_list = QListWidget()
        recipe_layout.addWidget(self._recipe_list)

        recipe_buttons = QHBoxLayout()
        create_from_recipe_button = QPushButton("Create Model from Recipe")
        create_from_recipe_button.clicked.connect(self._create_from_recipe)
        recipe_buttons.addWidget(create_from_recipe_button)

        view_recipe_button = QPushButton("View Recipe Details")
        view_recipe_button.clicked.connect(self._view_recipe)
        recipe_buttons.addWidget(view_recipe_button)

        create_custom_button = QPushButton("Create Custom Model...")
        create_custom_button.clicked.connect(self._create_custom_model)
        recipe_buttons.addWidget(create_custom_button)

        recipe_layout.addLayout(recipe_buttons)
        layout.addWidget(recipe_group)

        # Custom models
        models_group = QGroupBox("Active Custom Models")
        models_layout = QVBoxLayout(models_group)

        self._custom_models_list = QListWidget()
        models_layout.addWidget(self._custom_models_list)

        model_buttons = QHBoxLayout()
        delete_model_button = QPushButton("Delete Model")
        delete_model_button.clicked.connect(self._delete_model)
        model_buttons.addWidget(delete_model_button)

        test_model_button = QPushButton("Test Model...")
        test_model_button.clicked.connect(self._test_model)
        model_buttons.addWidget(test_model_button)

        refresh_models_button = QPushButton("Refresh")
        refresh_models_button.clicked.connect(self._load_custom_models)
        model_buttons.addWidget(refresh_models_button)

        models_layout.addLayout(model_buttons)
        layout.addWidget(models_group)

        # Load recipes
        self._load_recipes()
        self._load_custom_models()

        return tab

    def _load_recipes(self) -> None:
        self._recipe_list.clear()
        try:
            recipes = self._api.get("/api/v1/ollama/recipes") or []
        except Exception:
            return
        for r in recipes:
            item = QListWidgetItem(f"{r['name']} ({r['recipe_id']})")
            item.setData(Qt.ItemDataRole.UserRole, r)
            self._recipe_list.addItem(item)

    def _load_custom_models(self) -> None:
        self._custom_models_list.clear()
        try:
            data = self._api.get("/api/v1/ollama/models") or {}
        except Exception:
            return
        for model_name in data.get("custom_models", []):
            self._custom_models_list.addItem(QListWidgetItem(model_name))

    def _create_from_recipe(self) -> None:
        item = self._recipe_list.currentItem()
        if item is None:
            QMessageBox.warning(self, "No Recipe", "Select a recipe first.")
            return
        recipe = item.data(Qt.ItemDataRole.UserRole)
        recipe_id = recipe["recipe_id"]
        try:
            result = self._api.post(f"/api/v1/ollama/models/from-recipe/{recipe_id}")
            QMessageBox.information(
                self,
                "Model Created",
                f"Created model: {result.get('name', '?')}",
            )
            self._load_custom_models()
        except Exception as e:
            QMessageBox.critical(self, "Error", f"Failed to create model: {e}")

    def _view_recipe(self) -> None:
        item = self._recipe_list.currentItem()
        if item is None:
            return
        recipe = item.data(Qt.ItemDataRole.UserRole)
        try:
            detail = self._api.get(f"/api/v1/ollama/recipes/{recipe['recipe_id']}")
        except Exception as e:
            QMessageBox.critical(self, "Error", f"Failed: {e}")
            return
        text = (
            f"Recipe: {detail.get('name', '?')}\n"
            f"ID: {detail.get('recipe_id', '?')}\n"
            f"Base: {detail.get('base_model', '?')}\n"
            f"Temperature: {detail.get('temperature', '?')}\n"
            f"Context: {detail.get('num_ctx', '?')}\n\n"
            f"System Prompt:\n{detail.get('system_prompt', '')}\n\n"
            f"Modelfile:\n{detail.get('modelfile', '')}"
        )
        dialog = QDialog(self)
        dialog.setWindowTitle(f"Recipe: {detail.get('name', '?')}")
        dialog.resize(600, 500)
        dl = QVBoxLayout(dialog)
        te = QTextEdit()
        te.setReadOnly(True)
        te.setPlainText(text)
        dl.addWidget(te)
        close = QPushButton("Close")
        close.clicked.connect(dialog.accept)
        dl.addWidget(close)
        dialog.exec()

    def _create_custom_model(self) -> None:
        dialog = QDialog(self)
        dialog.setWindowTitle("Create Custom Model")
        dialog.resize(500, 400)
        layout = QFormLayout(dialog)

        name_input = QLineEdit(placeholderText="my-model")
        base_input = QLineEdit(placeholderText="llama3.2")
        system_input = QTextEdit(placeholderText="You are a specialized assistant...")
        temp_input = QDoubleSpinBox()
        temp_input.setRange(0.0, 2.0)
        temp_input.setValue(0.2)
        ctx_input = QSpinBox()
        ctx_input.setRange(1024, 131072)
        ctx_input.setValue(8192)

        layout.addRow("Name:", name_input)
        layout.addRow("Base Model:", base_input)
        layout.addRow("System Prompt:", system_input)
        layout.addRow("Temperature:", temp_input)
        layout.addRow("Context Size:", ctx_input)

        buttons = QHBoxLayout()
        create_button = QPushButton("Create")
        create_button.clicked.connect(dialog.accept)
        cancel_button = QPushButton("Cancel")
        cancel_button.clicked.connect(dialog.reject)
        buttons.addStretch()
        buttons.addWidget(create_button)
        buttons.addWidget(cancel_button)
        layout.addRow(buttons)

        if dialog.exec() != QDialog.DialogCode.Accepted:
            return

        name = name_input.text().strip()
        base = base_input.text().strip()
        system = system_input.toPlainText().strip()
        if not name or not base or not system:
            QMessageBox.warning(
                self, "Missing Fields",
                "Name, base model, and system prompt are required.",
            )
            return

        try:
            result = self._api.post(
                "/api/v1/ollama/models/custom",
                {
                    "name": name,
                    "base_model": base,
                    "system_prompt": system,
                    "temperature": temp_input.value(),
                    "num_ctx": ctx_input.value(),
                },
            )
            QMessageBox.information(self, "Created", f"Model created: {result.get('name', '?')}")
            self._load_custom_models()
        except Exception as e:
            QMessageBox.critical(self, "Error", f"Failed: {e}")

    def _delete_model(self) -> None:
        item = self._custom_models_list.currentItem()
        if item is None:
            QMessageBox.warning(self, "No Model", "Select a model to delete.")
            return
        model_name = item.text()
        reply = QMessageBox.question(
            self,
            "Delete Model",
            f"Delete '{model_name}'? This cannot be undone.",
        )
        if reply != QMessageBox.StandardButton.Yes:
            return
        try:
            self._api.delete(f"/api/v1/ollama/models/{model_name}")
            self._load_custom_models()
        except Exception as e:
            QMessageBox.critical(self, "Error", f"Failed: {e}")

    def _test_model(self) -> None:
        item = self._custom_models_list.currentItem()
        if item is None:
            QMessageBox.warning(self, "No Model", "Select a model to test.")
            return
        model_name = item.text()
        prompt, ok = QInputDialog.getText(
            self,
            f"Test {model_name}",
            "Enter a test prompt:",
        )
        if not ok or not prompt.strip():
            return
        try:
            result = self._api.post(
                f"/api/v1/ollama/models/{model_name}/test",
                {"prompt": prompt},
            )
            if result.get("success"):
                QMessageBox.information(
                    self,
                    "Test Result",
                    f"Response:\n{result.get('response', '(empty)')}",
                )
            else:
                QMessageBox.warning(
                    self,
                    "Test Failed",
                    f"Error: {result.get('error', 'unknown')}",
                )
        except Exception as e:
            QMessageBox.critical(self, "Error", f"Failed: {e}")

    # ------------------------------------------------------------------
    # Sources tab
    # ------------------------------------------------------------------

    def _build_sources_tab(self) -> QWidget:
        tab = QWidget()
        layout = QFormLayout(tab)

        self._greenhouse_input = QLineEdit(placeholderText="company1,company2")
        layout.addRow("Greenhouse Board Tokens:", self._greenhouse_input)

        self._lever_input = QLineEdit(placeholderText="company1,company2")
        layout.addRow("Lever Site Names:", self._lever_input)

        self._careers_input = QLineEdit(placeholderText="https://example.com/careers")
        layout.addRow("Company Careers URLs:", self._careers_input)

        self._brave_key_input = QLineEdit(placeholderText="Brave API Key")
        self._brave_key_input.setEchoMode(QLineEdit.EchoMode.Password)
        layout.addRow("Brave Search API Key:", self._brave_key_input)

        info_label = QLabel(
            "These settings are read from environment variables on startup.\n"
            "Changes here are informational only — restart the app to apply."
        )
        info_label.setWordWrap(True)
        layout.addRow(info_label)

        return tab