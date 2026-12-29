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

In AI setup, **Agent profiles** selects the feature-to-agent routing profile. Both atomic and workflow agents use the same route map for 13 public AI features. The built-in
**Default** profile is selected when the setting is absent. Select **Fast (experimental refinement)**
and save to try fewer model calls when Vault lookup is unnecessary. Explicitly selected references are
still checked, and when needed the regular retrieval path runs. Actual speed depends on the model
and task. Selecting Default restores the usual refinement path. The choice is saved locally as
`agentProfile` and applies to new refinements without changing existing tasks or provider settings.
An optional `agents.conf` next to the settings file can declare additional profiles; valid names
appear in the selector after **Reload profiles**. Version 3 uses one `agents` map with feature keys, not internal operation keys.
Version 1 and 2 local configurations migrate in memory without rewriting them.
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

The experimental `latency` profile changes only Reports and Knowledge draft. It retains a writer-grounded evidence label instead of claiming independent report verification, and uses a compact, lossless Knowledge citation transport. It is not a measured quality or latency guarantee.

The experimental `latency_batch` profile inherits compact Knowledge and
attempts one source-bound Report generation call across task and additional
sections. It falls back to the per-task grounded workflow if the required
structural response cannot be accepted, records the actual path, and does not
claim independent verification. Default is unchanged.

The experimental `revision_patch` profile changes only Knowledge revision. It uses exact, validated edits to the existing review base where possible, otherwise runs the Default revision agent once. It does not automatically apply an edit. See [revision experiment](../testing/revision-patch-experiment.md).
