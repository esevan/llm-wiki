# Integration SDK design review (2026-12-31)

Decision: retain the isolated WASM ABI and provider-neutral security boundary;
consider the current v2 a conformance prototype, not the final SDK. Do not
freeze the public contract or wire the native application until the following
extension points have been reviewed and exercised. These are design proposals,
not implemented capabilities.

## What is valuable today

- Both examples implement provider payloads, external identities, request
  formatting and response interpretation without provider branches in Host.
- Approval binds the exact scope, target, user input, guest digest and request;
  persisted state rejects stale approval and ambiguous replay.
- The existing real WASM worker and 35 passing tests validate an executable
  contract. These are local conformance checks, not production integrations.

## Changes before stabilizing the SDK

| Area | Current limit | Design requirement |
| --- | --- | --- |
| Agent | Host calls the existing Controller separately; no guest agent API | Plugin packages optional agent declarations, instructions, workflows and typed contracts. Host executes them through the existing Controller. |
| Developer experience | Handwritten manifest, schema and Rust wire types; in-repo build | One typed contract source, generated/validated bindings, starter template, build/validate/test CLI, reusable fixtures, clear error diagnostics. |
| Ingress | `normalize` assumes already-delivered events | Generic authenticated ingress/poll scheduling, cursor and ACK persistence, batch candidates, attachment references; provider parsing and cursor semantics stay in the plugin. |
| Operations | One fixed JSON write request | Scoped named read/write capabilities supporting validated query, body/media refs, and bounded continuation steps. Plugin decides the sequence and dynamic fields; Host executes only granted capabilities. |
| Security | Path template and exact approval; plugin may supply a misleading label | Host validates declared target binding and granted scope, shows actual resolved destination and immutable effect, never trusts a label; use bounded data and explicit action provenance. |
| Receipts | Confirmed requires new remote ID; 429 is rejected | Confirmed may omit remote ID, accepted is not completion, proven no-effect retry is distinct from unknown. Persist retry budget, reconcile unknown before another approved write. |
| Packaging | v1 .llmplugin and v2 prototype .llmintegration separate | Design one user-facing install/update path with version/capability negotiation, stable IDs, settings/secret references and safe migration. Preserve v1 compatibility. |

Do not implement provider-specific API, authentication, workflow, event
parsing or business logic in native code. The Host provides bounded primitives
and enforces scope, approval, execution budgets and observability, not a new
provider-specific orchestration layer. Keep the current AgentController as
the only AI execution path.

## AI-native extension boundary

A plugin may use deterministic logic only, or declare a plugin-local Agent
or Workflow. An optional `agent.invoke` capability is a proposed shared
primitive: supply the declared agent identity and typed input, receive its
validated output. The existing Controller resolves the permitted model/profile,
loads the plugin-owned instructions and I/O contract, controls execution and
records progress. It must enforce declared tools, budget, scope and stop/cancel
semantics, not provide unrestricted agent or network access. Existing workflow
DAG and loop semantics should be reused. The Agent cannot authorize external
writes; its proposal still enters the same approval/outbox flow.

Plugin Agent calls must appear in the same AI execution history, right-side
panel and FAB as built-in operations, including running/completed/failed state,
latency, cancellation, and origin (plugin, connection, action, agent/run ID).
Never include credentials or unnecessary private payloads in execution logs.
Use the shared [naming conventions](../sdk/NAMING.md).

## Acceptance gate (proposed)

- A developer creates a third provider, e.g. email, from starter and public
  SDK without modifying any Host source, schema validator or AgentController.
  Measure setup steps and provider-only code, and run the same conformance CLI.
- Jira retrieves available transitions and dynamic required fields, then
  confirms a 204 with no invented ID. Slack file upload exercises multiple
  bounded calls and approved file references, plus HTTP 200 `ok:false` and
  429 Retry-After. Email 202 is accepted, not delivered; timeout after dispatch
  is unknown and cannot be automatically resent.
- Test ingress scope, repeat delivery, cursor restart, attachment limits,
  provider-originated echo, exact target binding, plugin upgrade/revocation,
  parallel connection isolation, bounded continuation and crash recovery.
- Two plugin-defined Agents (one deterministic plugin and one AI-enabled
  plugin) use the same runtime, with no provider-specific Controller branch.
  Verify AI logs, right panel and FAB, progress, validation and cancellation.
- Build and install on a clean developer machine; end users need neither
  Rust nor Node. Test package validation/migration and the existing v1 collector.
  Real external account testing is separate and requires authorized test accounts.

Provider stress cases: [Jira transitions](https://developer.atlassian.com/cloud/jira/platform/rest/v3/api-group-issues/),
[Slack file upload](https://docs.slack.dev/reference/methods/files.getUploadURLExternal/),
[Graph sendMail](https://learn.microsoft.com/en-us/graph/api/user-sendmail).
