# Input plugin SDK v1

One portable `.llmplugin` is a JSON envelope containing a versioned
[manifest](manifest.schema.json) and a base64 WebAssembly module
([package schema](package.schema.json)). The host validates the package,
imports it **disabled**, stores the module and SHA-256 digest in SQLite, and
renders the widget from the manifest. It never launches a plugin-specified
executable. The built-in Filesystem collector ships as the same WASM ABI.

Start with the [SDK 0.1.0 developer guide](sdk/README.md).

See the [SDK naming conventions](sdk/NAMING.md) before defining new IDs.

## Create a plugin

Use [static-note](examples/static-note/) as a starter and the
[Rust SDK](sdk/rust/src/lib.rs). Developers need Rust with the
`wasm32-unknown-unknown` target and Node to build; users need neither.

```sh
rustup target add wasm32-unknown-unknown
node plugins/build.mjs plugins/examples/static-note
```

Import the resulting package from Settings → AI setup → Input plugins.
Configure fields and permissions, then enable and save.
Other languages may implement the same ABI: use a core WASM v1 module,
not a WASI component. There is no language-specific runtime on the user PC.

## Contract

| Interface | Input | Output |
| --- | --- | --- |
| scan | version, settings, known IDs, optionally source data | items and errors |
| ack | externalId, receipt, captureId, settings | acknowledged, optional disposition |
| fs.list | relative directory (empty for root) | name, kind, size, age |
| fs.read | relative file and maxBytes | base64 bytes, opaque source ID |
| fs.read_ref | relative file and maxBytes | opaque blob reference, without copying bytes into guest memory |
| HTTPS JSON source | user-configured fixed HTTPS URL in manifest | bounded JSON passed into scan |

Host-owned directory capability uses a scoped directory handle, rejects path
traversal and symlinks, and never grants writes to guest code. The guest
defines its own selection/recursion, decoding, candidate and error policy.
For a consuming collector declare source.consume=true and return
disposition="archive" from ack. Only the host can archive the exact original
bytes after durable Capture creation and successful receipt validation.
Read-only collectors omit consume and disposition; source files remain.
A guest receipt cannot name a file it did not read during that scan.

Guest imports: only optional llm_wiki.host_call(ptr,len,out,capacity) -> i32.
The Rust SDK provides list/read convenience functions. Input/output use
UTF-8 JSON and the required exports memory, alloc(i32)->i32,
handle(i32,i32)->i64 (high 32 bits result pointer, low 32 bits byte size).
The host creates fresh memory for every invocation. No WASI, arbitrary
executables, OS shell, app IPC, provider credentials, or raw network access.
Future capabilities can be separately versioned and authorized without
changing existing collectors. The HTTPS source is fixed by the user;
it makes a read-only public HTTPS request without redirects, credentials,
or proxy environment settings. Secret storage/authenticated HTTP and
general-purpose persistent guest state are not yet supported.

## Execution and safety

The application launches its own bounded stdio worker, not plugin binaries.
The worker interprets WASM using Wasmi (no JIT) with a 32 MiB linear memory
limit, fuel metering, 6 MiB wire limit and 15-second process timeout.
The manifest is at most 64 KiB, module at most 1 MiB, package at most 1.5 MiB.
File capability calls and read bytes are bounded; the host additionally
validates images/text, deduplicates, screens with the existing AgentController,
persists Capture and ACK receipts, and triggers the existing intake workflow.

Installation does not grant publisher identity or signature trust; the SHA-256
digest checks stored bytes, not publisher identity. Review source permissions
before enabling third-party plugins. Distribution is a portable local package;
there is no marketplace, automatic update service, or native executable fallback.

## Local worker performance

2026-12-31, macOS arm64 debug desktop executable, 10 cold workers per case.
Includes process startup, module validation/interpretation, filesystem capability
calls and JSON IPC; excludes the 10-second polling cadence and AI inference.

| Fixture | p50 | p95 |
| --- | ---: | ---: |
| Empty folder | 33.7 ms | 38.4 ms |
| Four synthetic notes | 121.7 ms | 124.2 ms |
| 2 MiB synthetic image blob | 186.3 ms | 187.7 ms |

The binary reference path avoids copying large base64 image bodies through
guest memory. The image fixture measures transport, not image validity or AI
quality. Run `node scripts/bench_input_plugin.mjs <executable>` to repeat.

## Bidirectional integration SDK v2

The [Integration SDK](integration-sdk/README.md) defines a provider-independent
contract and executable conformance reference for Jira and Slack inbound and
outbound flows ([Korean](integration-sdk/README.ko.md)).
The v2 prototype runs packaged guests through the same WASM worker but is
not enabled in the desktop app yet; no live external API is called.
