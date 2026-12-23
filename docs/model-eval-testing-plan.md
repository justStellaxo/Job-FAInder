# Model Evaluation and Testing Plan

> Historical proposal for the retired local model setup. For the current
> OpenAI checks see [operations](operations.md) and [the restructuring plan](restrukturierungsplan.md).

## 1. Purpose

This document defines the implementation and test plan for the dual-model routing stack:

- `batiai/qwen3.6-35b:iq4` as the high-capacity structured model
- `batiai/qwen3.6-35b:iq4` as the reasoning model

The goal is to make model choice a controlled runtime decision instead of an implicit prompt detail. The system should route work to the model that best fits the task, cost envelope, latency budget, and confidence requirements.

This plan also defines:

- the benchmark suite
- mock websites for repeatable evaluation
- quality gates for outputs and system behavior
- commit gates that block regressions before merge

## 2. Scope

### In scope

- task classification for model routing
- prompt and schema standards for both models
- deterministic fallback rules
- benchmark design and score reporting
- mock website generation for fetch and enrichment tests
- quality gates for correctness, latency, and cost
- commit-level checks and merge blockers

### Out of scope

- training the base models
- fine-tuning infrastructure
- production A/B experimentation on real users
- live website scraping as the only validation source

The evaluation pipeline must be repeatable without depending on unstable external websites.

## 3. Routing Strategy

### 3.1 Primary routing principle

Use `batiai/qwen3.6-35b:iq4` for tasks that benefit from deeper reasoning, broader context use, or stronger synthesis.

Use `batiai/qwen3.6-35b:iq4` for tasks that are:

- short
- schema-constrained
- latency-sensitive
- cost-sensitive
- easy to verify deterministically

### 3.2 Suggested task split

Route to `batiai/qwen3.6-35b:iq4`:

- company relationship inference
- multi-source evidence synthesis
- final ranking explanations
- resume-to-job fit synthesis
- resume enhancement suggestion review for borderline cases
- difficult extraction with noisy source text
- conflict resolution across evidence
- borderline quality classification

Route to `batiai/qwen3.6-35b:iq4`:

- resume parsing into structured facts when text is clean
- field extraction from structured pages
- summarization of already-clean text
- normalization and classification with tight schemas
- quick retries after schema failure
- low-risk enrichment steps

### 3.3 Routing inputs

The router should consider:

- task type
- prompt length
- expected output schema complexity
- source quality
- confidence requirement
- latency budget
- estimated token cost
- recent failure history

### 3.4 Routing outputs

The router should produce a traceable decision record with:

- selected model
- fallback model
- routing reason
- budget estimate
- confidence estimate
- request id
- prompt version
- schema version

That record must be stored for benchmarking and debugging.

### 3.5 Fallback behavior

Fallback should be explicit and deterministic:

1. Try the primary model if the task qualifies.
2. Validate the output against schema and policy checks.
3. If validation fails, retry once with tighter prompting.
4. If it still fails and the task is eligible, fall back to the alternate configured model.
5. If both models fail, mark the run as failed and record the reason.

Fallback should not silently change task semantics. The same schema contract must apply to both models.

## 4. Implementation Plan

### Phase 0: Contract definition

Create one shared contract for every routed task:

- input payload schema
- output payload schema
- validation rules
- retry policy
- error taxonomy
- provenance fields

This contract should be model-agnostic. The task runner selects a model, not a different business meaning.

### Phase 1: Router implementation

Implement a small routing layer with:

- rule-based task classification
- cost and latency thresholds
- explicit model override support
- fallback selection
- trace logging for every decision

Keep the first version deterministic. Do not let the LLM decide routing for itself.

### Phase 2: Model adapters

Add adapters for both models that normalize:

- request format
- response format
- streaming behavior if applicable
- token accounting
- timeout handling
- retry behavior

Both adapters must return the same canonical envelope so downstream code cannot tell which model was used except through metadata.

### Phase 3: Shared validators

Add validators that check:

- JSON schema compliance
- required fields
- enum membership
- output length caps
- forbidden content patterns
- evidence reference presence where required

Validation must happen after every model response.

### Phase 4: Benchmark harness

Create a harness that can run the same test corpus against:

- `batiai/qwen3.6-35b:iq4`
- `batiai/qwen3.6-35b:iq4`
- router-selected mode
- forced fallback mode

The harness must emit comparable results using the same prompts, same mock sources, and same scoring logic.

### Phase 5: Quality gates and commit gates

Block changes that regress:

- schema validity
- extraction accuracy
- ranking quality
- latency budget
- cost budget
- routing correctness
- reproducibility

## 5. Benchmark Design

### 5.1 Benchmark goals

The benchmark suite should answer:

- Which model is better for which task?
- When is the MoE model worth the cost?
- Where does the dense model already match acceptable quality?
- Does routing improve the end-to-end tradeoff?
- Are regressions caused by model choice, prompt changes, or source noise?

### 5.2 Benchmark dimensions

Measure at least these dimensions:

- exact extraction accuracy
- field-level F1
- schema pass rate
- factual consistency
- evidence attribution quality
- ranking agreement against expected order
- latency p50 and p95
- token usage
- estimated cost per task
- fallback frequency

### 5.3 Task families

Build benchmark sets for:

- resume parsing into facts with source spans
- job extraction from HTML
- job enrichment from dense company pages
- location-specific company claim extraction
- company relationship inference
- resume-to-job requirement matching
- truthful resume enhancement suggestions
- fit scoring explanation
- duplicate detection support
- search result summarization

Each family should have a clear gold standard.

### 5.4 Scoring approach

Use a mixed scoring model:

- exact match for stable structured fields
- partial credit for multi-label extraction
- human review for ambiguous company relationship claims
- deterministic failure for unsupported resume claims
- deterministic checks for schema and evidence requirements
- regression comparison against previous benchmark runs

Suggested reporting buckets:

- pass
- warning
- fail

### 5.5 Baselines

Track at least three baselines:

- last green commit
- previous release candidate
- forced dense-only baseline

This makes it possible to see whether routing is genuinely helping or simply moving failures around.

## 6. Mock Websites

### 6.1 Purpose

Mock websites are required to make tests deterministic and safe. They should simulate the kinds of pages the system will process without depending on live third-party systems.

### 6.2 Required mock types

Build mock pages for:

- company career pages with clean structured jobs
- messy single-page app style job boards
- ATS-like boards with predictable markup
- company about pages
- investor or imprint pages for ownership clues
- subsidiary and brand pages
- pages with conflicting or incomplete metadata

### 6.3 Mock behaviors

The mock sites should support:

- stable HTML snapshots
- pagination
- relative and absolute links
- repeated entries
- stale job posts
- missing fields
- duplicated titles with different content
- intentionally noisy DOM structure

### 6.4 Mock data sets

The mock corpus should include:

- high-confidence cases
- borderline cases
- ambiguous ownership cases
- extraction edge cases
- duplicate-heavy cases
- German and English content variants

### 6.5 How to use mock websites

Use mock websites in:

- unit tests for parsers
- integration tests for fetch and enrichment
- benchmark runs
- commit gates
- regression reproduction

Mock websites should be versioned so that a failed test can be replayed exactly.

## 7. Test Plan

### 7.1 Unit tests

Unit tests should cover:

- router decision rules
- adapter request/response normalization
- schema validation
- fallback triggers
- budget calculations
- benchmark scoring helpers
- mock page parsing helpers

These tests should be fast and deterministic.

### 7.2 Integration tests

Integration tests should cover:

- end-to-end routed execution
- primary model success path
- fallback path
- validation failure handling
- benchmark corpus execution
- mock website fetch and parse flows

Each integration test should assert both output shape and selected model metadata.

### 7.3 Regression tests

Regression tests should include:

- known bad outputs from prior incidents
- schema-breaking outputs
- routing mistakes
- extraction drift on mock pages
- ranking degradation cases

Keep a small set of "must never fail" cases that run on every commit.

### 7.4 Manual review tests

Some tasks need human review, especially:

- parent/subsidiary relationship claims
- company identity resolution
- ambiguous job classification
- borderline ranking decisions

For these tasks, the test output should include evidence, model reasoning summary, and reviewer decision.

## 8. Quality Gates

Quality gates should be enforced before a change is considered acceptable.

### 8.1 Output quality gates

Require:

- valid schema output
- no missing required fields
- evidence links present where mandatory
- model confidence recorded
- no unsupported relationship certainty

### 8.2 Routing quality gates

Require:

- correct model selected for the task class
- explicit fallback logging
- no silent route changes
- override handling works

### 8.3 Benchmark quality gates

Require:

- no regression beyond allowed threshold on the main benchmark set
- no material latency regression
- no material cost regression
- no decrease in schema pass rate

Thresholds should be per task family, not a single global number.

### 8.4 Reproducibility gates

Require:

- fixed benchmark corpus version
- fixed prompt version
- fixed schema version
- fixed mock website version
- captured model metadata

If any of those change, the run should be marked non-comparable unless explicitly re-baselined.

## 9. Commit Gates

Commit gates are the minimum checks that must pass before a change can merge.

### 9.1 Required commit checks

At minimum, block the commit unless:

- unit tests pass
- integration tests pass
- benchmark smoke set passes
- mock website tests pass
- schema validation tests pass
- routing decision tests pass

### 9.2 Suggested commit tiers

Use three tiers:

1. `fast gate`
   - unit tests
   - schema checks
   - tiny benchmark smoke set

2. `standard gate`
   - integration tests
   - mock website tests
   - routing fallback tests

3. `release gate`
   - full benchmark suite
   - regression comparison
   - manual review of flagged cases

### 9.3 Commit gate failure handling

When a commit gate fails, the failure report should say:

- what failed
- which model was used
- which task family failed
- whether the failure is model, prompt, source, or code related
- what previous known-good baseline was used

This avoids debugging blind spots.

## 10. Reporting

Every benchmark run should emit a report with:

- run id
- git commit hash
- prompt version
- schema version
- mock corpus version
- model versions
- routing statistics
- pass/fail counts
- latency summary
- cost summary
- notable failures

Store the report in a stable, reviewable artifact format.

## 11. Acceptance Criteria

The plan is successful when:

- routing can consistently choose between the MoE and dense model based on task type
- both models pass the same schema contract
- benchmark runs are reproducible on mock websites
- quality gates catch regressions before merge
- commit gates prevent broken routing, broken schemas, and benchmark regressions
- the team can explain why a task used a given model

## 12. Open Decisions

The following details should be finalized during implementation:

- exact task taxonomy for the router
- concrete latency and cost thresholds
- benchmark corpus size
- required pass thresholds per task family
- manual review workflow for ambiguous cases
- whether fallback retries share the same prompt or use a reduced prompt

These decisions should be documented alongside the implementation so future benchmark results remain interpretable.
