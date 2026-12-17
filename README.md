# LLM Wiki

**English** | [한국어](README.ko.md)

LLM Wiki is a local-first desktop workbench. Capture an idea, turn it into a Task, resume with the same context, and publish the result as portable Markdown when you're ready.

![Workbench with a pink logo dot, rose Capture save button, and amber-on-charcoal active tasks](docs/features/images/accent-workbench.en.jpg)

[Current interface and screenshots](docs/features/visual-guide.md) · [All feature guides](docs/features/README.md) · [Product principles](docs/product-spirit.md)

## Find your way around

| Sidebar | What you can do |
| --- | --- |
| **Workbench** | Capture an idea or register a Task. Open a Task to refine it, log work, manage sessions, and review completion. |
| **Compass** | Set goals and browse the full completed Task history. |
| **Search vault** | Search by keywords or meaning, browse folders or MOCs, and read Markdown. External web links open in the system browser. |
| **Notepad** | Save a quick memo with Enter, paste screenshots at the cursor, and find or edit recent notes by date. |
| **Reports** | Select Tasks, set a reporting period and tone, then review the draft before sharing. |
| **AI setup** | Choose the Vault, configure the provider and model routing, and manage scoped chat connections. |

The interface supports English and Korean. A compact window keeps the same navigation as an icon rail.

## Start the desktop app

Use Node.js 22, stable Rust, and the [Tauri prerequisites](https://v2.tauri.app/start/prerequisites/). For development:

```sh
npm ci
npm run build:desktop
npm run tauri -- dev
```

On first run, finish or skip the white welcome and choose the folder where you want your Markdown Vault. To point a development run at an existing Vault, set `LLM_WIKI_VAULT`. In **AI setup**, configure an OpenAI-compatible endpoint and model. Vault search and manual work can remain local; AI features send the required context to your configured provider.

- [First-run Vault setup](docs/features/first-run-vault-setup.md)
- [Application settings and API-key storage](docs/features/application-settings.md)
- [Work tracking from Codex and ChatGPT desktop](docs/features/mcp-workbench-bridge.md)

## Build and contribute

```sh
npm run tauri:build
```

The native React/Tauri build bundles fonts and a checksum-verified ONNX embedding model. The installed app does not download those assets at startup or run a Python sidecar or browser server.

- [macOS packaging and stable signing](docs/macos-packaging.md) · [Windows packaging](docs/windows-packaging.md)
- [Architecture](docs/architecture.md) · [SQLite migrations](docs/database-migrations.md)
- [Contributing](CONTRIBUTING.md) · [Task worktrees](docs/worktree-workflow.md) · [Focused desktop E2E](docs/testing/desktop-e2e-runbook.md)
