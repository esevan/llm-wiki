# Fast vault search

**English** | [한국어](fast-vault-search.ko.md)

> **Resume where you left off.** Search brings prior Knowledge back into the current decision.

![Vault folder tree and the white Markdown reading pane](images/accent-search.en.jpg)

> Current interface rendered with synthetic data in macOS WebKit; not an installed-app capture.

The light-gray sidebar is shared across Workbench, Compass, Search vault, Notepad, Reports, and AI setup. At widths up to 900 px it becomes a compact icon rail with accessible names and a language selector. At widths up to 650 px, the Vault list and reader switch views without hiding the rail.

Search, MOC and Folders in Wiki share one white note reader. [AI chat and knowledge addition](wiki-chat.md) are part of the same Wiki surface. Search retains lexical/semantic retrieval and 20-result pagination. Folders show the live Markdown hierarchy and empty folders; Refresh reads the listing again without reindexing or modifying files. Each folder has separate disclosure and selection controls. MOC lists authored notes in `MOC/` or `MOCs/`, names ending in `moc`, or notes declaring `type: moc`, `information_type: moc`, or `llm_wiki.information_type: moc` in YAML frontmatter. MOC link rows preserve authored labels and optional following descriptions; they do not generate new content.

Selecting a note keeps its relative breadcrumb visible while the list and reader scroll independently. The article uses a 688px reading width at large viewports. Source toggles the original Markdown as read-only text. This reader serves canonical English for managed notes and original text for other notes; it never starts automatic translation or publication. Other existing translation surfaces are unchanged. Narrow layouts separate the list and reader, with a visible back action that keeps the tab, filter, expanded folders and selection. The packaged desktop window has a 900 px minimum width.

The reader supports basic/GFM Markdown, fenced code, tables, Mermaid and local PNG, JPEG, GIF and WebP images. Mermaid runs locally with strict configuration and sanitized SVG; executable HTML, callbacks, embedded HTML labels, configuration overrides and remote resources are not enabled. Invalid diagrams expose escaped source and leave the rest of the note readable. Large diagrams, code and tables scroll inside their own frames. Images resolve relative to the note, may use parent paths only while remaining inside the configured Vault, and open at full size in a closable viewer. External image URLs, SVG image files, absolute paths and symlink escapes are rejected. Images retain their separate 10 MiB limit. Canonical/original note reads and navigation metadata reads accept files up to and including 10 MiB (10,485,760 bytes); larger notes show an error without changing the source. Navigation supports up to 10,000 Markdown notes.

Inline Mermaid and SVG diagrams have an **Enlarge diagram** control and a source disclosure. Use a fenced `mermaid` or `svg` block, or a complete standalone SVG block. SVG is rendered as a sanitized static image: scripts, events, external resources, embedded HTML, animation and unsafe CSS are excluded. Invalid or oversized diagrams expose their escaped source without changing the note. This does not enable loading SVG image files or remote images.

Unchanged background updates preserve image and diagram DOM, open image viewers and diagram disclosures. Language changes update controls without reloading media; changing the image, diagram source or document still updates the displayed content.

`[[note|label]]`, `[[note#Heading]]` and relative Markdown note links open in the same reader. Short filenames must resolve uniquely; missing or ambiguous links remain inert. HTTP and HTTPS links open in the system default browser, not inside the desktop app. Loading, empty folders, search failures, note failures and inline image/diagram failures retain context and provide appropriate retry or cancellation controls. Note history and scroll positions are kept in the mounted view, not persisted across app restart.

Tab and current-note selection surfaces update immediately, and the active tab always names the displayed list.

Search indexes Vault-relative paths, titles, headings, and body text from Obsidian-compatible
Markdown. A versioned `llm_wiki` YAML block may add explicit applicability, topic-specific decision,
and idea status metadata. Missing or invalid metadata leaves body search available and never creates
a final decision. Recovery, withdrawal, and translated copies are excluded from the source index.
The local database keeps bounded section units and per-aspect vectors separately from the Markdown;
changed, moved, and deleted files update that rebuildable index without rewriting source notes.

Semantic retrieval is enabled by default and can be turned off with **Semantic**. It collects semantic candidates
independently from exact keyword matches, then combines lexical and semantic ranks before pagination.
Applicability receives more weight, while explicitly unverified ideas remain qualified. The native
desktop app packages the pinned multilingual MiniLM ONNX model and needs no model download or Python
runtime. Structural search remains a fast local fallback during model or embedding failure. Results
retain their computed source revision and return at most eight evidence passages. Vectors are reused
only when their input and pinned model identity match, and a delayed vector result is discarded when
the source revision changed during inference.

Related Spec Kit: [001 — Fast Vault Search](../../specs/001-fast-vault-search/spec.md),
[018 — Multi-aspect Knowledge Retrieval](../../specs/018-multiaspect-knowledge-retrieval/spec.md)

The selected note shows Associated tasks above its contents. Links use stored publication lineage, including tasks that contributed to the current published document; unrelated notes show an explicit empty state. Archived tasks and withdrawn documents are excluded. Opening a task uses the existing Task detail dialog, preserving the Vault query, selected note, and scroll position. Closing the dialog returns keyboard focus to its task button.
