# Bidirectional integration SDK v2 (conformance prototype)

This is an executable SDK and security contract, not an installed integration
feature. Both examples compile to core WASM and execute using the existing
application-owned Wasmi worker. The reference host uses SQLite and a **mock
transport**, never a live provider, credential, or production Task database.
The desktop v1 importer and Filesystem plugin remain unchanged.

## Responsibility boundary

| Host (generic) | Plugin (provider-specific) |
| --- | --- |
| Scoped connection and explicit capability grants | Provider event and object formats |
| Event subscription routing and source provenance | Stable event/target keys, normalize, dedup identity |
| Capture screening, candidate selection, durable binding | Jira ADF, issue transition ID, Slack channel/thread timestamp |
| Existing AgentController supplies input matching action schema | Manifest actions, descriptions, target/input schema |
| Approval over connection, binding, exact transport request | Translate reviewed input into provider request |
| Validate approved capability and execute bounded transport | Interpret provider response as receipt |
| Store state and prevent unsafe replay | Provider-specific reconciliation strategy (future) |

No provider names, API paths, IDs or response fields are hard-coded into
the reference host. No plugin credentials or direct network access are
provided to guests. The host never asks a guest to choose an account, sign
a request, read arbitrary Task data, or authorize an external write.

A plugin's normalized source content and labels remain untrusted data.
The host owns screening, approval UI, event provenance and account grants.
An untrusted captured string containing `@jira` is not an actionable user
mention. An explicit user action uses a structured UI-originated event
and an identified connection/action/Task binding; editing a log must use a
new immutable event ID. The host must show the exact account, target and
request payload in the review; a hidden transform after approval is forbidden.

Start with the [SDK 0.1.0 developer guide](../sdk/README.md).

Follow the shared [SDK naming conventions](../sdk/NAMING.md).

See the [design review and stabilization gates](DESIGN_REVIEW.md).

## SDK contract

- [Manifest schema](manifest.schema.json): closed JSON Schema draft 7 subset,
  action descriptions, explicit event subscriptions (`task.work_log.created`,
  `task.work_log.updated`, `chat.action.requested`), typed target/input and
  constrained HTTP capability. Only closed, flat objects and bounded simple
  patterns are allowed in this prototype. New schemas are declarative.
- [Package schema](package.schema.json): `.llmintegration` JSON envelope with
  manifest and WASM bytes. Version 2 is intentionally separate from importable
  input-only v1 packages until the production integration controller exists.
- [Wire schema](protocol.schema.json) and
  [Rust SDK](../sdk/rust/src/integration.rs): version 2 JSON sent via the
  existing `alloc` / `handle` core WASM ABI.

| Method | Input | Output |
| --- | --- | --- |
| normalize | raw provider event | candidate (opaque target, stable event/target keys, normalized text) or ignored |
| prepare | action ID, plugin-owned target, typed input | declared capability, HTTP method, relative path, JSON body |
| interpret | action ID, actual transport outcome | confirmed with remote ID / accepted / rejected / unknown |
| error | invalid request or data | explicit error; never a guessed action |

`normalize` operates on input delivered by a trusted scoped transport; a
production implementation must verify provider event signatures/account
mapping and handle poll, cursors/ACK, webhook receipt and encrypted credentials.
The SDK does not implement credential storage, actual network, MCP transport,
or a production Event Bus. The existing input-only scan/ACK ABI remains
available. The examples accept synthetic provider events, not a live webhook.

## Two provider examples

[Jira](examples/jira/manifest.json) supports issue and comment activity,
issue renames, ADF comment generation and explicit status transitions.
Its stable issue ID, not the mutable issue key, is the target identity;
comment/issue changes use stable provider event or revision IDs.
[Slack](examples/slack/manifest.json) normalizes message events and uses
the root `thread_ts` (or root message `ts`) with channel ID, not merely
the most recent message. Bot messages are ignored in the example. It posts
to the same thread, never blindly to the whole channel.
See [sequence diagrams (Korean)](sequence-examples.ko.md).

The examples deliberately implement provider payload decoding and response
semantics independently. Jira comment success is HTTP 201 with a comment
ID; 204 transition is recorded as accepted without a new remote receipt.
Slack HTTP 200 with `ok:false` is a rejection. The host cannot substitute
a generic Boolean for either result.

Primary contracts:
- [Jira Cloud webhooks](https://developer.atlassian.com/cloud/jira/platform/webhooks/)
- [Jira Cloud comments](https://developer.atlassian.com/cloud/jira/platform/rest/v3/api-group-issue-comments/)
- [Jira Cloud issues and transitions](https://developer.atlassian.com/cloud/jira/platform/rest/v3/api-group-issues/)
- [Slack Events API](https://docs.slack.dev/apis/events-api/)
- [Slack chat.postMessage](https://docs.slack.dev/reference/methods/chat.postMessage/)

## Durable action state

```mermaid
stateDiagram-v2
    [*] --> pending: save immutable plan
    pending --> approved: approve fingerprint
    pending --> cancelled
    approved --> cancelled
    approved --> dispatching: atomic claim
    dispatching --> confirmed: remote ID
    dispatching --> accepted: accepted without record
    dispatching --> rejected: explicit rejection
    dispatching --> unknown: crash / timeout / invalid receipt
```

A connection is read-only by default; grant each action separately. The
scope (account or workspace) is immutable, and binding/config revision,
plugin digest, action input and exact request are fingerprinted together.
Stale or revoked approval is blocked before dispatch. Never auto-replay
`unknown`, including restart after an atomic claim. A later reconciliation
must establish whether the provider acted before a new approved write.
The reference SQLite controller is single owner; it marks incomplete
`dispatching` rows unknown on startup. The real app needs an exclusive
execution lease and integration with its own transaction/queue.

## Build and run conformance

Prerequisites: repository dependencies installed, Node 22.13+ (uses
`node:sqlite`), Rust `wasm32-unknown-unknown`, locked Cargo dependencies,
and an existing LLM Wiki debug executable that contains
`--input-plugin-worker` (from the input-plugin branch). The reference
uses the repository's pinned Ajv dependency. On a clean developer machine
prime Cargo's dependency cache first; the example build is deliberately
offline. No end-user Node or Rust dependency is introduced.

```sh
node plugins/integration-sdk/build.mjs plugins/integration-sdk/examples/jira
node plugins/integration-sdk/build.mjs plugins/integration-sdk/examples/slack
mkdir -p .tmp
node --test plugins/integration-sdk/tests/conformance.test.mjs
# Optional backward compatibility smoke tests after rebuilding both legacy guests:
cargo build --locked --offline --manifest-path plugins/filesystem/guest/Cargo.toml --target wasm32-unknown-unknown --release
cargo build --locked --offline --manifest-path plugins/examples/static-note/guest/Cargo.toml --target wasm32-unknown-unknown --release
node --test plugins/integration-sdk/tests/legacy-smoke.test.mjs
```

Set `LLM_WIKI_PLUGIN_WORKER` to a different verified app binary if needed.
The test suite imports the actual packaged WASM module and uses native worker
IPC for each method, with isolated SQLite DBs and a deterministic screening
stub, not live AI or production provider APIs. The two v1 guest crates
also build with the unchanged `plugin!` ABI.

### Verification — 2026-12-31 (macOS arm64)

33/33 conformance scenarios passed with the real Wasmi worker and mock HTTP.
Coverage includes input screening, duplicate and conflicting events,
account isolation, Task selection, mutable Jira key vs stable ID,
Slack root vs replies, invalid schema/approval, unauthorized or revoked
capability, malicious path, exact ADF/Slack request, provider-specific
receipts, unknown timeout, crash/reopen, stale binding and tampering.
Example module sizes: Jira 90,050 bytes; Slack 79,781 bytes.
Run time for this suite was approximately 2.63 s on the cached debug app;
this is a local contract test, not production API or AI latency.
Filesystem and static-note v1 release WASM builds and 2/2 worker smoke tests passed.

Production integration remains a separate step: native event bus/DB,
scoped provider transport with authenticated ingress, secure secret
handling, declarative Agent operation, approval UI and real account testing.
No application UI or real external transmission was altered in this SDK
change; desktop E2E was not needed for the conformance-only scope.
