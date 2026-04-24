const state = {
  profiles: [],
  runs: [],
  activeRunId: null,
  activeResultId: null,
  results: [],
};

const elements = {
  profileSelect: document.getElementById("profile-select"),
  profileSummary: document.getElementById("profile-summary"),
  workspaceStatus: document.getElementById("workspace-status"),
  runSearchButton: document.getElementById("run-search-button"),
  profileForm: document.getElementById("profile-form"),
  profileNameInput: document.getElementById("profile-name-input"),
  profileTitlesInput: document.getElementById("profile-titles-input"),
  profileSkillsInput: document.getElementById("profile-skills-input"),
  profileLocationsInput: document.getElementById("profile-locations-input"),
  runsTableBody: document.getElementById("runs-table-body"),
  resultsList: document.getElementById("results-list"),
  detailTitle: document.getElementById("detail-title"),
  detailContent: document.getElementById("detail-content"),
  fitFilter: document.getElementById("fit-filter"),
  reviewFilter: document.getElementById("review-filter"),
  metricRuns: document.getElementById("metric-runs"),
  metricResults: document.getElementById("metric-results"),
  metricShortlisted: document.getElementById("metric-shortlisted"),
  savedBoard: document.getElementById("saved-board"),
  shortlistedBoard: document.getElementById("shortlisted-board"),
  ignoredBoard: document.getElementById("ignored-board"),
};

const sourceCheckboxes = Array.from(document.querySelectorAll(".source-grid input[type='checkbox']"));

async function fetchJson(url, options = {}) {
  const response = await fetch(url, {
    headers: { "Content-Type": "application/json" },
    ...options,
  });
  if (!response.ok) {
    const message = await response.text();
    throw new Error(message || `Request failed: ${response.status}`);
  }
  return response.json();
}

function formatDate(value) {
  if (!value) return "n/a";
  return new Intl.DateTimeFormat(undefined, {
    dateStyle: "medium",
    timeStyle: "short",
  }).format(new Date(value));
}

function escapeHtml(value) {
  return value
    .replaceAll("&", "&amp;")
    .replaceAll("<", "&lt;")
    .replaceAll(">", "&gt;")
    .replaceAll('"', "&quot;");
}

function reviewClass(value) {
  return `review-pill review-${value || "unreviewed"}`;
}

function fitClass(value) {
  return `fit-pill fit-${value || "low"}`;
}

function selectedSources() {
  return sourceCheckboxes.filter((checkbox) => checkbox.checked).map((checkbox) => checkbox.value);
}

function selectedProfile() {
  return state.profiles.find((profile) => profile.id === elements.profileSelect.value) || null;
}

function parseList(value) {
  return value
    .split(",")
    .map((item) => item.trim())
    .filter(Boolean);
}

function renderProfileSummary() {
  const profile = selectedProfile();
  if (!profile) {
    elements.profileSummary.innerHTML = "";
    return;
  }
  const chips = [
    ...profile.target_titles.map((value) => `Title: ${value}`),
    ...profile.required_skills.map((value) => `Must-have: ${value}`),
    ...profile.preferred_locations.map((value) => `Location: ${value}`),
  ];
  elements.profileSummary.innerHTML = chips
    .slice(0, 8)
    .map((value) => `<span class="chip">${escapeHtml(value)}</span>`)
    .join("");
}

function updateMetrics() {
  elements.metricRuns.textContent = String(state.runs.length);
  elements.metricResults.textContent = String(state.results.length);
  elements.metricShortlisted.textContent = String(
    state.results.filter((result) => result.review_status === "shortlisted").length,
  );
}

function renderRuns() {
  if (!state.runs.length) {
    elements.runsTableBody.innerHTML =
      "<tr><td colspan='5'>No runs yet. Trigger the first search from the workspace.</td></tr>";
    return;
  }

  elements.runsTableBody.innerHTML = state.runs
    .map((run) => {
      const resultCount = run.summary_json?.persisted_results ?? 0;
      const profile = state.profiles.find((item) => item.id === run.search_profile_id);
      return `
        <tr>
          <td>${escapeHtml(profile?.name || run.search_profile_id)}</td>
          <td><span class="${reviewClass(run.status)}">${escapeHtml(run.status)}</span></td>
          <td>${escapeHtml(formatDate(run.started_at))}</td>
          <td>${escapeHtml(String(resultCount))}</td>
          <td><button class="ghost-button" data-run-open="${run.id}">Open</button></td>
        </tr>
      `;
    })
    .join("");

  for (const button of elements.runsTableBody.querySelectorAll("[data-run-open]")) {
    button.addEventListener("click", async () => {
      await loadResults(button.dataset.runOpen);
    });
  }
}

function filteredResults() {
  return state.results.filter((result) => {
    if (elements.fitFilter.value && result.fit_band !== elements.fitFilter.value) {
      return false;
    }
    if (elements.reviewFilter.value && result.review_status !== elements.reviewFilter.value) {
      return false;
    }
    return true;
  });
}

function renderResults() {
  const results = filteredResults();
  if (!results.length) {
    elements.resultsList.className = "result-list empty-state";
    elements.resultsList.innerHTML = "No results match the current filters.";
    return;
  }

  elements.resultsList.className = "result-list";
  elements.resultsList.innerHTML = results
    .map((result) => {
      const activeClass = result.id === state.activeResultId ? "active" : "";
      return `
        <article class="result-card ${activeClass}" data-result-id="${result.id}">
          <div class="result-topline">
            <div>
              <h3>${escapeHtml(result.title)}</h3>
              <div class="result-meta">${escapeHtml(result.company_name)} · ${escapeHtml(result.location_raw)}</div>
            </div>
            <div>
              <span class="${fitClass(result.fit_band)}">${escapeHtml(result.fit_band)} · ${escapeHtml(String(result.final_score))}</span>
            </div>
          </div>
          <p>${escapeHtml(result.fit_explanation_summary || "No explanation available.")}</p>
          <div class="result-meta">
            ${escapeHtml(result.source_name)} · ${escapeHtml(result.company_domain || "company context pending")}
          </div>
        </article>
      `;
    })
    .join("");

  for (const card of elements.resultsList.querySelectorAll("[data-result-id]")) {
    card.addEventListener("click", async () => {
      await loadResultDetail(card.dataset.resultId);
    });
  }
}

function renderBoardColumn(target, results, emptyMessage) {
  if (!results.length) {
    target.className = "board-column empty-state";
    target.innerHTML = emptyMessage;
    return;
  }
  target.className = "board-column";
  target.innerHTML = results
    .map(
      (result) => `
        <article class="board-card">
          <header>
            <div>
              <h4>${escapeHtml(result.title)}</h4>
              <div class="result-meta">${escapeHtml(result.company_name)}</div>
            </div>
            <span class="${fitClass(result.fit_band)}">${escapeHtml(result.fit_band)}</span>
          </header>
          <p>${escapeHtml(result.location_raw)}</p>
          <button class="ghost-button" data-board-open="${result.id}">Open</button>
        </article>
      `,
    )
    .join("");

  for (const button of target.querySelectorAll("[data-board-open]")) {
    button.addEventListener("click", async () => {
      await loadResultDetail(button.dataset.boardOpen);
    });
  }
}

async function renderBoard() {
  const [saved, shortlisted, ignored] = await Promise.all([
    fetchJson("/api/v1/jobs?review_status=saved"),
    fetchJson("/api/v1/jobs?review_status=shortlisted"),
    fetchJson("/api/v1/jobs?review_status=ignored"),
  ]);

  renderBoardColumn(elements.savedBoard, saved, "No saved jobs yet.");
  renderBoardColumn(elements.shortlistedBoard, shortlisted, "No shortlisted jobs yet.");
  renderBoardColumn(elements.ignoredBoard, ignored, "No ignored jobs yet.");
}

async function loadProfiles() {
  state.profiles = await fetchJson("/api/v1/search-profiles");
  elements.profileSelect.innerHTML = state.profiles
    .map((profile) => `<option value="${profile.id}">${escapeHtml(profile.name)}</option>`)
    .join("");
  elements.profileSelect.disabled = state.profiles.length === 0;
  renderProfileSummary();
}

async function loadRuns() {
  state.runs = await fetchJson("/api/v1/search-runs");
  renderRuns();
}

async function loadResults(runId) {
  state.activeRunId = runId;
  state.results = await fetchJson(`/api/v1/search-runs/${runId}/results`);
  state.activeResultId = state.results[0]?.id || null;
  renderResults();
  updateMetrics();
  if (state.activeResultId) {
    await loadResultDetail(state.activeResultId);
  } else {
    elements.detailTitle.textContent = "Select a result";
    elements.detailContent.className = "detail-content empty-state";
    elements.detailContent.textContent = "This run has no persisted results.";
  }
}

async function updateReviewStatus(resultId, statusValue) {
  const noteField = document.getElementById("review-note");
  const payload = JSON.stringify({ note: noteField?.value?.trim() || null });
  await fetchJson(`/api/v1/results/${resultId}/${statusValue}`, {
    method: "POST",
    body: payload,
  });
  if (state.activeRunId) {
    await loadResults(state.activeRunId);
  }
  await renderBoard();
}

async function loadResultDetail(resultId) {
  const result = await fetchJson(`/api/v1/jobs/${resultId}`);
  state.activeResultId = resultId;
  renderResults();

  const company = result.company_id ? await fetchJson(`/api/v1/companies/${result.company_id}`) : null;
  const evidenceMarkup = (result.evidence_items || [])
    .map(
      (item) => `
        <article class="evidence-card">
          <strong>${escapeHtml(item.title || item.evidence_kind)}</strong>
          <p>${escapeHtml(item.snippet)}</p>
          <a href="${escapeHtml(item.source_url)}" target="_blank" rel="noreferrer">Open source</a>
        </article>
      `,
    )
    .join("");

  const relationshipMarkup = company
    ? [...company.outgoing_relationships, ...company.incoming_relationships]
        .map(
          (relationship) => `
            <li>
              ${escapeHtml(relationship.from_company_name)} → ${escapeHtml(relationship.to_company_name)}
              (${escapeHtml(relationship.relationship_type)}, ${Math.round(relationship.confidence * 100)}%)
            </li>
          `,
        )
        .join("") || "<li>No confirmed relationships.</li>"
    : "<li>No company record linked yet.</li>";

  elements.detailTitle.textContent = result.title;
  elements.detailContent.className = "detail-content";
  elements.detailContent.innerHTML = `
    <div class="detail-actions">
      <div>
        <div class="detail-subtle">${escapeHtml(result.company_name)} · ${escapeHtml(result.location_raw)}</div>
        <div class="detail-subtle">${escapeHtml(result.source_name)} · ${escapeHtml(result.remote_type)}</div>
      </div>
      <div class="detail-metadata">
        <span class="${fitClass(result.fit_band)}">${escapeHtml(result.fit_band)} · ${escapeHtml(String(result.final_score))}</span>
        <span class="${reviewClass(result.review_status)}">${escapeHtml(result.review_status)}</span>
      </div>
    </div>

    <section class="detail-grid">
      <section>
        <h3>Fit explanation</h3>
        <p>${escapeHtml(result.fit_explanation_summary || "No explanation available.")}</p>
        <p><strong>Strengths:</strong> ${escapeHtml((result.matching_skills || []).join(", ") || "none")}</p>
        <p><strong>Gaps:</strong> ${escapeHtml((result.missing_skills || []).join(", ") || "none")}</p>
        <p><strong>Reasons:</strong> ${escapeHtml((result.reasons || []).join(" "))}</p>
      </section>
      <section>
        <h3>Company context</h3>
        <p>${escapeHtml(result.company_summary || company?.summary || "No company summary available.")}</p>
        <p><strong>Domain:</strong> ${escapeHtml(result.company_domain || company?.product_domain || "n/a")}</p>
        <p><strong>HQ:</strong> ${escapeHtml(result.company_headquarters || company?.headquarters || "n/a")}</p>
        <p><strong>Relationship:</strong> ${escapeHtml(result.company_relationship_summary || "No confirmed relationship.")}</p>
        <ul>${relationshipMarkup}</ul>
      </section>
    </section>

    <section>
      <h3>Evidence</h3>
      <div class="evidence-list">${evidenceMarkup || "<p>No evidence captured.</p>"}</div>
    </section>

    <section>
      <h3>Review</h3>
      <textarea id="review-note" class="notes-field" placeholder="Add manual review notes...">${escapeHtml(result.review_notes || "")}</textarea>
      <div class="action-row">
        <button class="secondary-button" data-review-action="save">Save</button>
        <button class="primary-button" data-review-action="shortlist">Shortlist</button>
        <button class="ghost-button" data-review-action="ignore">Ignore</button>
      </div>
    </section>
  `;

  for (const button of elements.detailContent.querySelectorAll("[data-review-action]")) {
    button.addEventListener("click", async () => {
      await updateReviewStatus(resultId, button.dataset.reviewAction);
    });
  }
}

async function runSearch() {
  const profile = selectedProfile();
  if (!profile) {
    elements.workspaceStatus.textContent = "Create a search profile before running a search.";
    return;
  }
  const sources = selectedSources();
  if (!sources.length) {
    elements.workspaceStatus.textContent = "Select at least one source.";
    return;
  }

  elements.workspaceStatus.textContent = "Creating and executing search run...";
  elements.runSearchButton.disabled = true;
  try {
    const run = await fetchJson("/api/v1/search-runs", {
      method: "POST",
      body: JSON.stringify({
        search_profile_id: profile.id,
        source_names: sources,
      }),
    });
    const executed = await fetchJson(`/api/v1/search-runs/${run.id}/execute`, {
      method: "POST",
    });
    elements.workspaceStatus.textContent = `Run ${executed.status}. Results persisted: ${
      executed.summary_json?.persisted_results ?? 0
    }.`;
    await loadRuns();
    await loadResults(run.id);
    await renderBoard();
  } catch (error) {
    elements.workspaceStatus.textContent = `Search failed: ${error.message}`;
  } finally {
    elements.runSearchButton.disabled = false;
  }
}

async function createProfile(event) {
  event.preventDefault();
  const name = elements.profileNameInput.value.trim();
  const requiredSkills = parseList(elements.profileSkillsInput.value);
  if (!name || !requiredSkills.length) {
    elements.workspaceStatus.textContent = "Profile name and required skills are required.";
    return;
  }

  elements.workspaceStatus.textContent = "Creating search profile...";
  try {
    const profile = await fetchJson("/api/v1/search-profiles", {
      method: "POST",
      body: JSON.stringify({
        name,
        target_titles: parseList(elements.profileTitlesInput.value),
        required_skills: requiredSkills,
        preferred_locations: parseList(elements.profileLocationsInput.value),
        remote_preferences: ["remote", "hybrid"],
        preferred_languages: ["english"],
      }),
    });
    await loadProfiles();
    elements.profileSelect.value = profile.id;
    renderProfileSummary();
    elements.workspaceStatus.textContent = "Profile created.";
  } catch (error) {
    elements.workspaceStatus.textContent = `Profile creation failed: ${error.message}`;
  }
}

async function bootstrap() {
  try {
    await loadProfiles();
    await loadRuns();
    const firstRun = state.runs[0];
    if (firstRun) {
      await loadResults(firstRun.id);
    } else {
      state.results = [];
      renderResults();
      updateMetrics();
    }
    await renderBoard();
    elements.workspaceStatus.textContent = "Workspace ready.";
  } catch (error) {
    elements.workspaceStatus.textContent = `Failed to load workspace: ${error.message}`;
  }
}

elements.profileSelect.addEventListener("change", renderProfileSummary);
elements.profileForm.addEventListener("submit", createProfile);
elements.fitFilter.addEventListener("change", renderResults);
elements.reviewFilter.addEventListener("change", renderResults);
elements.runSearchButton.addEventListener("click", runSearch);

bootstrap();
