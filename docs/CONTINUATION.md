# LLM Wiki continuation handoff

## Current reference

- Use the [feature guides](features/README.md) for user-facing behavior and the
  [architecture](architecture.md) for runtime boundaries. Read the
  [desktop E2E runbook](testing/desktop-e2e-runbook.md) before making release claims.
- The white theme landed in `3898f3f`. All six primary views, the introduction, and
  Vault setup were reviewed with synthetic data in macOS WebKit. The frontend build
  passed; 640 tests passed and the same two tests failed on the unchanged baseline
  (relative links in Reference Viewer and production interactive-source discovery).
  This was not an installed-package acceptance run.
- The native SQLite schema is v37. Consult the
  [migration guide](database-migrations.md) and migration source for upgrade contracts.
- Input plugins use portable WASM in supervised app-owned stdio workers, manifest-defined settings, and
  durable Capture receipts before acknowledgement. See the [plugin guide](features/input-plugins.md).
  Native tests and the focused macOS debug desktop E2E cover portable install,
  generated settings, accepted/rejected/unsupported files, Capture and archive ACK.
  Live-model screening quality and signed release acceptance were not measured.
- [Plugin SDK 0.1.0 Developer Preview](../plugins/sdk/README.md) includes
  the provider-neutral bidirectional conformance prototype, not native
  write-back or real external account integration. The [design review](../plugins/integration-sdk/DESIGN_REVIEW.md)
  records native and AI execution integration gates.
- Build and test in a [dedicated worktree](worktree-workflow.md). Do not use a
  personal Vault or live provider for synthetic checks.

## Evidence boundaries

Keep dated results pinned to their source revision and platform. A local code change,
a remote push, a signed artifact, and an installed app are separate claims. The
[prior handoff log](https://github.com/esevan/llm-wiki/blob/3898f3f/docs/CONTINUATION.md)
preserves historical investigations, local worktrees, and verification details.
