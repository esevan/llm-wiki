# LLM Wiki project direction

LLM Wiki is a local React/Tauri desktop app. The former FastAPI browser app
was [retired](migrations/python-browser-retirement.md); do not use its workflow
or test results as desktop acceptance evidence.

## Product boundaries

- Start from a Capture or a Task. Refinement and conflict review help establish
  context but do not act as mandatory gates.
- Completion, optional Problem resolution, and Knowledge publication are separate
  decisions. The app writes to a local Obsidian-compatible Markdown Vault.
- AI can organize user input and suggest changes; it does not own workflow decisions.
  Structural search and manual workflows remain available without a model.
- Reports are a separate workspace; scoped MCP access through the
  [Workbench Bridge](features/mcp-workbench-bridge.md) is not an external MCP client.

## Where to look next

- [Current feature guides](features/README.md) and [product principles](product-spirit.md)
- [Architecture](architecture.md) and [maintainer handoff](CONTINUATION.md)
- [Task-centered architecture backlog](backlog/task-centered-architecture.md)
- [Original pre-Task roadmap](https://github.com/esevan/llm-wiki/blob/3898f3f/docs/PROJECT_PLAN.md)
  (historical, not a current release plan)
