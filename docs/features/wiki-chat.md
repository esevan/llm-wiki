# Wiki AI chat and linked knowledge

**English** | [한국어](wiki-chat.ko.md)

Choose AI chat, Search, MOC, or Folders in the Wiki sidebar. Chat explores linked notes in the current Vault and uses recent conversation context. Conversation history is persisted locally in SQLite, scoped to the Vault.

![Actual React Wiki chat with Mermaid, citations, and a relationship graph](images/wiki-chat.en.png)

The image is a macOS WebKit rendering of the actual React UI using synthetic knowledge, not an installed-app capture. Cited documents glow in the graph; muted documents are connected neighbors. Only authored document links become edges. Select a star, citation number, or reference to read the original and its recorded excerpt. Selecting an older answer restores that answer's graph. Narrow windows switch between chat and the graph/source panel. Markdown, tables, code, Mermaid, and sanitized SVG use the shared content renderer.

## Agent and tools

The `wiki_chat` feature in `profiles/default.conf` selects the declarative `wiki_chat_low_effort_workflow`. The [agent definition](../../agents/wiki_chat/AGENT.md), [input/output contract](../../operation-contracts.yaml), and [tool contracts](../../wiki-tool-contracts.yaml) separate behavior from interfaces. Controller permits up to six model rounds and eight tool calls, not a fixed number of repeats.

- `search_wiki`: existing semantic/keyword Vault search over model-generated queries. When selected by the model, it can include up to two relevant local images from those results.
- `read_document`: additional sections of a previously issued document ID and revision.
- `read_image`: a previously issued local image ID, including frozen DB-backed Knowledge images.

The controller emits actual tool progress events. Tools never write files. A citation must match an exact delivered excerpt or an actually read image. If a source has changed, its recorded citation remains visible.

## Add knowledge

![New knowledge proposal with dotted candidate links](images/wiki-chat-add.en.png)

Add a fact or decision in chat or select Add knowledge. Review or edit the proposed note. **Add to Wiki** creates a new Markdown file under `Knowledge/Wiki Chat/`, preserves the original user input and links to existing notes, and refreshes the search index. Existing original files are not modified.

## Evaluation

Astra 6.3 was exercised against three synthetic linked documents and a synthetic image stored in SQLite. See [inputs and expectations](../../tests/evals/wiki-chat-v1-v2.json) and [actual measured results](../../tests/evals/results/wiki-chat-2026-12-30.jsonl). This new feature is separate from the historical 13-feature V1/V2 suite.

| Case | Initial DB-image run | Optimized | Outcome |
|---|---:|---:|---|
| Complex image/policy comparison | 20.70s | 11.41s | Correct visual quote and approval constraints |
| Follow-up knowledge addition | 20.96s | 9.17s | Independent note; explicit save and index |
| Short text question | — | 6.16s | One sentence, policy citation |

Optimized mean 8.91s across three cases; the complex image case exceeds 10s. First progress event 22–40ms (native timing). The combined search-and-image tool call, concise output instruction, and declared low reasoning effort reduced the sequential loop without removing required evidence. These are actual model responses checked against case expectations, not independent numerical judge scores.
