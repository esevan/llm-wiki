# Declarative agents

A logical operation has a contract, and a routing profile chooses the agent that
implements it. Both agent types use the same embedded catalog.

- `operation-contracts.yaml` at the repository root defines the versioned
  operation input, output and fixed prompt template. The controller inserts the
  selected atomic agent's strategy in that template; user context is passed as
  data. Strict JSON Schema and semantic/source validation still belong to the
  native domain. Native workflow contracts name the arguments and outputs of
  their native domain runners; those runners enforce their actual data types,
  evidence, approval and persistence requirements.
- `agents/<id>/agent.yaml` declares `type: atomic` or `type: workflow`,
  a stable implementation ID/version, and the operation contract ID/version.
  Atomic agents also declare model-selection tasks and shared policy references.
- Atomic `AGENT.md` is in the [Claude Code subagent Markdown format](https://code.claude.com/docs/en/sub-agents):
  YAML frontmatter with a hyphenated `name` and `description`, followed by the
  strategy/system prompt. Copy a file into an appropriate Claude agents
  directory to reuse the strategy. LLM Wiki parses the Markdown without
  sending its frontmatter. The adjacent YAML, operation templates, application
  tools, typed schemas and native state handling are LLM Wiki-specific; Claude
  Code does not execute these native workflows or inherit their guards.
  The two shared distillation prompts include the exact shared policy text;
  the catalog rejects drift from the canonical policy.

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
policies: [first_person]
user_profile: true
```

```markdown
---
name: capture-distillation
description: Distill a capture into grounded work.
---
Extract the user's explicit intent and retain the original evidence.
```

This is a short illustration of the format, not the complete shipped prompt.
An operation spec includes an input format and required input fields, an
output format, named schema and required output fields, and its fixed prompt
template. The controller combines the template with the strategy and passes
the contract's real strict response schema for structured operations.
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

[agents.conf](../agents.conf) uses version 2 with one `agents` map. An
operation may select an atomic or workflow implementation that satisfies its
native contract:

```yaml
version: 2
profiles:
  default:
    agents:
      capture_distillation: capture_distillation
      reference_aware_preview: reference_aware_preview_workflow
  fast:
    extends: default
    agents:
      reference_aware_preview: reference_aware_preview_fast_workflow
```

A local optional file beside settings.json overlays the bundled profiles;
reload profiles in AI setup and explicitly save the chosen one. Version 1
local overlays with separate `agents` and `workflows` maps are converted
in memory without rewriting their files. The prior valid identity mapping
for `knowledge_draft` becomes `knowledge_draft_generation` (the standalone
generation adapter); the compound `knowledge_draft` operation retains its name.
Invalid profile names, cycles, unknown agents and incompatible contracts fail
closed.

Fast remains experimental: it may finish a grounded refinement in one model
call, but explicit references or required retrieval select the existing exact
retrieval/finalizer path. Invalid experimental output falls back to the default
flow without changing canonical Task state. Actual executing prompt identity
and version continue to be persisted.

Matching a declared contract is necessary but not sufficient for arbitrary
agent swaps. Existing native atomic operations retain their concrete identity
for semantic and provenance compatibility, and compound operations use their
explicitly supported workflow variants. Fast is the current non-identity route;
the same YAML keys do not imply permission to run an arbitrary implementation.
