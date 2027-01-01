# SDK changelog

## 0.1.0 — 2026-12-31 (developer preview)

- Input protocol 1: WASM ABI, manifest-driven settings, scoped file reads and
  source acknowledgement after durable Capture; package `.llmplugin`.
- Integration protocol 2 prototype: `normalize`, `prepare`, `interpret`,
  manifest and wire schemas, `.llmintegration` package, Jira/Slack examples
  and SQLite conformance host with mock HTTP and existing real WASM worker.
- Common naming, developer guide, versioning and design-review gates.
- Verification: 33 integration conformance checks and 2 legacy worker smoke
  checks passed on macOS arm64 before documentation updates; no live account
  tests, public release, integration installation, or native Agent invocation.
  These limitations are tracked in the integration design review.
