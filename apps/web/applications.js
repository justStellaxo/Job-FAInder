// A single card owns the reviewed document and any live browser session.
const deck = byId("deck");
const message = byId("deck-message");
const contact = byId("contact");
const consent = byId("send-consent");
const browserApi = "/api/v1/applications/browser";
let cards = [], position = 0, preparedDraft, browserId, deckBusy = false;
let deckResume, deckRun, candidates;

function postJson(path, data) {
  return fetchJson(path, {method: "POST", body: JSON.stringify(data)});
}

function deckAction(action) {
  return async event => {
    event.preventDefault();
    if (deckBusy || browserId) return;
    deckBusy = true;
    byId("deck-card").inert = byId("deck-setup").inert = true;
    try {
      await action();
    } catch (error) {
      message.textContent = error.message;
    } finally {
      deckBusy = false;
      byId("deck-card").inert = byId("deck-setup").inert = false;
    }
  };
}

function closeDeck() {
  if (deckBusy || browserId) return;
  deck.close();
  contact.reset();
  cards = [];
  preparedDraft = null;
  byId("deck-text").textContent = "";
  byId("deck-suggestions").replaceChildren();
  if (deckRun && deckRun === state.activeRunId) {
    loadResults(deckRun, state.activeResultId).catch(error => updateStatus(error.message));
  }
}
deck.oncancel = event => { event.preventDefault(); closeDeck(); };
byId("deck-close").onclick = closeDeck;
byId("open-deck").onclick = handle(async () => {
  const status = await fetchJson(browserApi);
  if (!status.done) {
    deck.showModal();
    byId("deck-setup").hidden = true;
    await followBrowser(status.id);
    return;
  }
  deckRun = state.activeRunId;
  deckResume = selectedResume();
  if (!deckRun || state.tracking) throw new Error("Open a search run first.");
  if (!deckResume) throw new Error("Attach or select a resume first.");
  const excluded = selectedProfile().blacklisted_companies.map(v => v.trim().toLowerCase());
  candidates = filteredResults().filter(job =>
    ["unreviewed", "saved", "shortlisted"].includes(job.review_status)
    && !excluded.includes(job.company_name.toLowerCase())
  ).sort((a,b) => b.final_score - a.final_score).slice(0, 20);
  if (!candidates.length) throw new Error("No eligible jobs. Check filters, exclusions and application status.");
  const ai = await fetchJson("/api/v1/ai/settings");
  byId("rank-ai").disabled = !ai.enabled || !ai.key_configured || !ai.job_limit;
  byId("rank-ai").checked = !byId("rank-ai").disabled;
  byId("deck-summary").textContent = `${deckResume.original_filename} · ${selectedProfile().target_titles.join(", ")}. Using up to ${candidates.length} top filtered results. No applications are sent by building a bundle.`;
  byId("rank-privacy").textContent = byId("rank-ai").disabled ? "Local ranking only. Check AI settings to enable."
    : `One paid request sends profile criteria (including language and salary), checked resume facts with excerpts and up to ${Math.min(candidates.length, ai.job_limit)} postings to ${ai.base_url} (${ai.model}). Uncheck for local matching.`;
  byId("deck-setup").hidden = false;
  byId("browser-buttons").hidden = byId("deck-card").hidden = true;
  message.textContent = "";
  deck.showModal();
});

byId("deck-setup").onsubmit = deckAction(async () => {
  message.textContent = "Comparing jobs and preparing highlights…";
  const bundle = await postJson("/api/v1/applications/bundle", {
    run_id: deckRun, resume_id: deckResume.id, result_ids: candidates.map(j => j.id),
    limit: byId("deck-size").valueAsNumber, use_ai: byId("rank-ai").checked,
  });
  cards = bundle.cards.map(card => ({...card, job: candidates.find(j => j.id === card.result_id)}));
  if (!cards.length) {
    message.textContent = "No suitable matches returned. Adjust filters or try local matching.";
    return;
  }
  position = 0;
  byId("deck-setup").hidden = true;
  showCard();
  if (bundle.mode === "fallback") message.textContent = "AI unavailable. These are local matches.";
});

function showCard() {
  preparedDraft = null;
  consent.checked = false;
  byId("deck-ready").hidden = contact.hidden = byId("browser-buttons").hidden = true;
  byId("deck-card").hidden = position >= cards.length;
  if (position >= cards.length) {
    message.textContent = "End of bundle. Open Applications to review your progress.";
    return;
  }
  const {job, enhancement} = cards[position];
  byId("deck-index").textContent = `${position+1} / ${cards.length} · ${Math.round(job.final_score)} fit · ${providerName(job.source_name)}`;
  byId("deck-role").textContent = job.title;
  byId("deck-employer").textContent = `${job.company_name} · ${job.location_raw} · ${job.remote_type}`;
  byId("deck-reason").textContent = enhancement.summary;
  byId("deck-description").textContent = job.description_text;
  byId("deck-source").setAttribute("href", safeLink(job.canonical_url) === "#" ? "#" : job.canonical_url);
  byId("deck-source").textContent = `Open posting · ${providerName(job.source_name)}`;
  byId("deck-suggestions").innerHTML = enhancement.suggestions.map(s => `
    <label><input type="checkbox" value="${escapeHtml(s.id)}" checked>
      <span>${escapeHtml(s.suggested_text)}</span>
      <small>Evidence: ${escapeHtml(s.original_resume_text)}</small>
    </label>`).join("") || "No additional supported highlights. Use the original resume text.";
  byId("deck-prepare").hidden = false;
  message.textContent = "";
  updateYes();
  deck.scrollTop = 0;
}

function updateYes() {
  const send = consent.checked && !contact.hidden;
  byId("deck-yes").textContent = send ? "Yes, send →" : "Shortlist →";
  byId("deck-yes").classList.toggle("send", send);
  byId("swipe-hint").textContent = `Swipe left to ignore · right to ${send ? "SEND THIS APPLICATION" : "shortlist"}`;
}
consent.onchange = updateYes;
contact.onsubmit = event => event.preventDefault();

byId("deck-prepare").onclick = deckAction(async () => {
  const card = cards[position];
  for (const input of byId("deck-suggestions").querySelectorAll("input")) {
    await fetchJson(`/api/v1/resume-enhancement-suggestions/${input.value}`, {
      method: "PATCH", body: JSON.stringify({user_decision: input.checked ? "approved" : "rejected"}),
    });
  }
  const draft = await postJson(`/api/v1/resume-enhancement-runs/${card.enhancement.id}/draft`, {approved_only:true});
  const section = name => draft.sections.find(s => s.section_name === name).section_text;
  const original = section("Original Resume Snapshot"), highlights = section("Targeted Experience");
  preparedDraft = {draft_id: draft.id, original, highlights};
  byId("deck-text").textContent = original + (highlights.startsWith("- No approved") ? "" : `\n\nRelevant experience and skills\n${highlights}`);
  byId("deck-download").href = `/api/v1/resume-drafts/${draft.id}/export?format=docx`;
  byId("deck-ready").hidden = false;
  byId("deck-prepare").hidden = true;
  byId("deck-suggestions").querySelectorAll("input").forEach(input => {input.disabled = true;});
  contact.hidden = !card.target;
  byId("deck-target").textContent = card.target ? `Recipient: ${card.job.company_name} · ${card.target}`
    : "Manual application. This job has no supported direct form or was previously opened. Download the CV and open the posting. Shortlisting does not send anything.";
});

async function decide(action) {
  const {job} = cards[position];
  if (action) await postJson(`/api/v1/results/${job.id}/${action}`, {note:job.review_notes});
  position++;
  showCard();
}
byId("deck-no").onclick = deckAction(() => decide("ignore"));
byId("deck-skip").onclick = deckAction(() => decide(null));
byId("deck-yes").onclick = deckAction(() => consent.checked && !contact.hidden
  ? launchApplication("approve_and_send") : decide("shortlist"));
byId("fill-only").onclick = deckAction(() => launchApplication("fill_only"));

let gesture;
const swipe = byId("swipe-area");
swipe.onpointerdown = event => {
  if (event.button !== 0 || !event.isPrimary || deckBusy) return;
  swipe.setPointerCapture(event.pointerId);
  gesture = {x:event.clientX, y:event.clientY, card:position, id:event.pointerId};
};
swipe.onpointercancel = () => { gesture = null; };
swipe.onpointerup = event => {
  const start = gesture;
  gesture = null;
  if (!start || start.id !== event.pointerId || start.card !== position) return;
  const dx = event.clientX - start.x;
  if (Math.abs(dx) > 100 && Math.abs(dx) > 2*Math.abs(event.clientY-start.y)) {
    byId(dx > 0 ? "deck-yes" : "deck-no").click();
  }
};

const progressLabels = {
  opening:"Opening an isolated Chrome window…",
  filling:"Filling verified contact fields and attaching the Word CV…",
  human:"Complete login or CAPTCHA in Chrome. Automation resumes on the same job form. Do not click Submit yourself.",
  check_job:"Waiting for the exact job title and form in Chrome. Open the application tab or complete login. If the form differs, stop and apply manually.",
  questions:"Check Chrome and answer remaining fields yourself. Click Continue here when ready. Do not submit twice.",
  manual:"Finish manually in Chrome. No automatic submit. After checking the receipt, close Chrome and update Applications.",
  verifying:"Submit clicked once. Complete any verification in Chrome. Waiting for a receipt; never resubmitting.",
  applied:"Receipt detected. Marked applied.",
  verify:"No reliable receipt. Verify with the employer and update Applications manually. Do not resend.",
  stopped:"Window closed. Check the outcome in Applications. No automatic retry.",
  unavailable:"Chrome closed or unavailable. Check the posting manually. No automatic retry.",
};

async function launchApplication(action) {
  if (!contact.reportValidity()) return;
  const {job, target} = cards[position];
  const response = await postJson(browserApi, {
    ...preparedDraft, result_id:job.id, target, title:job.title, company:job.company_name,
    contact:Object.fromEntries(new FormData(contact)), action,
  });
  await followBrowser(response.id);
}

async function followBrowser(id) {
  browserId = id;
  byId("deck-card").hidden = byId("deck-next").hidden = true;
  byId("deck-close").disabled = true;
  byId("browser-buttons").hidden = byId("browser-stop").hidden = false;
  byId("browser-continue").hidden = true;
  try {
    for (;;) {
      const status = await fetchJson(browserApi);
      if (id !== status.id) throw new Error("Session changed. Check Applications.");
      message.textContent = progressLabels[status.state] || status.state;
      byId("browser-continue").hidden = status.state !== "questions";
      if (status.done) break;
      await new Promise(resolve => setTimeout(resolve, 900));
    }
  } finally {
    browserId = null;
    byId("deck-close").disabled = false;
    byId("browser-stop").hidden = byId("browser-continue").hidden = true;
    byId("deck-next").hidden = !cards.length;
  }
}
byId("browser-stop").onclick = handle(() => postJson(`${browserApi}/${browserId}/stop`, {}), message);
byId("browser-continue").onclick = handle(() => postJson(`${browserApi}/${browserId}/continue`, {}), message);
byId("deck-next").onclick = deckAction(() => decide(null));
