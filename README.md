# LLM Wiki

**English** | [한국어](README.ko.md)

LLM Wiki is a local-first desktop workbench. Capture an idea, turn it into a Task, resume with the same context, and publish the result as portable Markdown when you're ready.

![Workbench with a pink logo dot, rose Capture save button, and amber-on-charcoal active tasks](docs/features/images/accent-workbench.en.jpg)

[Current interface and screenshots](docs/features/visual-guide.md) · [All feature guides](docs/features/README.md) · [Product principles](docs/product-spirit.md)

## From a screenshot to a weekly report

Follow one example: **arrange lunch for a 30-person team workshop**.
The screenshots use the app’s UI with sample Tasks, Vault notes, and AI results.

1. **Capture.** Paste a screenshot of the lunch request and a rough note into Workbench. Save it as a Capture.

   ![Workbench with the lunch request screenshot attached to a Capture and other Tasks visible](docs/features/images/tour-capture.en.jpg)
2. **Organize and refine.** After automatic organization produces a readable Capture, ask AI to add the headcount, two delivery times, and dietary requests to the completion criteria. Review the result and start work.

   ![Task preview with completion criteria, the refinement conversation, and Start work](docs/features/images/tour-refine.en.jpg)
3. **Record the work.** Add the organizer’s delivery confirmation and screenshot to Work Log. Then use Codex from Sessions to compare two catering quotes without placing an order. The run leaves a linked Work Log entry you can inspect.

   ![Task Work Log with a manually added delivery confirmation and attached screenshot](docs/features/images/tour-work.en.jpg)
4. **Complete and report.** Record the final result in Review and complete the Task. In Reports, select the completed Task and generate a draft. Edit a section or review an AI cleanup before saving.

   ![Reports section editor with the saved draft open for revision](docs/features/images/tour-edit.en.jpg)
5. **Reopen the result.** Open the saved report under Recent reports. To retain the reusable lunch ordering checklist, separately publish it as Knowledge and open it under Vault search → Folders. The private report draft is saved to `Reports/Drafts/`, not indexed as Knowledge.

   ![Populated Vault folder tree with the published lunch checklist open in the reader](docs/features/images/tour-vault.en.jpg)

<details>
<summary>See automatic organization, Codex's log, completion, and report generation</summary>

| Checkpoint | App screen |
| --- | --- |
| The Capture has been organized; the original is preserved. | ![Organized Capture in Workbench](docs/features/images/tour-distill.en.jpg) |
| The saved Codex run has a linked Work Log entry. | ![Codex result in the Task Work Log](docs/features/images/tour-codex.en.jpg) |
| Enter final evidence before completing the Task. | ![Task Review with final evidence entered](docs/features/images/tour-complete.en.jpg) |
| Select the completed Task and create the weekly draft. | ![Report builder and the generated draft](docs/features/images/tour-report.en.jpg) |

</details>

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
