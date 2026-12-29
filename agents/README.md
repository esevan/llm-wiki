# Declarative agents

A logical operation has a contract, and a routing profile chooses the agent that
implements it. Both agent types use the same embedded catalog.

- `operation-contracts.yaml` uses JSON Schema 2020-12 / OpenAPI 3.1 Schema
  Objects for all 50 versioned logical operation input/output contracts.
  It defines types, nullable unions, required properties, enumerations,
  arrays, and reusable references. The controller uses these objects to
  build provider schemas and validate JSON at the operation boundary.
  Native-owned context may be opaque text or a JSON object: documented known
  fields are checked when present, while the domain establishes source,
  required business facts, evidence and approval. A native workflow schema
  describes its envelope, not arbitrary permission to change stored state.
- `agents/<id>/agent.yaml` declares implementation ID/version, operation
  contract, model-selection task and optional local identity usage.
- Atomic `AGENT.md` is in the [Claude Code subagent Markdown format](https://code.claude.com/docs/en/sub-agents):
  YAML frontmatter with a hyphenated `name` and `description`, followed by the
  strategy/system prompt. Copy a file into an appropriate Claude agents
  directory to reuse the strategy. LLM Wiki parses the Markdown without
  sending its frontmatter. The adjacent YAML, operation schemas, application
  tools, typed schemas and native state handling are LLM Wiki-specific; Claude
  Code does not execute these native workflows or inherit their guards.
  Tone, judgment criteria, first-person writing, evidence-use and identity
  interpretation are agent strategies in these Markdown files. There is no
  separate shared policy directory. Common trust boundary and transport
  encoding are controller responsibilities.

The native build discovers and embeds the declarations; no source checkout is
needed at runtime. This is build-time registration, not installation of
arbitrary agent packages or use of Claude Code as the inference engine.

## Atomic agent

An example agent using a native operation contract:

```yaml
# agents/capture_distillation/agent.yaml
id: capture_distillation
type: atomic
version: 1
contract: capture_distillation
contract_version: 1
model_task: capture_distillation
user_profile: true
```

```markdown
---
name: capture-distillation
description: Distill a capture into grounded work.
---
Extract the user's explicit intent and retain the original evidence.
Write newly generated prose from the user's first-person perspective;
never attribute third-party or tool actions to the user.
```

This is a short illustration of the format, not the complete shipped prompt.
An operation contract contains only I/O shape, not the strategy prompt. For
example, a JSON-object output is defined in standard schema notation:

```yaml
output:
  format: json_object
  schema_name: json_object
  schema:
    type: object
    properties:
      claimIds:
        type: array
        items: {type: string}
    required: [claimIds]
    additionalProperties: false
```

The controller provides the common instruction and compiles the canonical
schema into strict structured output. Reference IDs, semantic-target
revisions and recorded event IDs are bound dynamically to the current
request; native decoding and evidence validation remain authoritative.
JSON-object compatibility transport includes the canonical schema in the
prompt and validates results locally. Report writer intentionally supports
partial section quarantine instead of dropping every valid section when a
separate one is malformed. Legacy typed wire omissions may be repaired only
by the existing native recovery rules; `native_required` identifies that
post-normalization semantic minimum. Typed native DTO shape drift checks
cover Knowledge, distillation and report output models.
The prompt's implementation version and operation contract version are separate;
existing typed prompt identities remain tied to their persisted native
provenance. Existing ordinary JSON adapters can add a new atomic agent and
operation spec without a new Rust PromptId, but a new native schema or state
mutation needs native implementation and review.

## Workflow agents

A workflow agent contains a DAG of agent and allowlisted native-handler steps.
For example, the reference-aware operation selects the following agent:

```yaml
# agents/reference_aware_preview_workflow/agent.yaml
id: reference_aware_preview_workflow
type: workflow
contract: reference_aware_preview
contract_version: 1
version: 1
steps:
  - id: plan
    agent: work_preview_planner
  - id: retrieve
    native: retrieve_exact_references
    depends_on: [plan]
  - id: finalize
    agent: work_preview_finalizer
    depends_on: [retrieve]
```

A step can depend on any other declared step, even one listed later. The runner
validates missing or duplicate dependencies, self-dependencies and cycles, then
uses a stable topological order (declaration order breaks ties). It executes
sequentially to preserve existing native side effects and transactions. A
conditional step can be evaluated as skipped; successors still need their
domain-specific input/precondition checks. Unknown native handlers, condition
flags or incompatible typed agent stages are rejected. The graph cannot
introduce arbitrary code or permissions, bypass records or publish a proposal.

The current native runners support reference-aware preview/investigation,
refinement turns, Knowledge drafting, report task drafting and verification,
and report generation. Nested or parallel arbitrary graphs are not supported.
See the [Workflow foundation](../docs/features/workflow-foundation.md) for
persistence and provenance rules.

## Routing profiles

[agents.conf](../agents.conf) version 3 exposes exactly 13 user-facing AI
features. The default profile selects workflow agents for every feature. The
underlying 50 native operation contracts remain implementation interfaces,
not configuration keys. Native-owned helper paths outside the public feature
surface retain their built-in implementations.

```yaml
version: 3
profiles:
  custom:
    extends: default
    agents:
      capture_intake: capture_distillation
      task_refinement_preview: reference_aware_preview_fast_workflow
  lean_report:
    extends: default
    agents:
      report_generation: report_generation_lean_workflow
```

For a simple feature, a single-step workflow wrapper can be replaced by its
compatible atomic agent without changing the native input/output contract.
Feature wrappers resolve model bindings for native-owned operations; they
do not replace durable scheduling, conditional paths or transaction guards.
Compound features use supported native graphs. The report generation graph
selects its nested report-task graph through `subworkflows`; its optional
model stages can explicitly declare `operation: report_polish` and
`agent: null`. Only operations with a typed neutral output can be disabled:
skipping verification withholds model claims rather than approving them.
Native evidence checks and persistence still run.

A local optional file beside settings.json overlays the bundled profiles;
reload profiles in AI setup and explicitly save the chosen one. Version 1 and
2 local files migrate in memory without rewriting the source: valid redundant
identity routes disappear, and supported preview variants are preserved.
Unknown feature names and incompatible implementations fail closed.

Fast remains experimental: it may finish a grounded refinement in one model
call, but explicit references or required retrieval select the existing exact
retrieval/finalizer path. Invalid experimental output falls back to the default
flow without changing canonical Task state. Actual executing prompt identity
and version continue to be persisted.

Matching a declared contract is necessary but not sufficient for arbitrary
agent swaps: typed native operations retain their exact persisted PromptId,
and compound native operations only accept their explicitly supported graphs.
No arbitrary native graph replacement or unregistered runtime code is enabled.


The Default report task DAG explicitly declares writer, source screening,
semantic review Agent and native application of that review's typed IDs.
The native stage checks permitted source IDs and preserves existing claim
and heading filtering; it is not itself a semantic verifier. The Default
and existing Lean report strategies, prompts and model-call order are unchanged.


## Latency experiment

The `latency` profile inherits Default except Knowledge draft and Reports.
It is experimental and does not assert an independently verified Report:
the grounded writer evaluates the supplied records, native validates source,
quote, period and scope, and each rendered binding records
`verificationMode: writer_grounded`. The extra-section selector can only
select these existing structurally admissible claims; it cannot invent new
ones. Final presentation is a typed no-op. Default retains independent
review and its existing rendering and provenance behavior. The experimental
writer owns the distinction between speculation and explicitly recorded pending
conditions; the native word-list filter no longer discards those source quotes
in this profile. Exact quote identity, numeric literals, task scope, date,
source kind, and report storage checks still apply. Neither verification nor
purchase approval is manufactured.

Knowledge uses the same full immutable source snapshot, writing strategy
and canonical article contract. The transport deduplicates identical
citation identities, sends request-scoped citation IDs, and restores
canonical source references before the existing exact evidence validator.
A null quote copies the full immutable catalog quote. A shorter string must
be a contiguous exact substring; unknown IDs and invented quotes are rejected.
When the canonical completion snapshot is absent or not current, the
wire contract prohibits unsupported final outcomes. Repair retains the
full candidate and all diagnostic findings, removing duplicate copies only.
The experiment must be compared against Default on the same feature
fixtures for both quality/reliability and elapsed time before adoption.

### Batch report experiment

`latency_batch` inherits `latency` and changes only Reports. A single declared
writer receives all requested non-TOC blocks and their immutable source records.
Task claims keep globally unique IDs; additional sections select only existing
source-bound, task-scoped IDs. The native report validates exact quotation,
source identity, literal numerals, source kind, date and scope before rendering.
A missing/invalid structural block or no usable evidence triggers one declared
per-task fallback traversal, with explicit review provenance. Cancellation is
not retried. Writer-proposed faithful title translations face the existing
literal/script guard, and no independent semantic verification is claimed.
Report instructions preserve explicit prospective order/payment prohibitions
and conditions, not merely historical non-execution. The profile is opt-in and
must be compared on the same frozen V1/V2 fixtures before adoption.

### Compact quotation report experiment

`latency_compact_report` inherits `latency_batch`. Its declared report writer
uses request-local quotation IDs and compact claim metadata; the full collected
source text and meaningful claim text remain available. Each alias is bound to
one exact source ID, task, locator and quotation. An optional override must be
a continuous exact substring of that same source. The native controller
reconstructs canonical quote/source fields and deterministic task-claim IDs
before the unchanged structural, source, numeral, scope and date checks. Extra
sections only select those canonical IDs within their requested task scope.
Unknown or cross-source IDs, invalid quote strings, malformed blocks and missing
scope trigger the already-declared per-task canonical writer fallback once.
The report records which path was used and never claims independent review.
This is an encoding experiment, not a reduction in meaningful report content.

### Experimental exact revision patch

`revision_patch` inherits Default for all features except Knowledge revision. Its workflow attempts an exact-base text/claim patch for simple review turns. Only uniquely matched, non-overlapping edits against the unchanged base and canonical claim bindings can become a review proposal. Ineligible or invalid patches fall back to the ordinary revision agent once. Native validation and explicit user application remain mandatory; execution provenance identifies the actual accepted strategy. This profile is experimental, not a latency guarantee.

### Bounded compact revision experiment

`revision_patch_compact` changes only Knowledge revision. It retains the full
immutable source manifest and exact reviewed article, deduplicates identical
citation identities and uses request-local aliases for the changed claim
bindings. The controller restores canonical source references before ordinary
revision validation. The configured provider timeout is one total deadline,
not two consecutive limits: the patch gets at most 30 seconds and half the
remaining budget; a fast declined/invalid patch may run the ordinary agent once
within the remaining total deadline. A transport error or patch timeout ends
the attempt explicitly rather than adding a queued retry. No edits are applied
without review.
