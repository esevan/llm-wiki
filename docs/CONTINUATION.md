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
- The native SQLite schema is v34. Consult the
  [migration guide](database-migrations.md) and migration source for upgrade contracts.
- Build and test in a [dedicated worktree](worktree-workflow.md). Do not use a
  personal Vault or live provider for synthetic checks.

## Evidence boundaries

Keep dated results pinned to their source revision and platform. A local code change,
a remote push, a signed artifact, and an installed app are separate claims. The
[prior handoff log](https://github.com/esevan/llm-wiki/blob/3898f3f/docs/CONTINUATION.md)
preserves historical investigations, local worktrees, and verification details.
