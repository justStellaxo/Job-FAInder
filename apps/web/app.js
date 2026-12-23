const state = {
  ai: null,
  profiles: [],
  resumes: [],
  runs: [],
  sources: [],
  externalLinks: [],
  activeRunId: null,
  activeResultId: null,
  results: [],
  activeEnhancementRun: null,
  detailActionError: "",
  runPollTimer: null,
};

const elements = {
  profileSelect: document.getElementById("profile-select"),
  resumeSelect: document.getElementById("resume-select"),
  profileSummary: document.getElementById("profile-summary"),
  resumeSummary: document.getElementById("resume-summary"),
  workspaceStatus: document.getElementById("workspace-status"),
  runSearchButton: document.getElementById("run-search-button"),
  profileForm: document.getElementById("profile-form"),
  profileTitlesInput: document.getElementById("profile-titles-input"),
  profileLevelInput: document.getElementById("profile-level-input"),
  profileLocationsInput: document.getElementById("profile-locations-input"),
  profileWorkModeInput: document.getElementById("profile-work-mode-input"),
  resumeFileInput: document.getElementById("resume-file-input"),
  attachResumeButton: document.getElementById("attach-resume-button"),
  runsList: document.getElementById("runs-list"),
  resultsTableBody: document.getElementById("results-table-body"),
  resultCount: document.getElementById("result-count"),
  detailTitle: document.getElementById("detail-title"),
  detailScore: document.getElementById("detail-score"),
  detailContent: document.getElementById("detail-content"),
  fitFilter: document.getElementById("fit-filter"),
  reviewFilter: document.getElementById("review-filter"),
  sourceGrid: document.getElementById("source-grid"),
  externalLinksList: document.getElementById("external-links-list"),
};

let sourceCheckboxes = Array.from(document.querySelectorAll(".source-grid input[type='checkbox']"));

async function fetchJson(url, options = {}) {
  const response = await fetch(url, {
    headers: { "Content-Type": "application/json" },
    ...options,
  });
  if (!response.ok) {
    const message = await readErrorMessage(response);
    throw new Error(message || `Request failed: ${response.status}`);
  }
  return response.json();
}

async function fetchFormJson(url, formData) {
  const response = await fetch(url, {
    method: "POST",
    body: formData,
  });
  if (!response.ok) {
    const message = await readErrorMessage(response);
    throw new Error(message || `Request failed: ${response.status}`);
  }
  return response.json();
}

async function readErrorMessage(response) {
  const fallback = `Request failed: ${response.status}`;
  const text = await response.text();
  if (!text) return fallback;
  try {
    const parsed = JSON.parse(text);
    const detail = parsed.detail || parsed.message || parsed.error;
    if (Array.isArray(detail)) {
      return detail
        .map((item) => item.msg || item.message || item.detail || JSON.stringify(item))
        .join("; ");
    }
    if (detail && typeof detail === "object") return JSON.stringify(detail);
    return detail || fallback;
  } catch {
    return text;
  }
}

function escapeHtml(value) {
  return String(value ?? "")
    .replaceAll("&", "&amp;")
    .replaceAll("<", "&lt;")
    .replaceAll(">", "&gt;")
    .replaceAll('"', "&quot;");
}

function formatDate(value) {
  if (!value) return "n/a";
  return new Intl.DateTimeFormat(undefined, {
    dateStyle: "medium",
    timeStyle: "short",
  }).format(new Date(value));
}

function parseList(value) {
  return String(value || "")
    .split(",")
    .map((item) => item.trim())
    .filter(Boolean);
}

function selectedSources() {
  return sourceCheckboxes.filter((checkbox) => checkbox.checked).map((checkbox) => checkbox.value);
}

function terminalRunStatus(status) {
  return ["completed", "partial", "failed", "cancelled"].includes(status);
}

function selectedProfile() {
  return state.profiles.find((profile) => profile.id === elements.profileSelect.value) || null;
}

function selectedResume() {
  const profile = selectedProfile();
  if (!profile?.active_resume_id) return null;
  return state.resumes.find((resume) => resume.id === profile.active_resume_id) || null;
}

function profileResumeIds(profile) {
  const ids = new Set();
  for (const field of ["resume_ids", "linked_resume_ids"]) {
    for (const id of profile?.[field] || []) ids.add(id);
  }
  for (const resume of profile?.resumes || []) {
    if (typeof resume === "string") ids.add(resume);
    if (resume?.id) ids.add(resume.id);
  }
  return ids;
}

function isResumeLinkedToProfile(resume, profile) {
  if (!resume || !profile) return false;
  if (profileResumeIds(profile).has(resume.id)) return true;
  if ([resume.profile_id, resume.search_profile_id].includes(profile.id)) return true;
  for (const field of ["profile_ids", "search_profile_ids", "linked_profile_ids"]) {
    if ((resume[field] || []).includes(profile.id)) return true;
  }
  for (const linkedProfile of resume.profiles || []) {
    if (linkedProfile === profile.id || linkedProfile?.id === profile.id) return true;
  }
  return false;
}

function isGlobalResume(resume) {
  return resume?.is_global === true || resume?.global === true || resume?.scope === "global";
}

function resumeStateLabels(resume, profile) {
  const labels = [];
  if (profile?.active_resume_id === resume?.id) labels.push("active");
  if (isResumeLinkedToProfile(resume, profile)) labels.push("linked");
  if (isGlobalResume(resume)) labels.push("global");
  return labels.length ? labels : ["available"];
}

function fitClass(value) {
  return `score-chip ${value || "low"}`;
}

function reviewClass(value) {
  return `status-chip ${value || "unreviewed"}`;
}

function updateStatus(message) {
  elements.workspaceStatus.textContent = message;
}

function setDetailActionError(message) {
  state.detailActionError = message || "";
  const slot = elements.detailContent.querySelector("[data-detail-action-error]");
  if (slot) {
    slot.innerHTML = state.detailActionError
      ? `<div class="action-error" role="alert">${escapeHtml(state.detailActionError)}</div>`
      : "";
  }
}

function renderDetailActionError() {
  return `<div data-detail-action-error>${
    state.detailActionError
      ? `<div class="action-error" role="alert">${escapeHtml(state.detailActionError)}</div>`
      : ""
  }</div>`;
}

function setButtonBusy(button, busy, busyText = "Working...") {
  if (!button) return;
  if (busy) {
    button.dataset.originalText = button.dataset.originalText || button.textContent.trim();
    button.textContent = busyText;
    button.disabled = true;
    return;
  }
  button.textContent = button.dataset.originalText || button.textContent;
  delete button.dataset.originalText;
  button.disabled = false;
}

function setButtonsDisabled(buttons, disabled) {
  for (const button of buttons) {
    button.disabled = disabled;
  }
}

function inferredSkills(title, level) {
  const text = `${title} ${level}`.toLowerCase();
  const skills = [];
  for (const skill of ["python", "fastapi", "postgresql", "sql", "docker", "kubernetes", "redis"]) {
    if (text.includes(skill)) skills.push(skill);
  }
  return skills.length ? skills : ["python"];
}

function remotePreferences(mode) {
  if (mode === "remote") return ["remote"];
  if (mode === "onsite") return ["onsite", "hybrid"];
  return ["remote", "hybrid", "onsite"];
}

function renderProfileSummary() {
  const profile = selectedProfile();
  if (!profile) {
    elements.profileSummary.innerHTML = "<span class='chip'>No profile selected</span>";
    elements.resumeSummary.innerHTML = "<span class='chip'>No active resume</span>";
    return;
  }

  const chips = [
    ...profile.target_titles.map((value) => `Title: ${value}`),
    ...profile.preferred_locations.map((value) => `Location: ${value}`),
    ...profile.remote_preferences.map((value) => `Mode: ${value}`),
    ...profile.required_skills.map((value) => `Skill: ${value}`),
  ];
  elements.profileSummary.innerHTML = chips
    .slice(0, 10)
    .map((value) => `<span class="chip">${escapeHtml(value)}</span>`)
    .join("");

  const resume = selectedResume();
  if (resume) {
    const labels = resumeStateLabels(resume, profile).join(", ");
    elements.resumeSummary.innerHTML = `
      <span class="chip">Profile active resume: ${escapeHtml(resume.original_filename)}</span>
      <span class="chip">State: ${escapeHtml(labels)}</span>
    `;
  } else if (profile.active_resume_id) {
    elements.resumeSummary.innerHTML = `
      <span class="chip">Profile active resume id: ${escapeHtml(profile.active_resume_id)}</span>
      <span class="chip">Resume record not loaded</span>
    `;
  } else {
    elements.resumeSummary.innerHTML =
      "<span class='chip'>No active resume for this profile</span><span class='chip'>Search uses profile criteria only</span>";
  }
  renderResumeOptions();
  loadExternalLinksForSelectedProfile();
}

function renderResumeOptions() {
  const profile = selectedProfile();
  if (!state.resumes.length) {
    elements.resumeSelect.innerHTML = "<option value=''>No stored resumes</option>";
    elements.resumeSelect.disabled = true;
    return;
  }
  const activeId = profile?.active_resume_id || "";
  const activeResumeIsStored = state.resumes.some((resume) => resume.id === activeId);
  elements.resumeSelect.innerHTML = [
    "<option value=''>No active resume for this profile</option>",
    activeId && !activeResumeIsStored
      ? `<option value="${escapeHtml(activeId)}">Current active resume (${escapeHtml(activeId)})</option>`
      : "",
    ...state.resumes.map(
      (resume) =>
        `<option value="${escapeHtml(resume.id)}">${escapeHtml(resume.original_filename)} (${escapeHtml(
          resumeStateLabels(resume, profile).join(", "),
        )})</option>`,
    ),
  ].join("");
  elements.resumeSelect.value = activeId;
  elements.resumeSelect.disabled = !profile;
}

function renderRuns() {
  if (!state.runs.length) {
    elements.runsList.className = "runs-list empty-state";
    elements.runsList.innerHTML = "No search runs yet.";
    return;
  }

  elements.runsList.className = "runs-list";
  elements.runsList.innerHTML = state.runs
    .map((run) => {
      const profile = state.profiles.find((item) => item.id === run.search_profile_id);
      const count = run.summary_json?.persisted_results ?? 0;
      const active = run.id === state.activeRunId ? "active" : "";
      return `
        <button class="run-row ${active}" data-run-open="${escapeHtml(run.id)}">
          <span>
            <strong>${escapeHtml(profile?.name || run.search_profile_id)}</strong>
            <small>${escapeHtml(formatDate(run.started_at))}</small>
          </span>
          <span class="status-chip ${escapeHtml(run.status)}">${escapeHtml(run.status)}</span>
          <span>${escapeHtml(count)} jobs</span>
        </button>
      `;
    })
    .join("");

  for (const button of elements.runsList.querySelectorAll("[data-run-open]")) {
    button.addEventListener("click", async () => {
      await loadResults(button.dataset.runOpen);
    });
  }
}

function renderSources() {
  if (!state.sources.length) return;
  const live = state.sources.some((source) => source.live && source.status === "available");
  document.getElementById("source-mode").textContent = live
    ? "Live sources selected. Demo sources use sample jobs."
    : "Demo jobs only. For real vacancies, use the external links below or configure company boards in .env.";
  elements.sourceGrid.innerHTML = state.sources
    .map((source) => {
      const available = source.status === "available";
      const checked = available && source.live === live;
      const status = !available ? source.status : source.live ? "live" : "demo";
      return `
        <label title="${escapeHtml(source.description)}">
          <input type="checkbox" value="${escapeHtml(source.source_name)}" ${checked ? "checked" : ""} ${available ? "" : "disabled"} />
          ${escapeHtml(source.source_name)}
          <small>${escapeHtml(status)}</small>
        </label>
      `;
    })
    .join("");
  sourceCheckboxes = Array.from(elements.sourceGrid.querySelectorAll("input[type='checkbox']"));
}

function renderExternalLinks() {
  if (!state.externalLinks.length) {
    elements.externalLinksList.className = "external-links-list empty-state";
    elements.externalLinksList.textContent = selectedProfile()
      ? "No external platform links available."
      : "Select a profile.";
    return;
  }
  elements.externalLinksList.className = "external-links-list";
  elements.externalLinksList.innerHTML = state.externalLinks
    .map(
      (provider) => `
        <a class="external-link-row" href="${escapeHtml(provider.url)}" target="_blank" rel="noreferrer">
          <span>
            <strong>${escapeHtml(provider.name)}</strong>
            <small>${escapeHtml(provider.note)}</small>
          </span>
          <span class="source-chip">${escapeHtml(provider.integration_type)}</span>
        </a>
      `,
    )
    .join("");
}

function filteredResults() {
  return state.results.filter((result) => {
    if (elements.fitFilter.value && result.fit_band !== elements.fitFilter.value) return false;
    if (elements.reviewFilter.value && result.review_status !== elements.reviewFilter.value) return false;
    return true;
  });
}

function renderResults() {
  const results = filteredResults();
  elements.resultCount.textContent = `${results.length} results`;

  if (!results.length) {
    elements.resultsTableBody.innerHTML = `
      <tr>
        <td colspan="7" class="empty-row">No jobs match the current filters.</td>
      </tr>
    `;
    return;
  }

  elements.resultsTableBody.innerHTML = results
    .map((result) => {
      const active = result.id === state.activeResultId ? "active" : "";
      return `
        <tr class="${active}" data-result-id="${escapeHtml(result.id)}">
          <td><span class="${fitClass(result.fit_band)}">${escapeHtml(Math.round(result.final_score))}</span></td>
          <td>
            <span class="job-cell">
              <strong>${escapeHtml(result.title)}</strong>
              <small>${escapeHtml(result.company_name)}</small>
            </span>
          </td>
          <td>${escapeHtml(result.location_raw)}</td>
          <td>${escapeHtml((result.matching_skills || []).slice(0, 3).join(", ") || "none")}</td>
          <td>${escapeHtml((result.missing_skills || []).slice(0, 3).join(", ") || "none")}</td>
          <td><span class="${reviewClass(result.review_status)}">${escapeHtml(result.review_status)}</span></td>
          <td><span class="source-chip">${escapeHtml(result.source_name)}</span></td>
        </tr>
      `;
    })
    .join("");

  for (const row of elements.resultsTableBody.querySelectorAll("[data-result-id]")) {
    row.addEventListener("click", async () => {
      await loadResultDetail(row.dataset.resultId);
    });
  }
}

async function loadProfiles() {
  state.profiles = await fetchJson("/api/v1/search-profiles");
  elements.profileSelect.innerHTML = state.profiles
    .map((profile) => `<option value="${escapeHtml(profile.id)}">${escapeHtml(profile.name)}</option>`)
    .join("");
  elements.profileSelect.disabled = state.profiles.length === 0;
  renderProfileSummary();
}

async function loadResumes() {
  state.resumes = await fetchJson("/api/v1/resumes");
  renderProfileSummary();
}

async function loadRuns() {
  state.runs = await fetchJson("/api/v1/search-runs");
  renderRuns();
}

async function loadSources() {
  try {
    state.sources = await fetchJson("/api/v1/sources");
    renderSources();
  } catch (error) {
    updateStatus(`Source metadata failed to load: ${error.message}`);
  }
}

async function loadExternalLinksForSelectedProfile() {
  const profile = selectedProfile();
  if (!profile) {
    state.externalLinks = [];
    renderExternalLinks();
    return;
  }
  try {
    state.externalLinks = await fetchJson(
      `/api/v1/search-profiles/${profile.id}/external-search-links`,
    );
    renderExternalLinks();
  } catch (error) {
    state.externalLinks = [];
    renderExternalLinks();
    updateStatus(`External platform links failed to load: ${error.message}`);
  }
}

async function loadResults(runId) {
  state.activeRunId = runId;
  state.results = await fetchJson(`/api/v1/search-runs/${runId}/results`);
  state.activeResultId = state.results[0]?.id || null;
  renderRuns();
  renderResults();
  if (state.activeResultId) {
    await loadResultDetail(state.activeResultId);
  } else {
    elements.detailTitle.textContent = "Select a result";
    elements.detailScore.textContent = "n/a";
    elements.detailScore.className = "score-chip muted";
    elements.detailContent.className = "detail-content empty-state";
    elements.detailContent.textContent = "This run has no persisted results.";
  }
}

function stopRunPolling() {
  if (state.runPollTimer) {
    clearTimeout(state.runPollTimer);
    state.runPollTimer = null;
  }
}

async function pollRun(runId) {
  stopRunPolling();
  try {
    const status = await fetchJson(`/api/v1/search-runs/${runId}/status`);
    const persisted = status.summary_json?.persisted_results ?? status.result_count ?? 0;
    const failures = status.summary_json?.llm_failed_jobs || 0;
    const fallback = failures ? ` Local scoring used after ${failures} AI errors.` : "";
    updateStatus(`Run ${status.status}. ${persisted} jobs.${fallback}`);
    await loadRuns();
    if (terminalRunStatus(status.status)) {
      await loadResults(runId);
    }
    if (!terminalRunStatus(status.status)) {
      state.runPollTimer = setTimeout(() => {
        pollRun(runId);
      }, 1500);
    }
  } catch (error) {
    updateStatus(`Run status refresh failed: ${error.message}`);
  }
}

async function readResumeFile() {
  const file = elements.resumeFileInput.files?.[0];
  if (!file) return null;
  if (!(await confirmResumeAI("resume text"))) throw new Error("Resume upload cancelled.");
  const extension = file.name.toLowerCase().split(".").pop();
  const isTextResume = ["txt", "md", "text"].includes(extension);
  let resume;
  if (isTextResume) {
    const rawText = await file.text();
    if (!rawText.trim()) {
      throw new Error("Resume file is empty.");
    }
    resume = await fetchJson("/api/v1/resumes", {
      method: "POST",
      body: JSON.stringify({
        original_filename: file.name,
        content_type: file.type || "text/plain",
        raw_text: rawText,
      }),
    });
  } else {
    const formData = new FormData();
    formData.append("file", file);
    resume = await fetchFormJson("/api/v1/resumes/upload", formData);
  }
  await fetchJson(`/api/v1/resumes/${resume.id}/parse`, { method: "POST" });
  await loadResumes();
  return resume;
}

async function createProfile(event) {
  event.preventDefault();
  const title = elements.profileTitlesInput.value.trim();
  const level = elements.profileLevelInput.value.trim();
  const locations = parseList(elements.profileLocationsInput.value);
  const mode = elements.profileWorkModeInput.value;
  if (!title) {
    updateStatus("Job title is required.");
    return;
  }

  updateStatus("Creating profile and saving resume...");
  try {
    const resume = await readResumeFile();
    const targetTitles = [level, title].filter(Boolean).join(" ");
    const name = `${targetTitles} ${locations[0] || "search"} ${new Date().toISOString()}`;
    let profile;

    if (resume) {
      profile = await fetchJson("/api/v1/search-profiles/from-resume", {
        method: "POST",
        body: JSON.stringify({
          resume_id: resume.id,
          name,
          target_titles: [targetTitles],
          preferred_locations: locations,
          remote_preferences: remotePreferences(mode),
        }),
      });
    } else {
      profile = await fetchJson("/api/v1/search-profiles", {
        method: "POST",
        body: JSON.stringify({
          name,
          target_titles: [targetTitles],
          required_skills: inferredSkills(title, level),
          preferred_locations: locations,
          remote_preferences: remotePreferences(mode),
          preferred_languages: ["english"],
        }),
      });
    }

    await loadProfiles();
    await loadResumes();
    elements.profileSelect.value = profile.id;
    renderProfileSummary();
    updateStatus(resume ? "Profile created from resume." : "Profile created from setup.");
  } catch (error) {
    updateStatus(`Profile creation failed: ${error.message}`);
  }
}

async function attachResumeToProfile() {
  const profile = selectedProfile();
  if (!profile) {
    updateStatus("Select a profile before attaching a resume.");
    return;
  }
  if (!elements.resumeFileInput.files?.length) {
    updateStatus("Choose a resume file first.");
    return;
  }

  elements.attachResumeButton.disabled = true;
  updateStatus("Attaching resume to selected profile...");
  try {
    const resume = await readResumeFile();
    await fetchJson(`/api/v1/search-profiles/${profile.id}/resumes/${resume.id}`, {
      method: "POST",
    });
    const updated = await fetchJson(`/api/v1/search-profiles/${profile.id}/active-resume`, {
      method: "PATCH",
      body: JSON.stringify({ resume_id: resume.id }),
    });
    await loadProfiles();
    elements.profileSelect.value = updated.id;
    await loadResumes();
    renderProfileSummary();
    updateStatus("Resume attached and set active.");
  } catch (error) {
    updateStatus(`Resume attach failed: ${error.message}`);
  } finally {
    elements.attachResumeButton.disabled = false;
  }
}

async function changeActiveResume() {
  const profile = selectedProfile();
  if (!profile) return;
  elements.resumeSelect.disabled = true;
  try {
    const updated = await fetchJson(`/api/v1/search-profiles/${profile.id}/active-resume`, {
      method: "PATCH",
      body: JSON.stringify({ resume_id: elements.resumeSelect.value || null }),
    });
    await loadProfiles();
    elements.profileSelect.value = updated.id;
    renderProfileSummary();
    updateStatus(
      elements.resumeSelect.value
        ? "Active resume for this profile updated."
        : "Active resume cleared; searches will use profile criteria only.",
    );
  } catch (error) {
    updateStatus(`Active resume update failed: ${error.message}`);
    renderProfileSummary();
  } finally {
    elements.resumeSelect.disabled = !selectedProfile();
  }
}

async function runSearch() {
  const profile = selectedProfile();
  if (!profile) {
    updateStatus("Create or select a profile before running a search.");
    return;
  }
  const sources = selectedSources();
  if (!sources.length) {
    updateStatus("Select at least one source.");
    return;
  }

  elements.runSearchButton.disabled = true;
  updateStatus("Creating and executing search run...");
  try {
    const run = await fetchJson("/api/v1/search-runs", {
      method: "POST",
      body: JSON.stringify({
        search_profile_id: profile.id,
        resume_id: profile.active_resume_id || undefined,
        source_names: sources,
      }),
    });
    const executed = await fetchJson(`/api/v1/search-runs/${run.id}/execute`, { method: "POST" });
    updateStatus(`Run ${executed.status}. Waiting for results...`);
    await loadRuns();
    await pollRun(run.id);
  } catch (error) {
    updateStatus(`Search failed: ${error.message}`);
  } finally {
    elements.runSearchButton.disabled = false;
  }
}

async function updateReviewStatus(resultId, statusValue) {
  const noteField = document.getElementById("review-note");
  try {
    setDetailActionError("");
    await fetchJson(`/api/v1/results/${resultId}/${statusValue}`, {
      method: "POST",
      body: JSON.stringify({ note: noteField?.value?.trim() || null }),
    });
    if (state.activeRunId) {
      await loadResults(state.activeRunId);
    }
    updateStatus(`Review marked ${statusValue}.`);
  } catch (error) {
    const message = `Review update failed: ${error.message}`;
    setDetailActionError(message);
    updateStatus(message);
    throw error;
  }
}

function renderMatch(match) {
  if (!match) return "<p class='empty-note'>No resume match is linked to this result.</p>";
  const rows = (match.requirement_matches || [])
    .map(
      (item) => `
        <tr>
          <td>${escapeHtml(item.requirement_type)}</td>
          <td>${escapeHtml(item.requirement_text)}</td>
          <td><span class="status-chip ${escapeHtml(item.match_status)}">${escapeHtml(item.match_status)}</span></td>
          <td>${escapeHtml(item.evidence_text || "none")}</td>
        </tr>
      `,
    )
    .join("");
  return `
    <p>${escapeHtml(match.summary || "Resume match calculated from parsed facts.")}</p>
    <table class="mini-table">
      <thead><tr><th>Type</th><th>Requirement</th><th>Status</th><th>Evidence</th></tr></thead>
      <tbody>${rows || "<tr><td colspan='4'>No requirement rows.</td></tr>"}</tbody>
    </table>
  `;
}

function renderCompanyContext(result, company) {
  const locations = (company?.locations || [])
    .map(
      (location) => `
        <article class="evidence-row">
          <strong>${escapeHtml(location.location_name)}</strong>
          <span>${escapeHtml(location.evidence_text || location.location_scope)}</span>
        </article>
      `,
    )
    .join("");
  const claims = [...(company?.evidence_claims || []), ...(result.evidence_claims || [])]
    .slice(0, 6)
    .map(
      (claim) => `
        <article class="evidence-row">
          <strong>${escapeHtml(claim.claim_type)}: ${escapeHtml(claim.claim_subject)}</strong>
          <span>${escapeHtml(claim.claim_text)}</span>
        </article>
      `,
    )
    .join("");
  return `
    <div class="detail-card">
      <h3>Company and location context</h3>
      <p>${escapeHtml(result.company_summary || company?.summary || "No company summary available.")}</p>
      <div class="key-value">
        <span>Domain</span><strong>${escapeHtml(result.company_domain || company?.product_domain || "n/a")}</strong>
        <span>HQ</span><strong>${escapeHtml(result.company_headquarters || company?.headquarters || "n/a")}</strong>
        <span>Role location</span><strong>${escapeHtml(result.location_raw || "n/a")}</strong>
      </div>
      <div class="evidence-list">${locations || "<p class='empty-note'>No location-specific record yet.</p>"}</div>
      <div class="evidence-list">${claims || "<p class='empty-note'>No scoped company claims yet.</p>"}</div>
    </div>
  `;
}

function renderEvidence(result) {
  const items = (result.evidence_items || [])
    .map(
      (item) => `
        <article class="evidence-row">
          <strong>${escapeHtml(item.title || item.evidence_kind)}</strong>
          <span>${escapeHtml(item.snippet)}</span>
          <a href="${escapeHtml(item.source_url)}" target="_blank" rel="noreferrer">Open source</a>
        </article>
      `,
    )
    .join("");
  return `
    <div class="detail-card">
      <h3>Source evidence</h3>
      <div class="evidence-list">${items || "<p class='empty-note'>No evidence captured.</p>"}</div>
    </div>
  `;
}

function renderEnhancement(run) {
  if (!run) {
    return `
    <div class="detail-card">
      <h3>Resume enhancement</h3>
      ${renderDetailActionError()}
      <p class="empty-note">Create an enhancement run to extract truthful resume edits for this job.</p>
      <button class="secondary-button" data-enhancement-create="true">Create enhancement run</button>
    </div>
    `;
  }

  const suggestions = (run.suggestions || [])
    .map(
      (suggestion) => `
        <article class="suggestion-card">
          <div>
            <strong>${escapeHtml(suggestion.requirement_text)}</strong>
            <span class="status-chip ${escapeHtml(suggestion.truthfulness_status)}">
              ${escapeHtml(suggestion.truthfulness_status)}
            </span>
          </div>
          <p>${escapeHtml(suggestion.suggested_text)}</p>
          <small>${escapeHtml(suggestion.reason)}</small>
          <div class="action-row">
            <button class="secondary-button" data-suggestion-id="${escapeHtml(suggestion.id)}" data-decision="approved" ${suggestion.truthfulness_status === "unsupported_do_not_claim" ? "disabled" : ""}>
              Approve
            </button>
            <span>${escapeHtml(suggestion.user_decision)}</span>
            <button class="ghost-button" data-suggestion-id="${escapeHtml(suggestion.id)}" data-decision="rejected">
              Reject
            </button>
          </div>
        </article>
      `,
    )
    .join("");
  const drafts = (run.drafts || [])
    .map(
      (draft) => `
        <article class="draft-card">
          <div class="draft-head">
            <strong>Draft ${escapeHtml(draft.id.slice(0, 8))}</strong>
            <div class="action-row">
              <a class="ghost-button" href="/api/v1/resume-drafts/${escapeHtml(draft.id)}/export?format=markdown">Markdown</a>
              <a class="ghost-button" href="/api/v1/resume-drafts/${escapeHtml(draft.id)}/export?format=text">Text</a>
            </div>
          </div>
          ${(draft.sections || [])
            .map(
              (section) => `
                <label class="draft-section">
                  <span>${escapeHtml(section.section_name)}</span>
                  <textarea data-draft-section-id="${escapeHtml(section.id)}">${escapeHtml(section.section_text)}</textarea>
                  <button class="secondary-button" data-draft-section-save="${escapeHtml(section.id)}">Save section</button>
                </label>
              `,
            )
            .join("")}
        </article>
      `,
    )
    .join("");
  return `
    <div class="detail-card">
      <div class="card-head">
        <h3>Resume enhancement</h3>
        <button class="secondary-button" data-draft-create="${escapeHtml(run.id)}">Create draft</button>
      </div>
      ${renderDetailActionError()}
      <p>${escapeHtml(run.summary || "Suggestions are constrained to parsed resume facts.")}</p>
      <div class="suggestion-list">${suggestions || "<p class='empty-note'>No suggestions generated.</p>"}</div>
      <div class="draft-list">${drafts}</div>
    </div>
  `;
}

async function refreshEnhancementRun(runId) {
  state.activeEnhancementRun = await fetchJson(`/api/v1/resume-enhancement-runs/${runId}`);
  await loadResultDetail(state.activeResultId, state.activeEnhancementRun);
}

async function loadResultDetail(resultId, existingRun = null) {
  if (state.activeResultId !== resultId) {
    state.detailActionError = "";
  }
  const result = await fetchJson(`/api/v1/jobs/${resultId}`);
  const company = result.company_id ? await fetchJson(`/api/v1/companies/${result.company_id}`) : null;
  state.activeResultId = resultId;
  state.activeEnhancementRun = existingRun;
  renderResults();

  elements.detailTitle.textContent = result.title;
  elements.detailScore.textContent = `${Math.round(result.final_score)} ${result.fit_band}`;
  elements.detailScore.className = fitClass(result.fit_band);
  elements.detailContent.className = "detail-content";
  elements.detailContent.innerHTML = `
    <section class="detail-card">
      <div class="detail-actions">
        <div>
          <h3>${escapeHtml(result.company_name)}</h3>
          <p>${escapeHtml(result.location_raw)} - ${escapeHtml(result.remote_type)}</p>
        </div>
        <div class="action-row">
          <button class="secondary-button" data-review-action="save">Save</button>
          <button class="primary-button" data-review-action="shortlist">Shortlist</button>
          <button class="ghost-button" data-review-action="ignore">Ignore</button>
        </div>
      </div>
      <p>${escapeHtml(result.fit_explanation_summary || "No fit explanation available.")}</p>
      <a href="${escapeHtml(result.canonical_url)}" target="_blank" rel="noreferrer">Open job posting</a>
      <p>${escapeHtml(result.llm_validation_status === "validated" ? `Extracted with ${result.llm_model}` : "Local scoring")}</p>
      <textarea id="review-note" class="notes-field" placeholder="Manual review notes">${escapeHtml(
        result.review_notes || "",
      )}</textarea>
    </section>

    <section class="detail-card">
      <h3>Resume match</h3>
      ${renderMatch(result.resume_match)}
    </section>

    ${renderEnhancement(state.activeEnhancementRun)}
    ${renderCompanyContext(result, company)}
    ${renderEvidence(result)}
  `;

  for (const button of elements.detailContent.querySelectorAll("[data-review-action]")) {
    button.addEventListener("click", async () => {
      const reviewButtons = elements.detailContent.querySelectorAll("[data-review-action]");
      setButtonsDisabled(reviewButtons, true);
      try {
        await updateReviewStatus(resultId, button.dataset.reviewAction);
      } catch {
        setButtonsDisabled(reviewButtons, false);
      }
    });
  }

  const createButton = elements.detailContent.querySelector("[data-enhancement-create]");
  if (createButton) {
    createButton.addEventListener("click", async () => {
      setButtonBusy(createButton, true, "Creating...");
      setDetailActionError("");
      updateStatus("Creating resume enhancement run...");
      try {
        if (!(await confirmResumeAI("resume facts and job details"))) {
          throw new Error("Resume enhancement cancelled.");
        }
        const run = await fetchJson(`/api/v1/jobs/${resultId}/resume-enhancement-runs`, {
          method: "POST",
          body: JSON.stringify({ resume_id: result.resume_match?.resume_id || null }),
        });
        updateStatus("Resume enhancement run created.");
        await refreshEnhancementRun(run.id);
      } catch (error) {
        const message = `Enhancement run failed: ${error.message}`;
        setDetailActionError(message);
        updateStatus(message);
        setButtonBusy(createButton, false);
      }
    });
  }

  for (const button of elements.detailContent.querySelectorAll("[data-suggestion-id]")) {
    button.addEventListener("click", async () => {
      const cardButtons = button.closest(".suggestion-card")?.querySelectorAll("button") || [button];
      setButtonsDisabled(cardButtons, true);
      setDetailActionError("");
      updateStatus(`${button.dataset.decision === "approved" ? "Approving" : "Rejecting"} suggestion...`);
      try {
        await fetchJson(`/api/v1/resume-enhancement-suggestions/${button.dataset.suggestionId}`, {
          method: "PATCH",
          body: JSON.stringify({ user_decision: button.dataset.decision }),
        });
        updateStatus(`Suggestion ${button.dataset.decision}.`);
        await refreshEnhancementRun(state.activeEnhancementRun.id);
      } catch (error) {
        const message = `Suggestion update failed: ${error.message}`;
        setDetailActionError(message);
        updateStatus(message);
        setButtonsDisabled(cardButtons, false);
      }
    });
  }

  const draftButton = elements.detailContent.querySelector("[data-draft-create]");
  if (draftButton) {
    draftButton.addEventListener("click", async () => {
      setButtonBusy(draftButton, true, "Creating...");
      setDetailActionError("");
      updateStatus("Creating resume draft...");
      try {
        await fetchJson(`/api/v1/resume-enhancement-runs/${draftButton.dataset.draftCreate}/draft`, {
          method: "POST",
          body: JSON.stringify({ approved_only: true }),
        });
        updateStatus("Resume draft created.");
        await refreshEnhancementRun(draftButton.dataset.draftCreate);
      } catch (error) {
        const message = `Draft generation failed: ${error.message}`;
        setDetailActionError(message);
        updateStatus(message);
        setButtonBusy(draftButton, false);
      }
    });
  }

  for (const button of elements.detailContent.querySelectorAll("[data-draft-section-save]")) {
    button.addEventListener("click", async () => {
      const sectionId = button.dataset.draftSectionSave;
      const textarea = elements.detailContent.querySelector(`[data-draft-section-id="${sectionId}"]`);
      setButtonBusy(button, true, "Saving...");
      setDetailActionError("");
      updateStatus("Saving resume draft section...");
      try {
        await fetchJson(`/api/v1/resume-draft-sections/${sectionId}`, {
          method: "PATCH",
          body: JSON.stringify({ section_text: textarea.value }),
        });
        updateStatus("Resume draft section saved.");
        await refreshEnhancementRun(state.activeEnhancementRun.id);
      } catch (error) {
        const message = `Draft section save failed: ${error.message}`;
        setDetailActionError(message);
        updateStatus(message);
        setButtonBusy(button, false);
      }
    });
  }
}

const aiButton = document.getElementById("ai-settings-button");
const aiDialog = document.getElementById("ai-dialog");
const aiForm = document.getElementById("ai-form");
const aiKey = document.getElementById("ai-key");
const aiFeedback = document.getElementById("ai-feedback");

function showAI(config) {
  state.ai = config;
  aiButton.textContent = !config.enabled ? "AI off" :
    config.key_configured ? `AI: ${config.model}` : "Set up AI";
  document.getElementById("ai-endpoint").textContent = config.base_url;
  document.getElementById("ai-model").value = config.model;
  document.getElementById("ai-enabled").checked = config.enabled;
  document.getElementById("ai-limit").value = config.job_limit;
  aiKey.placeholder = config.key_configured ? "Configured · leave blank to keep" : "Enter API key";
}

async function confirmResumeAI(data) {
  showAI(await fetchJson("/api/v1/ai/settings"));
  return !state.ai.enabled || !state.ai.key_configured ||
    window.confirm(`Send ${data} to ${state.ai.base_url} for ${state.ai.model}? To process locally, cancel and turn AI off.`);
}

aiButton.addEventListener("click", async () => {
  try {
    showAI(await fetchJson("/api/v1/ai/settings"));
    aiFeedback.textContent = "";
    aiDialog.showModal();
  } catch (error) {
    updateStatus(error.message);
  }
});
document.getElementById("ai-close").addEventListener("click", () => aiDialog.close());
aiDialog.addEventListener("close", () => { aiKey.value = ""; });
aiForm.addEventListener("submit", async (event) => {
  event.preventDefault();
  const test = event.submitter?.id === "ai-test";
  const headers = { "Content-Type": "application/json" };
  if (aiKey.value.trim()) headers["X-Jobfinder-Api-Key"] = aiKey.value.trim();
  aiKey.value = "";
  const buttons = aiForm.querySelectorAll("button[type=submit]");
  setButtonsDisabled(buttons, true);
  aiFeedback.textContent = "Applying settings…";
  try {
    showAI(await fetchJson("/api/v1/ai/settings", {
      method: "PUT", headers,
      body: JSON.stringify({
        model: document.getElementById("ai-model").value.trim(),
        enabled: document.getElementById("ai-enabled").checked,
        job_limit: document.getElementById("ai-limit").valueAsNumber,
      }),
    }));
    if (test) {
      aiFeedback.textContent = "Testing connection…";
      await fetchJson("/api/v1/ai/test", { method: "POST" });
    }
    aiFeedback.textContent = test ? "Model responded successfully." : "Settings applied.";
  } catch (error) {
    aiFeedback.textContent = error.message;
  } finally {
    setButtonsDisabled(buttons, false);
  }
});

async function bootstrap() {
  try {
    showAI(await fetchJson("/api/v1/ai/settings"));
    await loadSources();
    await loadResumes();
    await loadProfiles();
    await loadRuns();
    const firstRun = state.runs[0];
    if (firstRun && ["queued", "running"].includes(firstRun.status)) {
      await pollRun(firstRun.id);
      return;
    } else if (firstRun) {
      await loadResults(firstRun.id);
    } else {
      renderResults();
    }
    updateStatus("Workspace ready.");
  } catch (error) {
    updateStatus(`Failed to load workspace: ${error.message}`);
  }
}

elements.profileSelect.addEventListener("change", renderProfileSummary);
elements.resumeSelect.addEventListener("change", changeActiveResume);
elements.profileForm.addEventListener("submit", createProfile);
elements.attachResumeButton.addEventListener("click", attachResumeToProfile);
elements.fitFilter.addEventListener("change", renderResults);
elements.reviewFilter.addEventListener("change", renderResults);
elements.runSearchButton.addEventListener("click", runSearch);

bootstrap();
