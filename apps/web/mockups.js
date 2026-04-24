const jobs = [
  {
    title: "Senior Backend Engineer",
    company: "NextRole Labs",
    location: "Munich, hybrid",
    source: "Greenhouse",
    fit: "high",
    score: 94,
    status: "shortlisted",
    skills: ["Python", "FastAPI", "PostgreSQL"],
    gaps: ["Kubernetes"],
    salary: "92k",
    domain: "AI platform tooling",
    evidence: "Funding and hiring signal confirmed across 3 sources.",
  },
  {
    title: "Platform Engineer",
    company: "Signal Stack",
    location: "Berlin, hybrid",
    source: "Lever",
    fit: "high",
    score: 91,
    status: "saved",
    skills: ["Python", "Docker", "Observability"],
    gaps: ["Go"],
    salary: "88k",
    domain: "Infrastructure monitoring",
    evidence: "Engineering blog references Python services and OpenTelemetry.",
  },
  {
    title: "Backend Developer",
    company: "Northstar Systems",
    location: "Remote EU",
    source: "Company Careers",
    fit: "high",
    score: 89,
    status: "saved",
    skills: ["FastAPI", "PostgreSQL", "Async IO"],
    gaps: ["German B2"],
    salary: "86k",
    domain: "B2B workflow automation",
    evidence: "Role text matches profile and public stack page.",
  },
  {
    title: "Python Data Services Engineer",
    company: "Atlas Compute",
    location: "Hamburg, remote",
    source: "Modern Platform",
    fit: "medium",
    score: 78,
    status: "unreviewed",
    skills: ["Python", "SQL", "Airflow"],
    gaps: ["FastAPI"],
    salary: "82k",
    domain: "Data infrastructure",
    evidence: "Strong Python match, weaker API focus.",
  },
  {
    title: "Software Engineer, Integrations",
    company: "BrightLedger",
    location: "Berlin",
    source: "Greenhouse",
    fit: "medium",
    score: 74,
    status: "unreviewed",
    skills: ["Python", "REST", "PostgreSQL"],
    gaps: ["On-site"],
    salary: "79k",
    domain: "Finance operations",
    evidence: "Good backend fit but location policy needs review.",
  },
  {
    title: "API Engineer",
    company: "Helio Retail",
    location: "Cologne, hybrid",
    source: "Lever",
    fit: "medium",
    score: 71,
    status: "ignored",
    skills: ["REST", "Docker", "PostgreSQL"],
    gaps: ["Python depth"],
    salary: "76k",
    domain: "Retail analytics",
    evidence: "Stack mentions Node first, Python secondary.",
  },
  {
    title: "Backend Engineer",
    company: "BlueOrbit GmbH",
    location: "Frankfurt",
    source: "Company Careers",
    fit: "medium",
    score: 68,
    status: "unreviewed",
    skills: ["Python", "Django", "PostgreSQL"],
    gaps: ["FastAPI", "Remote"],
    salary: "73k",
    domain: "Logistics software",
    evidence: "Role is close but framework mismatch.",
  },
  {
    title: "Cloud Automation Developer",
    company: "Relay Works",
    location: "Remote DE",
    source: "Modern Platform",
    fit: "low",
    score: 55,
    status: "ignored",
    skills: ["Python", "Terraform"],
    gaps: ["Backend product work"],
    salary: "70k",
    domain: "Cloud consulting",
    evidence: "Consulting focus conflicts with product preference.",
  },
  {
    title: "Junior Backend Engineer",
    company: "Keystone Apps",
    location: "Leipzig",
    source: "Greenhouse",
    fit: "low",
    score: 49,
    status: "unreviewed",
    skills: ["Python", "Flask"],
    gaps: ["Seniority", "Salary"],
    salary: "58k",
    domain: "Marketplace tooling",
    evidence: "Seniority and compensation below target.",
  },
];

const runs = [
  ["09:12", "Search created", "Backend Germany profile with 4 sources selected."],
  ["09:13", "Greenhouse parsed", "24 postings scanned, 8 persisted after dedupe."],
  ["09:14", "Company context enriched", "6 company records matched to evidence."],
  ["09:16", "Review ready", "3 high-fit jobs require manual decision."],
];

const tabs = [
  { id: "atlas", label: "Atlas", render: renderAtlas },
  { id: "ledger", label: "Ledger", render: renderLedger },
  { id: "flow", label: "Flow", render: renderFlow },
  { id: "inbox", label: "Inbox", render: renderInbox },
  { id: "radar", label: "Radar", render: renderRadar },
  { id: "timeline", label: "Timeline", render: renderTimeline },
  { id: "split", label: "Split", render: renderSplit },
  { id: "ops", label: "Ops", render: renderOps },
  { id: "report", label: "Report", render: renderReport },
  { id: "mobile", label: "Mobile", render: renderMobile },
];

const stage = document.getElementById("mockup-stage");
const tabBar = document.getElementById("mockup-tabs");

function badge(value, type = "pill") {
  return `<span class="${type} ${value}">${value}</span>`;
}

function jobRows(items = jobs) {
  return items
    .map(
      (job, index) => `
        <tr>
          <td class="row-index">${index + 1}</td>
          <td><span class="score ${job.fit}">${job.score}</span></td>
          <td>
            <span class="job-title">
              <strong>${job.title}</strong>
              <span class="subtle">${job.company} - ${job.domain}</span>
            </span>
          </td>
          <td>${job.location}</td>
          <td>${job.skills.join(", ")}</td>
          <td>${job.gaps.join(", ")}</td>
          <td class="num">${job.salary}</td>
          <td>${badge(job.status, "status")}</td>
          <td><span class="source-chip">${job.source}</span></td>
        </tr>
      `,
    )
    .join("");
}

function metrics() {
  return `
    <section class="metric-strip">
      <article class="metric surface"><span>Total results</span><strong>128</strong></article>
      <article class="metric surface"><span>High fit</span><strong>24</strong></article>
      <article class="metric surface"><span>Shortlisted</span><strong>7</strong></article>
      <article class="metric surface"><span>Median score</span><strong>78</strong></article>
    </section>
  `;
}

function renderAtlas() {
  return `
    <article class="mockup mockup-atlas">
      <aside class="atlas-rail">
        <div class="rail-mark">JF</div>
        <div class="rail-item">S</div>
        <div class="rail-item">R</div>
        <div class="rail-item">C</div>
        <div class="rail-item">B</div>
      </aside>
      <section class="atlas-main">
        <div class="atlas-title">
          <div><p class="kicker">Search command center</p><h2>Backend Germany run</h2></div>
          <div class="toolbar-group">
            <button class="control">Run search</button>
            <button class="control">Export CSV</button>
          </div>
        </div>
        ${metrics()}
        <div class="atlas-table surface">
          <table class="tight-table">
            <thead><tr><th>#</th><th>Score</th><th>Role</th><th>Location</th><th>Matches</th><th>Gaps</th><th class="num">Salary</th><th>Status</th><th>Source</th></tr></thead>
            <tbody>${jobRows()}</tbody>
          </table>
        </div>
      </section>
      <aside class="atlas-detail">
        <div><p class="kicker">Selected role</p><h2>${jobs[0].title}</h2><p class="subtle">${jobs[0].company} - ${jobs[0].location}</p></div>
        <div class="detail-block"><strong>Fit rationale</strong><p>${jobs[0].evidence}</p></div>
        <div class="detail-block"><strong>Skill coverage</strong><div class="skill-row">${jobs[0].skills.map((skill) => `<span class="pill high">${skill}</span>`).join("")}</div></div>
        <div class="detail-block"><strong>Open gaps</strong><div class="skill-row">${jobs[0].gaps.map((gap) => `<span class="pill medium">${gap}</span>`).join("")}</div></div>
      </aside>
    </article>
  `;
}

function renderLedger() {
  return `
    <article class="mockup mockup-ledger">
      <header class="ledger-ribbon">
        <div><p class="kicker">Spreadsheet-grade review</p><h2>All persisted results with frozen headers</h2></div>
        <div class="toolbar-group"><select class="control"><option>High and medium fit</option></select><button class="control">Columns</button><button class="control">Density</button></div>
      </header>
      <div class="toolbar" style="padding: 0 14px;">
        <div class="toolbar-group"><button class="control">Berlin</button><button class="control">Remote EU</button><button class="control">Python</button><button class="control">FastAPI</button></div>
        <div class="subtle">Numeric columns are right aligned and use tabular figures.</div>
      </div>
      <section class="ledger-sheet">
        <table class="tight-table">
          <thead><tr><th>#</th><th>Fit</th><th>Role</th><th>Location</th><th>Matched skills</th><th>Missing</th><th class="num">Salary</th><th>Review</th><th>Source</th></tr></thead>
          <tbody>${jobRows()}</tbody>
        </table>
      </section>
    </article>
  `;
}

function renderFlow() {
  const groups = [
    ["New", jobs.filter((job) => job.status === "unreviewed")],
    ["Saved", jobs.filter((job) => job.status === "saved")],
    ["Shortlisted", jobs.filter((job) => job.status === "shortlisted")],
    ["Ignored", jobs.filter((job) => job.status === "ignored")],
  ];
  return `
    <article class="mockup mockup-flow">
      <aside class="flow-sidebar">
        <div><p class="kicker">Kanban triage</p><h2>Decision board</h2></div>
        ${metrics()}
      </aside>
      <section class="flow-board">
        ${groups
          .map(
            ([name, items]) => `
              <section class="flow-column">
                <header><span>${name}</span><span>${items.length}</span></header>
                ${items
                  .map(
                    (job) => `
                      <article class="flow-card">
                        <strong>${job.title}</strong>
                        <span class="subtle">${job.company} - ${job.location}</span>
                        <div class="bar ${job.fit}"><span style="width:${job.score}%"></span></div>
                        <div class="toolbar-group"><span class="score ${job.fit}">${job.score}</span><span class="source-chip">${job.source}</span></div>
                      </article>
                    `,
                  )
                  .join("")}
              </section>
            `,
          )
          .join("")}
      </section>
    </article>
  `;
}

function renderInbox() {
  return `
    <article class="mockup mockup-inbox">
      <aside class="inbox-nav">
        <div><p class="kicker">Review inbox</p><h2>Queues</h2></div>
        ${["High fit", "Needs evidence", "Remote mismatch", "Salary risk", "Company watch"].map((name, index) => `<div class="inbox-folder ${index === 0 ? "active" : ""}"><span>${name}</span><strong>${[24, 11, 8, 5, 3][index]}</strong></div>`).join("")}
      </aside>
      <section class="inbox-list">
        ${jobs.slice(0, 7).map((job, index) => `<article class="mail-row ${index === 0 ? "active" : ""}"><strong>${job.title}</strong><span class="subtle">${job.company} - ${job.evidence}</span><div class="toolbar-group"><span class="score ${job.fit}">${job.score}</span>${badge(job.status, "status")}</div></article>`).join("")}
      </section>
      <section class="inbox-reader">
        <header class="reader-head">
          <p class="kicker">Selected result</p>
          <h2>${jobs[0].title}</h2>
          <p class="subtle">${jobs[0].company} - ${jobs[0].domain} - ${jobs[0].location}</p>
          <div class="toolbar-group">${badge(jobs[0].fit)}${badge(jobs[0].status, "status")}<span class="source-chip">${jobs[0].source}</span></div>
        </header>
        <div class="detail-block"><strong>Why this is readable</strong><p>One result owns the reading pane while the list remains compact and scannable.</p></div>
        <div class="detail-block"><strong>Evidence</strong><p>${jobs[0].evidence}</p></div>
        <div class="detail-block"><strong>Manual notes</strong><p>Ask about Kubernetes exposure and team ownership model.</p></div>
      </section>
    </article>
  `;
}

function renderRadar() {
  return `
    <article class="mockup mockup-radar">
      <aside class="radar-panel">
        <div><p class="kicker">Score radar</p><h2>Fit confidence</h2></div>
        <div class="radar-score"><strong>86</strong></div>
        <div class="detail-block"><strong>Score ingredients</strong><p>Skills 42, location 18, seniority 14, company evidence 12.</p></div>
      </aside>
      <section class="matrix">
        ${jobs.map((job) => `<article class="matrix-card ${job.fit === "high" ? "good" : job.fit === "medium" ? "warn" : "risk"}"><div class="toolbar"><strong>${job.company}</strong><span class="score ${job.fit}">${job.score}</span></div><h3>${job.title}</h3><p class="subtle">${job.evidence}</p><div class="bar ${job.fit}"><span style="width:${job.score}%"></span></div></article>`).join("")}
      </section>
    </article>
  `;
}

function renderTimeline() {
  return `
    <article class="mockup mockup-timeline">
      <section class="timeline-main">
        <p class="kicker">Trace-first workspace</p>
        <h2>Run history as an audit trail</h2>
        <div class="timeline-lane" style="margin-top:18px;">
          ${runs.map((event) => `<article class="event"><time class="subtle">${event[0]}</time><span class="event-dot"></span><div class="event-card"><strong>${event[1]}</strong><p>${event[2]}</p></div></article>`).join("")}
          ${jobs.slice(0, 5).map((job) => `<article class="event"><time class="subtle">09:${20 + job.score % 10}</time><span class="event-dot"></span><div class="event-card"><strong>${job.company}: ${job.title}</strong><p>${job.evidence}</p><div>${badge(job.fit)} ${badge(job.status, "status")}</div></div></article>`).join("")}
        </div>
      </section>
      <aside class="timeline-aside">
        <div><p class="kicker">Run summary</p><h2>Evidence coverage</h2></div>
        ${metrics()}
      </aside>
    </article>
  `;
}

function renderSplit() {
  return `
    <article class="mockup mockup-split">
      <header class="split-bar"><strong>Master-detail search results</strong><div class="toolbar-group"><button class="control">Save</button><button class="control">Shortlist</button><button class="control">Ignore</button></div></header>
      <section class="split-body">
        <div class="split-table">
          <table class="tight-table">
            <thead><tr><th>#</th><th>Fit</th><th>Role</th><th>Location</th><th>Matched skills</th><th>Missing</th><th class="num">Salary</th><th>Review</th><th>Source</th></tr></thead>
            <tbody>${jobRows(jobs.slice(0, 8))}</tbody>
          </table>
        </div>
        <aside class="split-detail">
          <div><p class="kicker">Evidence drawer</p><h2>${jobs[1].company}</h2><p class="subtle">${jobs[1].title}</p></div>
          <div class="evidence-row"><strong>Company domain</strong><span>${jobs[1].domain}</span></div>
          <div class="evidence-row"><strong>Match evidence</strong><span>${jobs[1].evidence}</span></div>
          <div class="evidence-row"><strong>Skill match</strong><span>${jobs[1].skills.join(", ")}</span></div>
        </aside>
      </section>
    </article>
  `;
}

function renderOps() {
  return `
    <article class="mockup mockup-ops">
      <aside class="ops-sidebar">
        <div><p class="kicker">Operator console</p><h2>Live search run</h2></div>
        ${["greenhouse ok", "lever ok", "modern-platform warning", "company-careers ok"].map((line) => `<div class="log-line"><span>source</span><strong>${line}</strong></div>`).join("")}
      </aside>
      <section class="ops-main">
        <div class="toolbar"><div><p class="kicker">Dense dark mode</p><h2>Monitoring plus results</h2></div><button class="control">Pause run</button></div>
        <div class="ops-grid">
          <div class="ops-panel">
            <table class="tight-table">
              <thead><tr><th>#</th><th>Fit</th><th>Role</th><th>Location</th><th>Matched skills</th><th>Missing</th><th class="num">Salary</th><th>Review</th><th>Source</th></tr></thead>
              <tbody>${jobRows(jobs.slice(0, 6))}</tbody>
            </table>
          </div>
          <div class="ops-panel">${runs.concat(runs).map((event) => `<div class="log-line"><span>${event[0]}</span><strong>${event[1]}</strong></div>`).join("")}</div>
        </div>
      </section>
    </article>
  `;
}

function renderReport() {
  return `
    <article class="mockup mockup-print">
      <aside class="report-cover">
        <div><p class="kicker">Weekly review</p><h2>Job search report</h2></div>
        <p>Designed for slower, careful reading and handoff to notes.</p>
      </aside>
      <section class="report-page">
        <p class="kicker">Executive summary</p>
        <h2>Backend Germany has 3 immediately actionable roles</h2>
        <div class="report-grid">${metrics()}</div>
        <section class="report-section">
          <h3>Top recommendations</h3>
          <table class="tight-table">
            <thead><tr><th>#</th><th>Fit</th><th>Role</th><th>Location</th><th>Matched skills</th><th>Missing</th><th class="num">Salary</th><th>Review</th><th>Source</th></tr></thead>
            <tbody>${jobRows(jobs.slice(0, 5))}</tbody>
          </table>
        </section>
      </section>
    </article>
  `;
}

function renderMobile() {
  return `
    <article class="mockup mockup-mobile">
      <section class="phone-row">
        ${["Search", "Review", "Detail"].map((screen, screenIndex) => `<div class="phone"><header class="phone-head"><p class="kicker">${screen}</p><h2>${screenIndex === 0 ? "128 results" : screenIndex === 1 ? "High fit queue" : jobs[0].company}</h2></header><div class="phone-content">${jobs.slice(screenIndex, screenIndex + 5).map((job) => `<article class="mobile-card"><div class="toolbar"><strong>${job.score}</strong>${badge(job.fit)}</div><strong>${job.title}</strong><span class="subtle">${job.company} - ${job.location}</span><div class="bar ${job.fit}"><span style="width:${job.score}%"></span></div></article>`).join("")}</div></div>`).join("")}
      </section>
    </article>
  `;
}

function selectMockup(id) {
  const tab = tabs.find((item) => item.id === id) || tabs[0];
  stage.innerHTML = tab.render();
  for (const button of tabBar.querySelectorAll("button")) {
    button.setAttribute("aria-selected", String(button.dataset.mockup === tab.id));
  }
}

tabBar.innerHTML = tabs
  .map((tab, index) => `<button type="button" data-mockup="${tab.id}" aria-selected="${index === 0}">${index + 1}. ${tab.label}</button>`)
  .join("");

for (const button of tabBar.querySelectorAll("button")) {
  button.addEventListener("click", () => selectMockup(button.dataset.mockup));
}

selectMockup(tabs[0].id);
