# Input plugins

**English** | [한국어](input-plugins.ko.md)

Input plugins collect external work context while LLM Wiki is running.
In **Settings → AI setup → Input plugins**, select **Configure** to open
the plugin's own settings widget or its ingestion log. An enabled plugin
runs automatically; a newly installed package is always disabled.

```mermaid
flowchart TD
    P[Manifest + WASM] --> H[Supervised Plugin Worker]
    P --> U[Declarative Settings Widget]
    U --> H
    H <-->|Approved list / read| B[Capability Broker]
    H --> S[Mandatory AI Screening]
    S -->|Accept| C[Durable Capture]
    S -->|Reject / review / failure| L[Ingestion Log]
    C --> A[ACK to plugin]
    A -->|Authorized archival request| B
```

## Filesystem

Choose a dedicated directory outside the Vault and application data,
enable intake, and save. The WASM collector walks subdirectories, selects
supported UTF-8 notes and images, and transforms them into candidates using
the host's generic scoped file APIs. Accepted source files are removed from
the drop folder after their original bytes have been preserved in
`.llm-wiki-processed`. Failed, suspicious, rejected, or unsupported files
remain in place. A new file is not considered a Task until the mandatory
screening step accepts it and the existing Capture workflow runs.

The ingestion log shows recent files, processing status, error details,
the screening reason and Capture ID. Retry a review without bypassing
screening. Text: up to 20 KB. PNG, JPEG, GIF or WebP: up to 2 MB.
Allow for the 10-second polling interval and the configured AI's latency.

![Filesystem settings](images/input-plugin-settings.en.png)

![Ingestion log](images/input-plugin-log.en.png)

## Install and develop

Import a single `.llmplugin` file (manifest and WASM binary together).
No separate runtime or executable path needs to be installed. The app
renders the declared controls and displays its source permission before
enablement. The plugin runs in an application-owned worker with bounded
execution and no ambient OS access. See the [SDK and build guide](../../plugins/README.md)
and [sample plugin](../../plugins/examples/static-note/).

For each input, native validation, mandatory tool-free Agent screening,
deduplication and durable Capture storage remain host responsibilities.
Plugin code cannot create/approve Tasks or publish Knowledge directly.
Incoming content may be sent to the configured provider for screening.
Do not put credentials in settings. A separate file read scope does not
grant arbitrary native execution or unrestricted networking.
