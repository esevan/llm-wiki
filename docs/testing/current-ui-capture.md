# Current UI screenshot captures

The `docs/features/images/white-*` captures were rendered on 2026-12-16 from
`3898f3f` at 1440 × 900 CSS pixels. Each screen has English and Korean versions.
They use actual React views, shared CSS, bundled fonts, and synthetic responses in
a nonpersistent macOS WKWebView. They do not verify native installation,
persistence, indexing, or AI output. Earlier captures and their hashes remain
in the [historical audit](documentation-image-audit.md).

The newer `docs/features/images/accent-*.jpg` captures show the
main workspace tabs with point colors at the same size. Add `&accentPreview=1` to the
Workbench URL to fill the Capture input with synthetic text and enable Save.
Use the same flag on `ai-setup` to show model routing and the save controls.

## Reproduce on macOS

From the repository root, with dependencies and the frontend built:

```sh
npm run build
node docs/testing/image-capture/server.mjs
```

In another shell:

```sh
mkdir -p .tmp/ui-caps
swiftc docs/testing/image-capture/render.swift -o .tmp/ui-caps/render
.tmp/ui-caps/render 'http://127.0.0.1:5193/?lang=en&view=workbench' \
  .tmp/ui-caps/workbench.en.png 1440 900
```

Use `lang=en` or `lang=ko` and one of: `workbench`, `compass`, `search`,
`notepad`, `reports`, `ai-setup`, `queue`, `task`, `preview`, `knowledge`,
`knowledge-compare`, or `knowledge-applied`. Review each image visually before
converting it to JPEG. Two legacy bootstraps can report missing
`.workbench-context` in this fixture; evaluate active screen content separately
and do not treat the fixture as an end-to-end application test.

## Reproduce the README workflow

Use the same local server and renderer at 1440 by 960. Set `lang=en` or
`lang=ko`, and the following `view` and `tour`:

| View | Tour steps |
| --- | --- |
| `workbench` | `capture`, `distill`, `refine`, `work`, `codex`, `complete`, `archive` |
| `reports` | `report`, `edit` |
| `search` | `vault` |

Save JPEGs as `docs/features/images/tour-lunch-<step>.<locale>.jpg`.
The captures are independent snapshots of a synthetic team lunch scenario
rendered by the actual React UI. No AI provider, Codex process, real Vault,
or native workflow persistence is exercised. The `complete` capture has
completion evidence but no Knowledge draft yet. The `archive` capture
shows a first-person Knowledge article based on the organizer’s work log
and the Codex quote comparison, plus an example revision conversation
that requests missing evidence rather than asserting it. The published
body shown in `vault` matches the article in `archive`.
