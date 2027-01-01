# LLM Wiki Plugin SDK — 0.1.0

Developer preview. Build portable WASM plugins without modifying the Host.
The SDK is maintained as repository source; no public package registry
or released application version is implied.

## Choose the right entry point

| Capability | Contract | Status | Example |
| --- | --- | --- | --- |
| Collect data into Capture | Input protocol 1 | implemented in desktop source | [Static note](../examples/static-note/), [Filesystem](../filesystem/) |
| Bind external objects and write back | Integration protocol 2 | executable conformance prototype only | [Jira](../integration-sdk/examples/jira/), [Slack](../integration-sdk/examples/slack/) |
| Plugin-owned AI Agent / Workflow | proposed `agent.invoke` | not implemented | [Design review](../integration-sdk/DESIGN_REVIEW.md) |

The SDK release version (`0.1.0`) is independent of the integer protocol
version. See [version policy](VERSIONING.md), [change history](CHANGELOG.md)
and [naming conventions](NAMING.md). [한국어](README.ko.md).

## 1. Set up the development environment

From the repository root, use a pinned checkout containing this SDK. Node
22.13+ is needed for the integration harness (`node:sqlite`), and Rust/Cargo
must support the `wasm32-unknown-unknown` target. Install the repository's
locked Node dependencies and Rust target. End users will not need Rust or
Node for an imported WASM plugin.

```sh
rustup target add wasm32-unknown-unknown
node plugins/sdk/check-version.mjs
```

On a fresh machine, fetch locked Cargo dependencies before using integration
builds (`cargo fetch --locked --manifest-path <guest/Cargo.toml>`). The
integration packager deliberately builds offline. See the repository's
worktree guidance before installing dependencies into a shared cache.

## 2. Create an input plugin

Start with the [static-note example](../examples/static-note/). For an
independent plugin, create a directory with the same layout; copy only source
and manifest files, not `target`, `dist`, or built WASM.

```text
plugins/examples/my-collector/
  manifest.json
  guest/
    Cargo.toml
    Cargo.lock
    src/lib.rs
```

Declare a stable ID, name, release and settings in `manifest.json`. Use the
[input manifest schema](../manifest.schema.json) for supported fields and
capabilities. Change the Cargo package name and generate/update its lockfile
with `cargo generate-lockfile --manifest-path <guest/Cargo.toml>`.
Within this layout, the Rust dependency is:

```toml
[dependencies]
llm-wiki-plugin-sdk = { path = "../../../sdk/rust", version = "=0.1.0" }
```

Keep `plugin!(dispatch)` as the ABI entry point; implement `scan` and `ack`.
Return stable external IDs, normalized content and a receipt. Return no item
for a known event. Do not consume a source before successful durable Capture
acknowledgement. For files, use scoped `list`, `read` or `read_ref`, not OS
paths or ambient filesystem access. For structured sources, see the
[input plugin contract](../README.md).

```sh
# Build and validate a known example first.
node plugins/build.mjs plugins/examples/static-note
# For your own plugin, replace the directory with its actual location.
node plugins/build.mjs plugins/examples/my-collector
```

The builder produces `dist/<cargo-package>.llmplugin`. On the desktop build
that contains input plugins, install the package through Settings → AI setup →
Input plugins; it is disabled by default. Review settings and grants, enable,
and run a synthetic Capture. Confirm the receipt, deduplication and any
approved source archive; inspect errors in the settings widget. Never test with
production folders or sensitive files first. Current ABI, limits and native
installation are documented in [Input plugin SDK](../README.md).

## 3. Create an integration plugin (protocol 2 prototype)

Use the [Jira or Slack example](../integration-sdk/README.md#two-provider-examples)
for manifest layout, binding/action schema, methods and test fixtures.
Copy source to a new sibling directory, set a unique ID and Cargo package name,
and update the lockfile. The SDK dependency in that layout uses
`../../../../sdk/rust` and should pin `=0.1.0`.

The three handlers are pure provider-specific transformations:

| Handler | Receives | Returns |
| --- | --- | --- |
| `normalize` | untrusted provider event | normalized candidate, stable event/target keys, opaque target, or ignored |
| `prepare` | declared action, target, schema-validated input | exact declared HTTP capability, method, relative path, body |
| `interpret` | action and actual transport outcome | confirmed/accepted/rejected/unknown receipt |

For example, [Slack's implementation](../integration-sdk/examples/slack/guest/src/lib.rs)
keeps the thread timestamp in its own target and turns `reply_thread` into a
request plan. The generic Host checks capability, account, binding and user
approval before dispatch. Use `dispatch(request, on_request)` and `plugin!`
from the Rust SDK; do not implement credentials, transport or approval in a
guest. See the [wire schema](../integration-sdk/protocol.schema.json) and
[manifest schema](../integration-sdk/manifest.schema.json).

```sh
node plugins/integration-sdk/build.mjs plugins/integration-sdk/examples/jira
node plugins/integration-sdk/build.mjs plugins/integration-sdk/examples/slack
mkdir -p .tmp
node --test plugins/integration-sdk/tests/conformance.test.mjs
```

Prerequisite: a verified debug desktop binary containing the existing WASM
worker; override `LLM_WIKI_PLUGIN_WORKER` if it is not at the default path.
Output packages are `.llmintegration`; **the desktop importer does not accept
these prototype packages yet**. The test harness uses real WASM execution,
SQLite and mocked HTTP; it does not access a provider account. Add a fixture
for each provider method and each error/receipt case before proposing changes.

## 4. Test before distributing

- Validate manifest, schema, version, package and WASM imports/exports.
- Cover normal input, repeated/conflicting IDs, missing or malformed fields,
  oversized input, scope/connection isolation and rejected content.
- For integration actions, check exact target and payload, no unapproved
  dispatch, cancellation and stale approvals, provider failure, timeout and
  unknown result after restart; never auto-retry an unknown write.
- Verify no provider-specific Host changes; compare the current integration
  acceptance gates in the [design review](../integration-sdk/DESIGN_REVIEW.md).
- Record actual test results, module size and runtime/version requirements.
  Do not claim production readiness from mocked API tests.

For future AI-enabled plugins, the extension must reuse AgentController,
plugin-owned agent definitions and the shared AI execution history/right
panel/FAB, with independent write approval. No guest AI capability is available
in 0.1.0; see the design review before designing the next protocol version.

## Reference and troubleshooting

- [Input protocols and install](../README.md), [Integration reference](../integration-sdk/README.md)
- [Protocol 2 wire JSON](../integration-sdk/protocol.schema.json), [Rust source](rust/src/lib.rs)
- [Naming](NAMING.md), [Version compatibility](VERSIONING.md), [Changelog](CHANGELOG.md)
- Build fails on missing WASM target: install the Rust target and check Cargo's
  dependency cache. Validate guest path and lockfile before changing the Host.
- Package invalid: inspect the exact schema/version error; no arbitrary imports,
  absolute transport paths or arbitrary code execution are permitted.
- Action rejected: check the connection/binding/schema/grant, not just the
  response status. Unknown means the result must be reconciled before reissue.
