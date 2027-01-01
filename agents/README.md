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

### Bounded tool loops

A tool-enabled atomic agent declares its allowed tool names in `agent.yaml`.
The tool input contracts are in [wiki-tool-contracts.yaml](../wiki-tool-contracts.yaml).
The controller validates arguments and dispatches native handlers, passes the
result back as a tool message, and validates the final output contract. The
workflow declares the loop independently of the acyclic `depends_on` DAG:

```yaml
loop:
  until: final_answer
  max_rounds: 6
  max_tool_calls: 8
transport:
  reasoning_effort: low
```

For JSON-object tool loops, a complete outer JSON code fence is accepted. A
malformed final response or domain evidence-validation failure gets at most
one corrective retry within the declared round budget; all schema and domain
checks still apply.

The limit is a maximum, not a fixed number of calls. Progress is emitted
from actual tool execution and never exposes hidden reasoning. The default
Wiki route uses `wiki_chat_low_effort_workflow`. A profile can override
`wiki_chat: wiki_chat_workflow` to use provider-default reasoning. Model
reasoning effort and workflow tool budgets are separate controls.
Available tools are enumerated per operation in [operation-contracts.yaml](../operation-contracts.yaml) under `supported_tools` (tool name → allowed scopes). An atomic `agent.yaml` may select only a subset of those names. Contracts without this field support no tools. Native dispatch implements the tool; the controller validates the declared subset and current scope.

The controller filters the declared Wiki tool catalog against the active search scopes before each request. Wiki scope enables `search_wiki`/`read_image`; Task scope enables `search_tasks`. Both enable `list_activity`/`read_document`, with native retrieval restricted to the selected sources. Disabled tools cannot be called.

The Wiki tools are read-only; `list_activity` queries dated task records and
recent Vault file modifications, while `search_wiki` serves semantic queries.
User-approved saving is a native operation.

The `input_screening` route uses a tool-free atomic agent with a strict decision
contract. Screening is mandatory and fails closed before Capture creation. See
[input plugins](../docs/features/input-plugins.md).

## Routing profiles

[agents.conf](../agents.conf) version 4 registers one imported file per profile. Each profile
selects exactly 15 user-facing AI features (an inherited profile may override only the
features it changes). Default selects workflows or atomic agents. The underlying 55
native operation contracts remain implementation interfaces, not configuration keys.
Native-owned helper paths outside the public feature surface retain their built-in implementations.

```yaml
# agents.conf
version: 4
profiles:
  default:
    import: profiles/default.conf
  fast:
    import: profiles/fast.conf
  lean_report:
    import: profiles/lean_report.conf
```

```yaml
# profiles/fast.conf
extends: default
agents:
  task_refinement_preview: reference_aware_preview_fast_workflow
```

The built-in profile files are embedded in the application binary. An optional
local agents.conf beside settings.json registers additional or overriding
profiles using the same syntax. Local import paths are relative to that
directory; each imported file is a leaf profile, not another registry.
Paths must be normalized relative .conf paths without traversal or symlink
escape. Missing files, duplicate imports or YAML keys, unknown fields,
unknown inherited profiles and inheritance cycles are errors.

In AI setup, **Import .conf** accepts a standalone profile leaf with the same
`agents` map, without the root manifest. Missing feature keys inherit Default
automatically; an explicit `extends` may reference an existing profile.
The application validates the complete effective routing map before storing
a managed copy and separate import registry. It never rewrites a user's
manual agents.conf or overwrites an existing profile name. Save the selected
imported profile to activate it.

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
reload profiles in AI setup and explicitly save the chosen one. Existing inline version 1, 2 and
3 local files migrate in memory without rewriting the source: valid redundant
identity routes disappear, and supported preview variants are preserved.
Unknown feature names and incompatible implementations fail closed.

Fast keeps its existing display name and saved key. Its six selected feature routes
are the measured Optimized bindings from historical source `0325c2628c62`: guarded
fast preview, fused turn, request-local reference aliases, compact Knowledge draft,
compact writer-grounded report (with per-task fallback), and bounded compact
Knowledge revision patch. The other nine features inherit Default. Default keeps
its independent report review. The historical results are not remeasurements of
this release. Fast may finish a grounded refinement in one model
call, but explicit references or required retrieval select the existing exact
retrieval/finalizer path. Invalid experimental output falls back to the default
flow without changing canonical Task state. Actual executing prompt identity
and version continue to be persisted.

Matching a declared contract is necessary but not sufficient for arbitrary
agent swaps: typed native operations retain their exact persisted PromptId,
and compound native operations only accept their explicitly supported graphs.
No arbitrary native graph replacement or unregistered runtime code is enabled.
