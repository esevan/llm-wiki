# Plugin SDK naming conventions

Applies to new v1 input collectors and v2 integrations. Existing identifiers
remain valid; naming is part of the persisted API, not a cosmetic label.
The v2 integration is a conformance prototype, not yet an installable app
feature. Recommendations for future features below do not add capabilities.

## Identifiers and files

| Item | Convention | Example |
| --- | --- | --- |
| Plugin ID (`id`) | lowercase snake_case; stable, publisher-qualified for third-party distribution | `acme_jira`, `acme_slack` |
| Action ID (`actions[].id`) | lowercase snake_case, verb_object; unique within a plugin | `add_comment`, `reply_thread`, `transition_issue` |
| Qualified action reference | `<plugin_id>.<action_id>`; connection selected separately | `acme_jira.add_comment` |
| Host event | `domain.object.past_tense` with snake_case segments | `task.work_log.created`, `chat.action.requested` |
| Capability name | `resource.verb`, provider-neutral for Host primitives | `fs.read`, proposed `agent.invoke` |
| Settings keys (v1) | lower snake_case | `scan_interval` |
| JSON object fields | lower camelCase; IDs end in `Id`, versions in `Version`, references in `Ref` | `eventKey`, `targetLabel`, `remoteId` |
| JSON discriminator values | lower snake_case | `not_sent`, `dispatching`, `unknown` |
| Rust type / variant | PascalCase | `Transport`, `Receipt::Confirmed` |
| Rust function / field | snake_case | `on_request`, `remote_id` |
| Directory / Cargo package | kebab-case | `jira-integration-example` |
| Existing declaration files | preserve project conventions | `agent.yaml`, `AGENT.md`, `manifest.json` |
| JSON Schema file | descriptive kebab-case plus `.schema.json` | `protocol.schema.json` |

Current v1/v2 manifest ID validation permits `[a-z0-9_-]{1,64}`; new IDs and
v2 action IDs should use snake_case, but names already shipped must not be
renamed silently (e.g., `static-note-example`, `jira_example`, `transition`).
Display names and translated labels may change independently of IDs.
Use exact protocol identifiers as defined; do not translate them in code.

## Semantic distinctions

- `pluginId`: stable package identity. `connectionId`: one configured
  installation/account. Never put usernames, tokens or tenant details into
  a plugin ID. `actionId`: operation local to the plugin, not a connection.
- `eventKey`: opaque, stable identity of one external event or revision.
  `targetKey`: opaque, stable identity of its external object/thread.
  `targetLabel`: mutable user-facing label. `target`: provider-owned data.
  Host treats these as opaque; Jira `issueId` and Slack `threadTs` belong
  exclusively to their respective adapters. External keys are not Task IDs.
- `state` is the wire receipt discriminator; `status` is a persisted
  lifecycle field or an HTTP status. Preserve the defined enum semantics.
- `version` is the integer contract/ABI version; `release` is the plugin
  release version (SemVer). A digest is content identity, not a version or
  publisher signature. Breaking changes need a new negotiated wire version
  or an explicit migration, including persisted bindings and approvals.
- Host commands use verb names (`normalize`, `prepare`, `interpret`); events
  describe facts, not instructions. Do not encode outside-provider names or
  behavior in Host-side shared event or capability identifiers.

## AI extension naming (proposed; not implemented)

Reuse the existing AgentController and `agent.yaml` / `AGENT.md` conventions.
A plugin-local `agent_id` is snake_case (e.g. `summarize_issue`); a qualified
registry reference is `<plugin_id>.<agent_id>`. Distinguish an agent from an
external action and from an execution (`agentRunId`). Workflows keep existing
`depends_on` naming. Agent declaration, instructions, workflow and I/O
contract belong to the plugin; model choice/execution and progress reporting
are Host services. A plugin-provided agent must be visible in the same AI
execution log, right-side panel and FAB as built-in agents. Log plugin,
connection, action, and agent/run identity, while redacting secrets and
unneeded private input. No additional provider-specific Host agent code.

## Review gate for every new plugin

Choose names before coding; validate against the applicable manifest and wire
schemas, verify IDs are unique and stable, and exercise a fresh package in the
conformance harness. Never change an existing name merely to satisfy a style
rule. The same naming convention applies to documentation, examples and
future scaffolding. IDs are machine-readable, labels are user-readable.
