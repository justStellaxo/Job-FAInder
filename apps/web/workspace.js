const byId = id => document.getElementById(id);
const filters = ["text-filter", "location-filter", "mode-filter", "fit-filter", "review-filter", "order"];

function handle(action, output = elements.workspaceStatus) {
  return async event => {
    event.preventDefault();
    const button = event.submitter || event.currentTarget;
    button.disabled = true;
    try {
      await action(event);
    } catch (error) {
      output.textContent = error.message;
    } finally {
      button.disabled = false;
    }
  };
}

for (const button of document.querySelectorAll("[data-close]")) {
  button.onclick = () => button.closest("dialog").close();
}

function resetFilters() {
  for (const id of filters) byId(id).value = id === "order" ? "score" : "";
}

function clearDetail(message) {
  state.detailRequest = null;
  state.activeResultId = null;
  elements.detailTitle.textContent = "Select a result";
  elements.detailContent.textContent = message;
  elements.detailScore.textContent = "—";
  elements.detailScore.className = "score-chip muted";
}

function applyFilters() {
  renderResults();
  const visible = filteredResults();
  if (!visible.length) clearDetail("No matching jobs.");
  else if (!visible.some(row => row.id === state.activeResultId)) {
    loadResultDetail(visible[0].id).catch(error => updateStatus(error.message));
  }
}
filters.forEach(id => byId(id).addEventListener("input", applyFilters));
byId("reset-filters").onclick = () => { resetFilters(); applyFilters(); };

function showRunStatus(run) {
  state.activeRunId = run.id;
  const count = run.summary_json?.persisted_results ?? run.result_count ?? 0;
  const errors = run.sources.filter(s => s.status === "failed");
  const sourceInfo = run.sources.map(s => `${s.source_name}: ${s.status === "completed" ? s.fetched_count : s.status}`).join(" · ");
  const failures = run.summary_json?.llm_failed_jobs || 0;
  const fallback = failures ? ` Local scoring used after ${failures} AI errors.` : "";
  const hint = run.error_message || (errors.length ? "Check unavailable boards and retry." :
    run.status === "completed" && !count ? "No openings. Check IDs or add another board." : "");
  updateStatus(`Run ${run.status}. ${count} jobs. ${sourceInfo}. ${hint}${fallback}`);
  const busy = ["running", "queued"].includes(run.status);
  elements.runSearchButton.disabled = busy;
  byId("cancel-run").hidden = !busy;
  byId("retry-run").hidden = !["failed", "partial", "cancelled", "pending"].includes(run.status);
}

function leaveRun() {
  stopRunPolling();
  state.polling = null;
  state.activeRunId = null;
  state.tracking = false;
  state.results = [];
  byId("tracker").textContent = "Applications";
  byId("cancel-run").hidden = byId("retry-run").hidden = true;
  elements.runSearchButton.disabled = false;
  clearDetail("Select a job to see its details.");
  resetFilters();
  renderResults();
  renderRuns();
}

async function openRun(run) {
  leaveRun();
  elements.profileSelect.value = run.search_profile_id;
  renderProfileSummary();
  showRunStatus(run);
  if (["running", "queued"].includes(run.status)) await pollRun(run.id);
  else await loadResults(run.id);
}

async function selectProfile() {
  renderProfileSummary();
  const latest = state.runs.find(run => run.search_profile_id === selectedProfile()?.id);
  if (latest) return openRun(latest);
  leaveRun();
  updateStatus(selectedProfile() ? "Profile ready. Select sources and run a search." : "Create a profile to start.");
}
elements.profileSelect.onchange = handle(selectProfile);
byId("tracker").onclick = handle(async () => {
  if (!selectedProfile()) throw new Error("Choose a profile first.");
  if (state.tracking) return selectProfile();
  leaveRun();
  await loadResults(null);
  updateStatus("Applications · latest copy of each saved, shortlisted or applied job for this profile.");
});
byId("cancel-run").onclick = handle(async () => {
  const id = state.activeRunId;
  await fetchJson(`/api/v1/search-runs/${id}/cancel`, {method: "POST"});
  await pollRun(id);
});
byId("retry-run").onclick = handle(async () => {
  const run = state.runs.find(r => r.id === state.activeRunId);
  if (run.status === "partial") {
    const failed = run.sources.filter(s => s.status === "failed").map(s => s.source_name);
    if (failed.some(name => !state.sources.some(s => s.source_name === name))) {
      throw new Error("A board was removed. Check Live boards and start a new search.");
    }
    sourceCheckboxes.forEach(box => { box.checked = failed.includes(box.value); });
    return runSearch();
  }
  await fetchJson(`/api/v1/search-runs/${run.id}/execute`, {method: "POST"});
  await pollRun(run.id);
});

const boardPreview = byId("board-preview");
function chooseBoard(id, value) {
  const spec = state.providers.find(p => p.id === id);
  byId("board-provider").value = id;
  const field = byId("board-id");
  field.closest("label").hidden = field.disabled = spec.feed;
  field.value = value || spec.example;
  field.maxLength = Math.min(50, 63 - id.length);
  byId("board-hint").textContent = spec.hint;
  boardPreview.textContent = "";
}
byId("board-provider").onchange = event => chooseBoard(event.target.value);
byId("portal-filter").oninput = renderExternalLinks;
function renderBoards() {
  byId("board-list").innerHTML = state.boards.map(board => `
    <div class="panel-heading">
      <div><strong>${escapeHtml(board.name)}</strong><br>
      <small>${board.count} jobs · last success ${formatDate(board.last_success)}</small></div>
      <button type="button" data-remove="${escapeHtml(board.name)}" class="ghost-button danger">Remove</button>
    </div>`).join("") || "No boards saved yet.";
  byId("board-list").querySelectorAll("button").forEach(button => {
    button.onclick = handle(async () => {
      await fetchJson(`/api/v1/boards/${encodeURIComponent(button.dataset.remove)}`, {method: "DELETE"});
      await loadSources();
      renderBoards();
      boardPreview.textContent = "Board removed. Previous results are preserved.";
    }, boardPreview);
  });
}
byId("boards-button").onclick = handle(async () => {
  state.boards = await fetchJson("/api/v1/boards");
  boardPreview.textContent = "";
  renderBoards();
  byId("boards-dialog").showModal();
});
document.querySelectorAll("[data-example]").forEach(button => {
  button.onclick = () => {
    chooseBoard(...button.dataset.example.split(":"));
    boardPreview.textContent = "Preview this feed or save it for future searches.";
  };
});
byId("boards-form").onsubmit = handle(async event => {
  const save = event.submitter.id === "board-save";
  boardPreview.textContent = "Checking public board…";
  const body = JSON.stringify({provider: byId("board-provider").value, slug: byId("board-id").value.trim()});
  const board = await fetchJson(`/api/v1/boards/preview?save=${save}`, {method: "POST", body});
  boardPreview.innerHTML = `<b>${escapeHtml(board.name)} · ${board.count} jobs${save ? " · saved" : ""}</b>` +
    (board.count ? board.examples.map(job => `<p><a href="${safeLink(job.url)}" target="_blank" rel="noreferrer">${escapeHtml(job.title)} · ${escapeHtml(job.location)}</a></p>`).join("") :
      "<p>No open positions returned. Check the company ID.</p>");
  if (save) {
    await loadSources();
    renderBoards();
  }
}, boardPreview);

const editor = byId("edit-form");
const profileFields = ["target_titles", "preferred_locations", "required_skills", "preferred_languages", "blacklisted_companies"];
byId("edit-profile").onclick = handle(() => {
  const p = selectedProfile();
  if (!p) throw new Error("Create a profile first.");
  editor.elements.name.value = p.name;
  editor.elements.salary_min.value = p.salary_min ?? "";
  for (const field of profileFields) editor.elements[field].value = p[field].join(", ");
  editor.elements.mode.value = p.remote_preferences.length === 1 && p.remote_preferences.includes("remote")
    ? "remote" : p.remote_preferences.length && !p.remote_preferences.includes("remote") ? "onsite" : "both";
  editor.querySelector("output").textContent = "";
  byId("profile-dialog").showModal();
});
editor.onsubmit = handle(async () => {
  const payload = {name: editor.elements.name.value.trim(), remote_preferences: remotePreferences(editor.elements.mode.value)};
  payload.salary_min = editor.elements.salary_min.value ? editor.elements.salary_min.valueAsNumber : null;
  if (selectedProfile().salary_max != null && payload.salary_min > selectedProfile().salary_max) {
    throw new Error("Minimum salary exceeds the profile maximum.");
  }
  for (const field of profileFields) payload[field] = parseList(editor.elements[field].value);
  await fetchJson(`/api/v1/search-profiles/${selectedProfile().id}`, {method: "PATCH", body: JSON.stringify(payload)});
  await loadProfiles();
  byId("profile-dialog").close();
  updateStatus("Profile updated. Run a new search to use the new criteria.");
}, editor.querySelector("output"));
byId("delete-profile").onclick = handle(async () => {
  if (!confirm("Delete this profile, its searches, notes and drafts? Uploaded resumes stay in the library.")) return;
  await fetchJson(`/api/v1/search-profiles/${selectedProfile().id}`, {method: "DELETE"});
  location.reload();
}, editor.querySelector("output"));

const librarySelect = byId("library-select");
const libraryMessage = byId("library-message");
async function showFacts() {
  const id = librarySelect.value;
  const path = `/api/v1/resumes/${id}`;
  const [resume, facts, analysis] = await Promise.all([fetchJson(path), fetchJson(`${path}/facts`), fetchJson(`${path}/analysis`)]);
  if (librarySelect.value !== id) return;
  byId("resume-text").textContent = resume.raw_text;
  byId("analysis-mode").textContent = `Last analysis: ${analysis.llm_model || analysis.parser_mode || "not analysed"}. Reanalysis adds new evidence and keeps existing corrections.`;
  const list = byId("fact-list");
  list.innerHTML = "";
  for (const fact of facts) {
    const form = document.createElement("form");
    form.className = "fact";
    form.innerHTML = `<label><input type="checkbox" name="confirmed" ${fact.user_confirmed ? "checked" : ""}> ${escapeHtml(fact.fact_type)}</label>
      <input class="control" aria-label="Fact" name="value" required maxlength="255" ${fact.fact_type !== "skill" ? "readonly" : ""} value="${escapeHtml(fact.fact_value)}">
      <button class="secondary-button">Save</button><small>Source: ${escapeHtml(fact.source_text)} · ${fact.source_start}–${fact.source_end}</small>`;
    form.onsubmit = handle(async () => {
      const body = JSON.stringify({value: form.elements.value.value, confirmed: form.elements.confirmed.checked});
      await fetchJson(`${path}/facts/${fact.id}`, {method: "PATCH", body});
      await showFacts();
      libraryMessage.textContent = "Fact saved.";
    }, libraryMessage);
    list.append(form);
  }
  libraryMessage.textContent = facts.length ? "" : "No facts found. Check the text or try another model.";
}
byId("library-button").onclick = handle(async () => {
  if (!state.resumes.length) throw new Error("Select a file and create a profile or attach a resume first.");
  librarySelect.innerHTML = state.resumes.map(r => `<option value="${r.id}">${escapeHtml(r.original_filename)} · ${formatDate(r.created_at)}</option>`).join("");
  librarySelect.value = selectedResume()?.id || state.resumes[0].id;
  await showFacts();
  byId("library-dialog").showModal();
});
librarySelect.onchange = handle(showFacts, libraryMessage);
byId("analyse-again").onclick = handle(async () => {
  if (!(await confirmResumeAI("resume text"))) return;
  libraryMessage.textContent = "Analysing…";
  await fetchJson(`/api/v1/resumes/${librarySelect.value}/parse?refresh=true`, {method: "POST"});
  await showFacts();
}, libraryMessage);
byId("delete-resume").onclick = handle(async () => {
  const prompt = byId("confirm-remove");
  prompt.returnValue = "";
  prompt.showModal();
  await new Promise(resolve => prompt.addEventListener("close", resolve, {once: true}));
  if (prompt.returnValue !== "delete") return;
  await fetchJson(`/api/v1/resumes/${librarySelect.value}`, {method: "DELETE"});
  location.reload();
}, libraryMessage);

bootstrap();
