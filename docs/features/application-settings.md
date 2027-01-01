# Application settings storage

**English** | [한국어](application-settings.ko.md)

LLM Wiki stores application settings, including the API key, in one user-owned JSON file:

```text
~/.llm-workbench/settings.json
```

On Windows, `~` is the current user profile, so the path is
`%USERPROFILE%\.llm-workbench\settings.json`. The file contains the selected Vault path,
first-run state, explicit locale choice, provider endpoint and model routing, report language, and
background worker count, and API key. The API key is never returned through the UI or MCP, and it
is never written to the Vault or application database. A blank API-key field preserves the stored
key while other provider settings are updated.

AI setup exposes a shared **AI request timeout (seconds)** for all provider HTTP requests, including streaming conversations and connection tests. It accepts whole seconds from 1 to 3600 and defaults to 180 when the field is absent. The JSON provider field is `requestTimeoutSeconds` (`request_timeout_seconds` in the configuration API). Saving changes the deadline for new requests without restarting; requests already running retain their deadline.

In AI setup, the optional **Personal profile** stores a name and comma-separated aliases
in the local settings document as `userProfile` (`name` and `aliases`). New AI-generated
Capture and Task prose is written from the user's perspective even if the profile is blank.
When present, the profile is sent to the configured AI provider only as identity context for
relevant generation requests, including report drafting and verification. It is not evidence
of authorship, action, or authorization. Saving or clearing the fields affects new requests
without restart; raw sources, existing drafts and Vault data are not modified.

In AI setup, **Agent profiles** selects the feature-to-agent routing profile. Both atomic and workflow agents use the same route map for 15 public AI features. The built-in
**Default** profile is selected when the setting is absent. Select **Fast (experimental refinement)**
and save to use six optimized feature routes: refinement preview and turn, reference
investigation, Knowledge draft, report generation and Knowledge revision. The historical
Optimized profile was measured at source `0325c2628c62`; this promotion does not constitute
a new measurement. The nine other features inherit Default. Fast reports retain
source/quote/scope checks but use writer-grounded evidence without independent semantic
review; Default retains the independent review. Explicitly selected references are
still checked, and when needed the regular retrieval path runs. Actual speed depends on the model
and task. Selecting Default restores the usual refinement path. The choice is saved locally as
`agentProfile` and applies to new refinements without changing existing tasks or provider settings.
Select **Import .conf** to choose a standalone profile file using the desktop file chooser.
A UTF-8 file up to 64 KiB with a unique lowercase filename, for example `my-fast.conf`,
can contain only the overrides you need:

```yaml
# my-fast.conf
agents:
  task_refinement_preview: reference_aware_preview_fast_workflow
```

Omitted features inherit Default automatically. Optionally add `extends: fast` (or another
existing profile) for an explicit parent. The file is not a root `agents.conf` registry.
The app validates its YAML, filename, feature keys, registered agent contracts, and the
complete effective inherited map before registering it. Built-in or existing names
cannot be overwritten. Rejected files and cancelled pickers do not change the selection.
Successful import registers a local copy in `imported-profiles/` and updates the separate
managed `imported-profiles.conf` registry; manual configuration and settings are preserved.
The imported profile is selected in the dropdown, but **Save agent profile** is still
required to activate it. Reloading or restarting retains the imported profile.

An optional `agents.conf` next to the settings file can declare additional profiles; valid names
appear in the selector after **Reload profiles**. Version 4 registers a separate relative profile file with `import` for every profile name.
The imported file uses one `agents` map with feature keys, not internal operation keys,
and may use `extends` to inherit another profile. Built-in files are embedded in the app;
local imports must stay beside or below the local configuration directory.
Existing inline version 1, 2 and 3 configurations remain readable without rewriting them.
See the [agent catalog](../../agents/README.md) for contracts and DAG examples. Invalid
configuration or selections do not silently overwrite the saved profile.

AI setup also shows the active Vault path. Change Vault location opens the native folder picker and
restarts the app with the selected folder. Regenerate embeddings scans the current Vault and rebuilds
semantic embeddings for its Markdown documents using the bundled model; it does not delete Vault files
or application records.

The current settings document is version 2. `introCompleted` is written as `false` only for a
genuine new installation and becomes `true` when the introduction is skipped or completed. A
missing field means an installation predates the introduction, so upgrades do not unexpectedly
show first-install motion.

A process-wide `SettingsStore` singleton owns all settings reads and writes. It loads each settings file once and serves immutable snapshots to the system. Updates serialize through its lock, replace the file atomically, and publish the new snapshot only after a successful write. Failed writes preserve the previous in-memory values. Isolated application homes keep separate snapshots. Manual edits to the JSON file require restarting the app. On Unix, the directory is
restricted to mode `0700` and the file to `0600`. Workflow records, indexes, jobs, notifications,
and generated application state remain in the platform application-data SQLite database.

When upgrading from a version that stored settings in SQLite, the native startup path imports the
legacy Vault, locale, and provider values only if `settings.json` does not exist. Existing database
rows are left intact for rollback safety but are no longer read or updated after migration. New
databases do not create the old settings tables.

`LLM_WORKBENCH_HOME` may redirect the settings directory for isolated development and automated
tests. Production packages always use the current user's home directory unless that explicit
process-level override is supplied.

## Structured output compatibility

Structured AI operations require an OpenAI-compatible Chat Completions endpoint and model supporting strict `response_format` JSON Schema. Every structured request sends its actual schema; the model-list connection test alone does not prove this capability. A provider rejection is reported explicitly and never retried without the schema. There is no new model call or schema-free fallback. Other vendors' native API formats are not adapters supported by this application. Free-form streamed chat and Codex Task execution keep their existing text contracts.

The protocol follows the [official Structured Outputs guide](https://developers.openai.com/api/docs/guides/structured-outputs). Custom compatible endpoints must honor the same contract; local tests do not establish compatibility with every provider or model.

Input plugin manifests, non-secret widget configuration and ingestion receipts are stored in local SQLite. Imported plugins are disabled until explicitly activated. See [Input plugins](input-plugins.md).
