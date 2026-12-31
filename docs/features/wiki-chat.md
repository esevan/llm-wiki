# Wiki AI chat and linked knowledge

**English** | [한국어](wiki-chat.ko.md)

Choose AI chat, Search, MOC, or Folders in the Wiki sidebar. Chat explores linked notes in the current Vault and uses recent conversation context. Conversation history is persisted locally in SQLite, scoped to the Vault.

You can switch to another app tab or Wiki subtab while an answer is being generated. The chat remains mounted and the completed answer is saved locally. If you are away when it completes, the existing notification bell shows an unread badge and a toast. **Open** takes you to the exact conversation and answer. An answer completed while you are viewing AI chat is marked read; notifications are scoped to the current Vault.

The browser owns the text draft, and React updates only when Send eligibility changes. Typing does not repeatedly render existing Markdown answers, citations, graphs, source documents, Task selection, or attachment previews. Unsent text survives tab changes and failures, and IME composition remains supported. In addition to the 20-turn Wiki regression, a real Task detail AI dock fixture with 20 chat turns, 20 work logs and an image attachment verifies zero React commits, modal document queries and computed-style reads over 15 subsequent characters. Tab, Escape and focus repair after actual focus loss remain available.

![Actual React Wiki chat with Mermaid, citations, and a relationship graph](images/wiki-chat.en.png)

The image is a macOS WebKit rendering of the actual React UI using synthetic knowledge, not an installed-app capture. Cited documents glow in the graph; muted documents are connected neighbors. Only authored document links become edges. Select a star, citation number, or reference to read the original and its recorded excerpt. Selecting an older answer restores that answer's graph. Narrow windows switch between chat and the graph/source panel. Markdown, tables, code, Mermaid, and sanitized SVG use the shared content renderer. Ordinary Markdown prose uses font weight 400; headings and explicit emphasis retain 700.

## Chat in Wiki and Task detail

Open **Wiki → AI chat** for general conversations. Only Task detail has a **Wiki AI** button that toggles its right-side panel. On desktop the Task workspace shrinks to make room for the independently scrolling chat. Closing Task detail closes the panel while keeping selected Tasks and conversation history. Narrow windows use a compact overlay. The same chat, draft, attachments and in-flight answer survive closing, reopening or choosing **Open in Wiki**. Escape in the panel closes only that panel. **Graph / sources** opens the cited document graph and reader.

Opening a Task automatically adds it to the current conversation. Closing the Task does not remove it; opening another adds it to the same selection. Use **Select Tasks** to search and select up to eight Tasks or remove individual chips. Selections persist per conversation in the current Vault. When Task search is off, selections remain visible but are excluded from the answer. The native controller retrieves bounded current revisions, definitions, checklists and recent text work logs for the selected Tasks, even when chatting from another view.

![Task detail beside the Wiki AI side panel](images/tour-lunch-panel.en.png)

Ask the assistant to record completed work; the declared `propose_work_log` tool prepares a first-person Markdown entry. Review its target Task and body before selecting **Add to work log**. The standard Task work-log command validates the revision, rejects completed Tasks and deduplicates retries. The Task view refreshes after saving. No write occurs during model execution. The target must be one of the selected or retrieved Tasks; the user chooses if the target is ambiguous.

Attach up to three PNG, JPEG, WebP, GIF or UTF-8 text files (including Markdown, CSV, JSON and source code) using the attach button, drag/drop or paste. Images are limited to 2 MB each / 4 MB combined; text is limited to 20 KB each / 40 KB combined and checked against the configured context budget. Sent images are visible in the user message immediately and in conversation history. Click a thumbnail to enlarge it and click again, the close button or Escape to dismiss it. Click any attachment filename to download the original file. Attachments stay within the local chat record; the selected provider receives the visual or text content for the answer. Follow-up questions in the same conversation reuse the latest attachments when no new files are provided. PDF, Office and other binary formats are not parsed.

![Sent image preview and downloadable original filenames](images/wiki-chat-attachments.en.png)

## Agent and tools

The `wiki_chat` feature in `profiles/default.conf` selects the declarative `wiki_chat_low_effort_workflow`. The [agent definition](../../agents/wiki_chat/AGENT.md), [input/output contract](../../operation-contracts.yaml), and [tool contracts](../../wiki-tool-contracts.yaml) separate behavior from interfaces. Controller permits up to six model rounds and eight tool calls, not a fixed number of repeats.

- `propose_work_log`: prepare a Task-bound work-log proposal; only user approval can save it.
- `search_tasks`: keyword search across current task definitions/status, work logs, comments, decisions and completions.
- `search_wiki`: existing semantic/keyword Vault search over model-generated queries. When selected by the model, it can include up to two relevant local images from those results.
- `list_activity`: retrieve task creation/revisions/state changes, work logs/comments, decisions, completions, checklist updates, successful session results, other recorded user activity, and recently modified Markdown files in the current Vault for an inclusive local date range, including not-yet-indexed files.
- `read_document`: additional sections of a previously issued document ID and revision.
- `read_image`: a previously issued local image ID, including frozen DB-backed Knowledge images.

The controller emits actual tool progress events. Model-invoked tools never write files or Task records; a separate explicit approval saves a work-log proposal. A citation must match an exact delivered excerpt or an actually read image. If a source has changed, its recorded citation remains visible.

If the provider returns malformed JSON or the domain rejects the final evidence, the controller attempts one corrective retry within the configured round budget. A complete outer JSON code fence is accepted; citations and the entire output contract are still validated.

## Search scopes and diagrams

The **Wiki search / Task search** toggles in the chat composer control the retrieval scope for each new turn. Both are enabled by default; at least one is required. Disabled search tools are not offered to the model, and date-based retrieval honors the selected scopes. Mermaid/SVG diagrams use compact, proportional inline previews; click the diagram or its Enlarge button to enlarge it proportionally within the available window, including responsive Mermaid SVGs.

## Recent work

The agent receives the device's local date and timestamp with UTC offset, the conversation timestamps, and labeled document creation/modification and declared frontmatter dates. Questions such as “What happened in the last week?” use `list_activity` before semantic retrieval. Unless specified otherwise, past N days includes today and the previous N−1 local calendar dates. The tool returns counts, pagination and evidence-budget coverage. Work activity citations open the captured record in the right-hand source panel; document citations still open the original note and graph. File modification does not by itself prove publication, and unrecorded changes are not reconstructed.

## Add knowledge

![New knowledge proposal with dotted candidate links](images/wiki-chat-add.en.png)

Add a fact or decision in chat or select Add knowledge. Review or edit the proposed note. **Add to Wiki** creates a new Markdown file under `Knowledge/Add-ons/<topic>/<title>.md`, preserves the original user input and links to existing notes, and refreshes the search index. Existing original files are not modified.

The topic comes from the first linked source’s existing category (or its title for root notes); unlinked additions use General. IDs remain in metadata only, and duplicate titles receive a numeric suffix. Existing saved paths are preserved. The Copy answer button copies just the selected answer as Markdown, including diagrams and citation markers.

## Evaluation

Astra 6.3 was exercised against three synthetic linked documents and a synthetic image stored in SQLite. See [inputs and expectations](../../tests/evals/wiki-chat-v1-v2.json) and [actual measured results](../../tests/evals/results/wiki-chat-2026-12-30.jsonl). This new feature is separate from the historical 13-feature V1/V2 suite.

| Case | Initial DB-image run | Optimized | Outcome |
|---|---:|---:|---|
| Complex image/policy comparison | 20.70s | 11.41s | Correct visual quote and approval constraints |
| Follow-up knowledge addition | 20.96s | 9.17s | Independent note; explicit save and index |
| Short text question | — | 6.16s | One sentence, policy citation |

Optimized mean 8.91s across three cases; the complex image case exceeds 10s. First progress event 22–40ms (native timing). The combined search-and-image tool call, concise output instruction, and declared low reasoning effort reduced the sequential loop without removing required evidence. These are actual model responses checked against case expectations, not independent numerical judge scores.

JSON recovery was also checked with [four Korean follow-ups](../../tests/evals/wiki-chat-json-recovery.json) in the same session. The original three cases plus four follow-ups all returned valid responses (7/7, mean 8.51 seconds). [Measured results](../../tests/evals/results/wiki-chat-json-recovery-2026-12-30.jsonl). A mock native test explicitly returns non-JSON and verifies one successful recovery without repeating retrieval.

Final combined Astra 6.3 evaluation: **10/10 valid**, mean **9.77s** across the seven existing/recovery questions and three [timeline questions](../../tests/evals/wiki-chat-timeline.json). The weekly recap was 16.24s, today’s activity 7.30s, and the unindexed recent release 12.51s. [Results and citations](../../tests/evals/results/wiki-chat-timeline-2026-12-30.jsonl).

Astra 6.3 scope-only [evaluation](../../tests/evals/wiki-chat-scopes.json) verified Task-only 8.66s and Wiki-only 7.93s with exclusively selected source types. [Results](../../tests/evals/results/wiki-chat-scopes-2026-12-30.jsonl). Screenshots show the actual React view rendered with synthetic data in WebKit.

Astra 6.3 returned a Task-bound work-log proposal and next action from a synthetic text attachment in **6.004 seconds**. It preserved the three passed tests and the fact that production deployment had not occurred. [Measured result](../../tests/evals/results/wiki-chat-context-2026-12-30.jsonl). Native mock tests additionally cover an attached image, explicit approval and duplicate-save prevention.
