"""Main workspace widget — split table + detail panel.

Provides the core job search interface:
- Profile setup bar (title, location, work mode)
- Results table with sortable columns
- Detail panel showing selected job info
- Run search button with status feedback
"""

from __future__ import annotations

from typing import Any

from PySide6.QtCore import Qt, QTimer, Signal
from PySide6.QtWidgets import (
    QComboBox,
    QHBoxLayout,
    QHeaderView,
    QLabel,
    QLineEdit,
    QPushButton,
    QSplitter,
    QTableWidget,
    QTableWidgetItem,
    QTextEdit,
    QVBoxLayout,
    QWidget,
)


class WorkspaceWidget(QWidget):
    """Central workspace with split-table job list and detail panel."""

    results_loaded = Signal(int)

    def __init__(self, api_client: Any, parent: QWidget | None = None) -> None:
        super().__init__(parent)
        self._api = api_client
        self._profiles: list[dict] = []
        self._results: list[dict] = []
        self._runs: list[dict] = []

        self._build_ui()
        self._load_profiles()

    def _build_ui(self) -> None:
        layout = QVBoxLayout(self)
        layout.setContentsMargins(0, 0, 0, 0)

        # --- Setup bar ---
        setup_bar = QWidget()
        setup_layout = QHBoxLayout(setup_bar)
        setup_layout.setContentsMargins(8, 8, 8, 8)

        self._profile_combo = QComboBox()
        self._profile_combo.currentIndexChanged.connect(self._on_profile_changed)
        setup_layout.addWidget(QLabel("Profile:"))
        setup_layout.addWidget(self._profile_combo, stretch=1)

        self._title_input = QLineEdit(placeholderText="Job title")
        setup_layout.addWidget(QLabel("Title:"))
        setup_layout.addWidget(self._title_input)

        self._location_input = QLineEdit(placeholderText="Location")
        setup_layout.addWidget(QLabel("Location:"))
        setup_layout.addWidget(self._location_input)

        self._work_mode_combo = QComboBox()
        self._work_mode_combo.addItems(["both", "remote", "onsite"])
        setup_layout.addWidget(QLabel("Mode:"))
        setup_layout.addWidget(self._work_mode_combo)

        self._search_button = QPushButton("Run Search")
        self._search_button.clicked.connect(self._run_search)
        setup_layout.addWidget(self._search_button)

        layout.addWidget(setup_bar)

        # --- Splitter: table + detail ---
        splitter = QSplitter(Qt.Orientation.Horizontal)

        # Results table
        self._table = QTableWidget(0, 7)
        self._table.setHorizontalHeaderLabels(
            ["Score", "Title", "Company", "Location", "Remote", "Source", "Review"]
        )
        self._table.horizontalHeader().setSectionResizeMode(QHeaderView.ResizeMode.Interactive)
        self._table.horizontalHeader().setStretchLastSection(True)
        self._table.setSelectionBehavior(QTableWidget.SelectionBehavior.SelectRows)
        self._table.setSelectionMode(QTableWidget.SelectionMode.SingleSelection)
        self._table.setSortingEnabled(True)
        self._table.currentCellChanged.connect(self._on_row_changed)
        splitter.addWidget(self._table)

        # Detail panel
        detail_widget = QWidget()
        detail_layout = QVBoxLayout(detail_widget)
        self._detail_title = QLabel("Select a job to view details")
        self._detail_title.setStyleSheet("font-size: 14px; font-weight: bold;")
        detail_layout.addWidget(self._detail_title)

        self._detail_score = QLabel("")
        self._detail_score.setStyleSheet("font-size: 12px; color: #666;")
        detail_layout.addWidget(self._detail_score)

        self._detail_content = QTextEdit()
        self._detail_content.setReadOnly(True)
        detail_layout.addWidget(self._detail_content, stretch=1)

        # Action buttons
        action_bar = QHBoxLayout()
        self._save_button = QPushButton("Save")
        self._save_button.clicked.connect(lambda: self._set_review("saved"))
        self._shortlist_button = QPushButton("Shortlist")
        self._shortlist_button.clicked.connect(lambda: self._set_review("shortlisted"))
        self._ignore_button = QPushButton("Ignore")
        self._ignore_button.clicked.connect(lambda: self._set_review("ignored"))
        action_bar.addWidget(self._save_button)
        action_bar.addWidget(self._shortlist_button)
        action_bar.addWidget(self._ignore_button)
        detail_layout.addLayout(action_bar)

        splitter.addWidget(detail_widget)
        splitter.setSizes([700, 400])
        layout.addWidget(splitter, stretch=1)

        # --- Runs list ---
        runs_bar = QWidget()
        runs_layout = QHBoxLayout(runs_bar)
        runs_layout.setContentsMargins(8, 4, 8, 4)
        self._runs_label = QLabel("No runs yet")
        runs_layout.addWidget(self._runs_label)
        runs_layout.addStretch()
        self._refresh_button = QPushButton("Refresh")
        self._refresh_button.clicked.connect(self.refresh)
        runs_layout.addWidget(self._refresh_button)
        layout.addWidget(runs_bar)

    def refresh(self) -> None:
        """Reload profiles, runs, and results."""
        self._load_profiles()
        self._load_runs()

    def _load_profiles(self) -> None:
        try:
            self._profiles = self._api.get("/api/v1/search-profiles") or []
        except Exception:
            self._profiles = []
        self._profile_combo.clear()
        for p in self._profiles:
            self._profile_combo.addItem(p.get("name", "unknown"), p.get("id"))

    def _on_profile_changed(self, _index: int) -> None:
        if self._profiles:
            p = self._profiles[self._profile_combo.currentIndex()]
            self._title_input.setText(", ".join(p.get("target_titles", [])))
            self._location_input.setText(", ".join(p.get("preferred_locations", [])))

    def _load_runs(self) -> None:
        try:
            self._runs = self._api.get("/api/v1/search-runs") or []
        except Exception:
            self._runs = []
        if self._runs:
            latest = self._runs[0]
            results = latest.get("results", [])
            count = len(results) if isinstance(results, list) else "?"
            self._runs_label.setText(
                f"Latest run: {latest.get('status', '?')} — {count} results"
            )
            self._load_results(latest["id"])
        else:
            self._runs_label.setText("No runs yet")

    def _load_results(self, run_id: str) -> None:
        try:
            results = self._api.get(f"/api/v1/search-runs/{run_id}/results") or []
        except Exception:
            results = []
        self._results = results if isinstance(results, list) else []
        self._populate_table()
        self.results_loaded.emit(len(self._results))

    def _populate_table(self) -> None:
        self._table.setSortingEnabled(False)
        self._table.setRowCount(len(self._results))
        for row, result in enumerate(self._results):
            score = result.get("final_score", 0)
            self._table.setItem(row, 0, QTableWidgetItem(f"{score:.1f}"))
            self._table.setItem(row, 1, QTableWidgetItem(result.get("title", "")))
            self._table.setItem(row, 2, QTableWidgetItem(result.get("company_name", "")))
            self._table.setItem(row, 3, QTableWidgetItem(result.get("location_raw", "")))
            self._table.setItem(row, 4, QTableWidgetItem(result.get("remote_type", "")))
            self._table.setItem(row, 5, QTableWidgetItem(result.get("source_name", "")))
            self._table.setItem(row, 6, QTableWidgetItem(result.get("review_status", "")))
        self._table.setSortingEnabled(True)
        self._table.resizeColumnsToContents()

    def _on_row_changed(self, row: int, _col: int, _prev_row: int, _prev_col: int) -> None:
        if row < 0 or row >= len(self._results):
            self._detail_title.setText("Select a job to view details")
            self._detail_score.setText("")
            self._detail_content.setHtml("")
            return
        result = self._results[row]
        self._detail_title.setText(result.get("title", "Untitled"))
        score = result.get("final_score", 0)
        self._detail_score.setText(
            f"Score: {score:.1f} | Company: {result.get('company_name', '?')}"
        )
        html = self._build_detail_html(result)
        self._detail_content.setHtml(html)

    def _build_detail_html(self, result: dict) -> str:
        sections: list[str] = []
        if result.get("summary"):
            sections.append(f"<h3>Summary</h3><p>{result['summary']}</p>")
        if result.get("required_skills"):
            skills = ", ".join(result["required_skills"])
            sections.append(f"<h3>Required Skills</h3><p>{skills}</p>")
        if result.get("llm_extraction"):
            sections.append(f"<h3>AI Extraction</h3><pre>{result['llm_extraction']}</pre>")
        if result.get("review_notes"):
            sections.append(f"<h3>Notes</h3><p>{result['review_notes']}</p>")
        if not sections:
            sections.append("<p>No additional details available.</p>")
        return "".join(sections)

    def _run_search(self) -> None:
        profile_id = self._profile_combo.currentData()
        if not profile_id:
            return
        titles = [t.strip() for t in self._title_input.text().split(",") if t.strip()]
        locations = [
            loc.strip() for loc in self._location_input.text().split(",") if loc.strip()
        ]
        work_mode = self._work_mode_combo.currentText()

        # Update profile
        try:
            self._api.patch(
                f"/api/v1/search-profiles/{profile_id}",
                {
                    "target_titles": titles,
                    "preferred_locations": locations,
                    "remote_preferences": (
                        [work_mode] if work_mode != "both"
                        else ["remote", "onsite"]
                    ),
                },
            )
        except Exception:
            pass

        # Create search run
        try:
            run = self._api.post(
                "/api/v1/search-runs",
                {
                    "search_profile_id": profile_id,
                    "source_names": ["greenhouse", "lever", "modern-platform"],
                },
            )
            if run and "id" in run:
                self._api.post(f"/api/v1/search-runs/{run['id']}/execute")
                self._runs_label.setText(f"Run started: {run['id'][:8]}...")
                # Poll for results
                QTimer.singleShot(5000, lambda: self._poll_run(run["id"]))
        except Exception as e:
            self._runs_label.setText(f"Search failed: {e}")

    def _poll_run(self, run_id: str, attempts: int = 0) -> None:
        if attempts > 60:
            self._runs_label.setText("Run timed out")
            return
        try:
            status = self._api.get(f"/api/v1/search-runs/{run_id}/status")
            if status and status.get("status") in ("completed", "partial", "failed", "cancelled"):
                self._runs_label.setText(f"Run {status['status']}")
                self._load_results(run_id)
                return
        except Exception:
            pass
        QTimer.singleShot(3000, lambda: self._poll_run(run_id, attempts + 1))

    def _set_review(self, status: str) -> None:
        row = self._table.currentRow()
        if row < 0 or row >= len(self._results):
            return
        result = self._results[row]
        result_id = result.get("id")
        if not result_id:
            return
        try:
            self._api.post(f"/api/v1/results/{result_id}/{status}", {"note": ""})
            result["review_status"] = status
            self._table.setItem(row, 6, QTableWidgetItem(status))
        except Exception as e:
            self._runs_label.setText(f"Review failed: {e}")