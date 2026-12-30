# Task work sessions

HTTP and HTTPS links open in the system default browser.

Delegated Codex output stays isolated from its parent Run. Approvals that cannot be tied to an active Run are rejected instead of being shown under the parent.

[한국어](task-work-sessions.ko.md) | **English**

The Sessions tab in Task detail keeps focused work separate from the Task's canonical definition and Work Log. Its left rail lists saved sessions while the conversation remains the main workspace. Opening a Task does not load session history or start Codex session services; that work starts only after you select **Sessions**. A Task starts with no sessions. Choose **New session** when you want one, or choose **Link Codex session** to attach a saved conversation from Codex CLI, the Codex app server, or the VS Code extension in the same local Codex home. Linking can create the Task session in one step and does not start or resume provider work.

The session surface follows the available Task dialog width as the window grows. The session rail and conversation padding remain in place; narrow layouts still move the rail above the conversation.

Each session stores chat-style user notes, one optional file up to 10 MB per note, and its own title and execution settings. Pasted images show a preview before saving; saved images remain visible and every saved attachment can be downloaded. A failed save leaves the note and attachment in the composer for retry. Saved records survive an app restart; unsaved drafts are retained while Task detail remains open, but are not restored after restart.

The conversation shows user messages, completed Codex prose as Markdown, and tool activity in provider order. Repeated final prose is shown once. Commands appear as compact rows whose bounded, preformatted output opens on demand, while a visible status marks queued, running, or response-needed work. Task context and execution settings remain available in collapsible sections below the conversation. The context reads the current Task and references without saving a second snapshot, and another Task's sessions are never included.

During streaming, only the current answer updates as lightweight text; completed history is not reparsed on each fragment. Once a successful answer is complete, its full authoritative Markdown appears with a short 150 ms fade, without replaying typing or animating history on reopen. Reduced-motion preferences disable that fade. Selecting the current text holds its display until selection is released, and selection does not force the conversation to scroll.

Each open session owns one disposable live subscription. Closing or switching the view releases it without stopping provider work; preparation and later Runs do not add listeners. First content and persisted lifecycle changes are delivered immediately. Intermediate live states are coalesced over a 32 ms window, with one unacknowledged live payload and one replaceable pending signal per subscription. Durable completion, error, cancellation and approval state are never replaced by that coalescing. The last bounded fragment remains visible when no authoritative final answer is available; up to 32 recent terminal tails are retained in memory for lag recovery, not as a new saved report.

Only a persisted, inactive Codex conversation that is not owned by another Task can be linked. A local target that already contains notes or Runs cannot absorb an unrelated history. This prevents two records from being silently combined.

Provider, model, approval reviewer, and project folder path are saved with each session. **Prepare conversation** connects the exact session to Codex and checks its effective settings without starting work or creating a Run. Afterward, **Check settings** refreshes that result. **Save note** records only the note and attachment. **Run with Codex** is a separate explicit action: it saves one immutable Run and linked Work Log row before Codex starts. The session retains one exact Codex conversation across later Runs, without replaying the previous transcript.

The project folder can be entered directly, selected from the native **Browse** picker, or chosen from the ten most recently saved session folders. Browse only returns a path; it does not change the Vault. The folder is still validated by Codex preparation and execution before work starts. Execution instructions keep file discovery within that project folder and require explicit approval before searching broader external paths; this is an instruction boundary, not an operating-system sandbox.

Runs appear in the conversation at their actual time alongside linked Codex history. The current Run keeps its status, Stop action, approvals, and questions visible even when an older Run is selected. Live assistant text appears in the conversation; command output and implementation evidence remain expandable so they do not displace the composer. High-volume updates are processed in provider order, so an output burst does not replace the retained result with an event-delivery error. The Work Log synchronization state stays visible independently of the provider outcome. Stop only requests interruption; the provider's final status determines whether the Run finished, failed, or was cancelled. Failed, cancelled, interrupted, and uncertain Runs keep their evidence and provide **Retry Run** beside the saved attempt. Retry starts a distinct Run with the previous instruction and a link to the original Run; it does not send the current composer draft or attachment. An interrupted or uncertain result can include work that already happened, so review its saved evidence before retrying. Retry is available only after execution settings are prepared and while no other Run is active. If a retry response is lost, repeating the action uses the same operation identity to avoid creating an accidental duplicate. **Use instruction again** remains a separate action that loads a prior instruction only when the composer is empty and never overwrites another draft.

The composer remains available while a Run is active. Press **Enter** to use the primary **Run with Codex** action, or press **Shift+Enter** to add a line break. Enter used to confirm Korean or another IME composition does not send. **Save note** records local context without invoking Codex. A draft attachment shows whether it is ready or being sent with the current Run. After a Run submission succeeds, its preview clears; a failed submission keeps the attachment available for retry. Images attached to a Run are forwarded to Codex; attachments saved as notes remain part of the session record and can be downloaded later.

Formal approvals expose only the choices sent by Codex. Structured questions require one explicit submission after each non-secret answer is chosen or entered; stale requests are disabled and failed answers remain available to retry. A Work Log execution block links back to its exact session and Run. Codex execution never completes a Task, resolves a Problem, or publishes Knowledge. See the [feature specification](../../specs/014-task-codex-execution/spec.md) for the complete boundary.

After a Run reaches a terminal state, its Work Log can show a readable **Execution summary**. The saved final report is primary; completed command, file, and check evidence appears only when it materially corroborates, adds to, or contradicts that report. Each claim identifies whether it was suggested, decided, attempted, performed, observed, or verified and exposes its exact saved sources. A missing final report produces a factual fallback without inventing a decision or successful outcome. The original Run remains available from the Distillation. Original execution evidence is collapsed by default. An ordinary command exit is an observation, not proof that the implementation is correct; stronger labels require canonical evidence. Retry and repair target that exact saved Run, including older Runs.

The same validated result updates **Current decisions and evidence** in the Task journey without another model pass. Explicit saved decisions can become current, superseded, withdrawn, or unresolved topic states; ordinary AI prose cannot count as adoption. Prepared node detail opens from local saved data and keeps the original recorded event trace separate. If a source changes, the last good view stays visible with a stale label while a durable refresh runs. Transient failures retry automatically within the bounded job policy, and an exhausted job can be retried without rerunning the originating Codex Run.

**Ask me** keeps approvals with the user; **Automatic review** requires an explicit current choice and preserves Codex’s configured approval policy and sandbox. Legacy automatic preferences do not grant approval.

Using a session does not complete or reopen a Task. Saving a note does not invoke AI.

The external session list and linked history are paginated snapshots from the same local Codex home. By default LLM Wiki leaves Codex's normal local home in use (`~/.codex`), so conversations saved by Codex and the VS Code extension are visible to the linker. In **AI setup**, choose **Use a different Codex home for LLM Wiki** only when an intentionally isolated store is needed; the folder must already exist and restarting LLM Wiki applies the choice. Use **Load more** to retrieve additional conversations or older turns. LLM Wiki refreshes the exact bound conversation when its session opens, but changes made simultaneously by another Codex process are not guaranteed to stream into the view. Continuing that conversation still requires an explicit **Run with Codex** action.

The execution summary covers only its Run, normally in 2–3 concise statements grounded in the saved final report and relevant completed evidence. Important failures, blockers and unfinished work remain visible beyond this default length. Reported assertions and drafts never establish delivery, real-world completion or independent verification. Legacy empty projections and generation failures offer original-record access and explicit retry; missing reports, pending summaries and execution failure remain distinct. Truncated raw text is never substituted for a summary.

The Work Log presents **Requested → What Codex did → Result**. Requested is the immutable instruction saved on that exact Run, including later turns in the same session; older entries without it say the original request is unavailable and never substitute the current Task description. The basic view shows up to three saved summary claims plus all unresolved or contradicted claims, failures and limitations. Report-only assertions are phrased as Codex reports, and drafts retain their saved wording. Summary details, claim states and exact sources are collapsed, as are original execution records; expanding them preserves traceability and access to the exact session and Run. No historical data is rewritten.


Completed assistant conversation items, execution summaries and final reports use the shared Markdown reader, including Mermaid and sanitized static SVG blocks. Diagrams have enlargement and source controls and remain readable beside ordinary code, tables and prose. Live streamed tokens and command logs remain plain/preformatted; the reader does not change the stored execution evidence.

## Hold and execution backlog

Workbench cards and titles open Task detail whenever a canonical Task exists; Captures and legacy Problem items open their appropriate refinement. Explicit **Refine** remains available. Background clicks exclude nested controls, links, child cards, disclosures and text selection.

The **⋯** menu replaces the old Delete button. In-progress Tasks offer **Put on hold / Move to execution backlog / Delete**; held Tasks offer **Resume / Move to execution backlog / Delete**. Other states, Captures and legacy Problems offer Delete only. Delete remains a separated last item using the existing confirmation. Keyboard users can open the menu, navigate with arrows/Home/End, and dismiss with Escape to return focus.

**Put on hold** moves work into one shared, collapsed **On hold (n)** area near active Tasks without undoing refinement. **Resume** returns the same Task and sessions to active work. **Move to execution backlog** places it in Refined Tasks without asserting readiness. An explicit backlog placement takes precedence over an open refinement session, which remains intact. Returned Subtasks appear directly in this lane while retaining their parent link. Starting again clears this placement override.

All actions preserve content, refinement revisions, work records, sessions and the first start timestamp. New transitions have dedicated history visible under **State history** in detail. Completed Tasks still require the existing explicit reopen action.

The server rejects hold/backlog moves while any session of the Task has a queued, running or awaiting-response execution, or an uncertain dispatched execution needing attention. Finish the execution or explicitly stop it and confirm its end before retrying. This menu currently has no action to reconcile an uncertain execution or override that guard. Holding a Task never silently cancels an agent. Starting a new execution while held is also rejected; resume the Task first.

The collapsed hold area is a compact title/count row, including when empty. Expanding it shows one horizontal row of fixed-width cards, with horizontal scrolling and keyboard focus; it does not wrap into vertical lanes or extend behind the category board.

## Completed Tasks and new notes

Completion freezes the Task definition, checklist, prior Work Log evidence and saved execution history. Existing session settings cannot be edited and new Codex Runs cannot start on a completed Task. Late provider results, image summaries and Work Log distillations cannot overwrite completed evidence. Finish or stop an active or uncertain execution and confirm its end before completing its Task; the same rule applies when the final Subtask would complete its parent. Terminal status and the saved final report commit together.

New user notes remain available through **Save note**, including attachments. On completed Tasks, Enter saves a note and never starts Codex. They append to the existing session-entry path without replacing previous entries, changing Task state or rewriting Work Logs. A new session can hold notes when no session exists. Notes dated at or after completion are labeled **Post-completion note**. The saved execution history remains readable, and the separate Knowledge editing, review and publication flow remains available.

## Execution environment and follow-up requests

Session labels come from the first saved user request/note, falling back to the existing conversation label. Labels are not manually edited; historical stored titles are preserved. The conversation uses one session rail; Task context, history and execution environment are disclosures. Completed Tasks disclose optional post-completion notes and offer no Run action.

Execution environment keeps project folder, model and approval reviewer as reusable session settings. **Reasoning effort** offers **Inherit default · Codex settings** plus only the selected model's reported levels. **Refresh supported models** reads local Codex's model capabilities. Unsupported effort after a model change resets to inheritance with a visible warning; save and prepare again. If capabilities/configuration cannot be confirmed, inheritance is still available for the existing manual path, but new follow-up requests require a resolved reasoning setting. Model and reasoning settings do not alter AI setup's separate endpoint/model routing. A bound conversation's folder is read-only; use a new session for another folder. Existing active or completed Runs do not permit session settings edits. Save changed settings before preparation; preparation does not start work.

While a Run is active, the same composer accepts additional work through **Add to pending requests** (including Enter; Shift+Enter and IME composition retain their prior behavior). This enqueues a follow-up and does not steer the active Run. **Save note** stays separate. Each pending request shows its order, project, model and resolved reasoning; pending requests support revision-checked edit, remove and up/down ordering. Settings are captured when enqueued, including the consent/settings revision. Later defaults never silently update pending requests. A settings or consent change pauses the queue; remove and explicitly requeue the affected request after reviewing and preparing the intended environment.

Pending requests run sequentially through the existing execution service after confirmed successful completion. They do not create a Work Log entry until actually dispatched. Each dispatched request retains its own immutable Run, request, final report and Work Log source links. Serialization is per session; separate sessions are not a project-wide lock.

**Stop current work, then run pending requests** requests interruption of the exact active Run and waits for its confirmed provider termination before starting the pending list. Acknowledgement of Stop alone is insufficient. **Cancel pending execution** cancels the drain intent and pauses the list; it cannot retract an already delivered interrupt or undo work. Ordinary **Stop** pauses automatic follow-ups. Approval/input waits retain the active Run, while failure, cancellation or uncertain outcomes pause follow-ups for review. No uncertain request is automatically resent. Explicit resume starts pending instructions, not a retry of the failed Run.

Pending requests are stored natively and survive closing Task detail. The active request's unsaved composer, answers, attachment and queue editor are retained through the existing in-memory Task/session draft store; do not rely on them surviving app restart. Upgrading an existing session requires one fresh preparation before execution settings are considered ready. Restart places automatic queues in a review-required state and preserves uncertain provider outcomes. Pending work must be cancelled before completing or holding the Task. Completed Tasks cannot enqueue, edit settings or dispatch; append-only notes and the separate Knowledge flow remain available. Queue actions never mark a Task complete or publish Knowledge.

Repeated preparation refreshes model/reasoning metadata against the same verified live conversation; it does not resume that conversation from disk merely to refresh settings. After a provider restart, a missing conversation remains an explicit error. The existing session and history are preserved; retry the original Codex connection or explicitly create a separate session.

Unprepared sessions open execution setup before conversation history. New/link actions belong to session navigation, and running work uses an additional-request composer. Current approval/input appears before history. Cancelling unsaved environment changes restores saved settings while keeping the request draft. Completed history omits session creation/linking and retains its separate note disclosure.

An open Task detail refreshes its Work Log when a session snapshot changes a persisted Run or synchronization revision. Live text deltas do not trigger Task reads. Concurrent refresh and log-open reads are coalesced; a new persisted change during a read receives one trailing refresh. Opening the Work tab or an exact Work Log link rereads saved state without discarding local drafts. The Work tab refreshes while a known execution, runnable Queue or distillation job is active and stops for terminal execution or paused Queue; existing image/translation refresh behavior is retained. This changes display refresh only, not stored execution or Queue semantics.

## Initial Task and Work Log context

The first actual work request in a session includes a fresh snapshot of the Task definition and all stored Work Log bodies, comments, linked Run instructions and saved final reports for that Task. Preparation checks settings; it does not mark this context as sent. Source identifiers, recorded timestamps and Run status distinguish original records from Codex-authored reports, which are not independent verification. The current request is excluded by capturing before its Run and Work Log are created.

**Context Size** in AI settings controls the additional stored context. Its default is **64 KiB (65,536 UTF-8 bytes)** for new and existing settings. It is editable in whole KiB from 1 to 32,768 and persists across restart; saved changes affect new preparations, not an already running summary. This is a byte size, not 64K tokens, a model window, or remaining conversation capacity. The current user request is not counted, summarized, or shortened. Its existing 100,000-byte validation remains unchanged. Larger settings may exceed actual provider limits, which still return explicit provider errors.

The installed Codex schema exposes no input-window field in model/list. config/read has an optional model_context_window setting, but it is not a universal model capability or a measurement of remaining conversation capacity. This feature does not infer acceptance from that optional value.

Overflow uses semantic map/reduce through the existing AI setup text provider/model for Run report distillation. This can differ from the session Codex model and requires existing AI configuration; no provider or credential is added. Every original byte enters an attributed chunk, with adjacent boundary context. Prompts preserve conclusions, conditions, exceptions, corrections/withdrawals, chronology, recorded authors, conflicts and uncertainty. A retained source manifest preserves IDs/timestamps through reduction. Unknown authors remain unknown. The earlier keyword extraction could omit middle corrections and did not satisfy semantic summarization.

Known window policy recognizes exact gpt-4.1 (1,047,576 tokens) and gpt-4o (128,000 tokens) only on the official OpenAI endpoint, from the [GPT-4.1](https://developers.openai.com/api/docs/models/gpt-4.1) and [GPT-4o](https://developers.openai.com/api/docs/models/gpt-4o) documentation checked 2026-10-23. Proxies, aliases and other models use the explicit Context Size without inferring a model window. Input chunks are capped at 16 KiB including JSON escaping/provenance, generated summaries at 2,400 UTF-8 bytes with 2,400 requested completion tokens, and final text also respects the configured Context Size. Summary-call system/protocol and output/reasoning headroom is reserved for known windows; the current user request is not input to the summary call. Provider acceptance is not guaranteed.

Preparation shows a cost/delay notice and Cancel context preparation before Task work starts. Extra calls may incur cost. Cancellation aborts local HTTP waiting, not guaranteed remote compute or billing. Failure, cancellation, refusal, invalid/truncated/oversized output, exhausted reduction, provenance overflow and processing limits block dispatch and pause pending Queue requests without deleting them. Limits are 32 MiB originals, 256 calls and ten reduction rounds; reaching them is failure, never partial success. Retrying pre-Run failures/cancellation can repeat charges; replay after Run creation repeats neither summaries nor dispatch. No durable summary checkpoint/resume is promised.

Both AI and user see that model summary replaces full originals. The Run records model/call count, source count, capture time, bytes, Context Size basis and delivery state. Full input coverage does not prove semantic fidelity: summaries may still be wrong or lose qualifications, and synthetic fixtures do not establish real-model quality.

The exact initial payload is frozen with its Run. Its delivery marker uses the captured Task definition hash; Task edits during model summarization remain pending for the next request's existing basic-field update rather than being marked already delivered. Only a provider turn-start acceptance marks it accepted; preparation, pending dispatch and uncertain errors do not prove delivery or that the AI read it. Repeated operation identities do not resend the request. After acceptance, later requests retain the existing basic Task-field change behavior; they do not automatically inject newly added Work Log text. Existing sessions receive this snapshot on their next actual request after upgrade. Database version 27 adds a nullable Run payload column without rewriting old logs or results.

This supplies stored text, not binary attachments, image pixels or arbitrary files. Previously bounded/redacted saved reports cannot restore provider text that was never stored. No MCP tools or broader Task-reading capability are added. Synthetic transport, persistence and UI tests cover this contract; actual provider execution and rendered desktop acceptance remain unverified.

Execution-before-run summaries now appear in AI Queue as tracked foreground requests with their actual model and started/completed API call counts. The selected Codex model still performs the work. Queue cancellation reaches the original summary; calls already started may still be charged. Open original screen returns to the owning Task/session. Queue Retry is not offered: review the outcome and explicitly send a new request from that screen. On restart, interrupted observations fail visibly and are never automatically re-executed. The existing in-memory unsent Session draft retention does not become restart persistence.

## Completing a Task with active work

Use the usual Task completion action and keep your completion evidence. If an
execution or a queued request still blocks completion, a review lists the exact
executions, queued instructions and pending responses affected by **Stop and
complete**. Cancelling this review makes no changes. Confirmation pauses every
Task session queue, cancels the reviewed pending items and prevents new dispatches
while termination is checked. Existing outputs and Work Log remain available.

An interrupt acknowledgment does not complete the Task. The app checks the exact
saved provider conversation and turn, recovers a safely identified terminal result
when only its local status is stale, and completes only after all runs have ended.
A missing turn identity, unavailable provider or unknown result stays pending with
a retryable explanation. The app never marks an uncertain execution completed.
A new/replaced execution or an edited queued request requires a fresh review;
ordinary streaming checkpoints do not invalidate a reviewed Run. Pending provider
responses cannot be approved after stopping begins. Changed Task definitions
continue to use the Task revision guard.

**Cancel completion** remains available while a response is delayed. It leaves the
Task in progress and prevents late replies from completing it. Interrupts already
sent and cancelled queue items are not undone; queues stay paused for an explicit
user decision. Reopening completion resumes an already approved pending request
without sending a duplicate begin. Completing a Task remains separate from
Knowledge publication.

### Experimental History citation transport

The optional `history_alias` Agent profile selects
`task_history_distillation_alias_workflow` for Run-backed Task History
Distillation. The standard Default workflow, canonical result, native
increment/refresh, and private source snapshot remain unchanged. The provider
receives every original manifest field and fact, with short request-local
aliases on the primary report and each source. A citation emits that alias
and an exact quote; null copies the full excerpt only for a source without
omission. Exact original type, ID, revision, locator and quote are restored
before the existing shape and semantic validators.

The model does not repeat the dependency list. The controller reconstructs
the canonical `dependencies` array in the same deterministic claim, node,
relationship, topic and completion traversal used by the native dependency
index. It neither adds semantic claims nor removes evidence. The original
input manifest and native chronology, currentness, source hash, decision,
verification, contradiction and publication guards still apply. A transport
failure that displays saved Run facts is a native fallback, not a successful
AI result.

Offline re-encoding of the two synthetic Astra outputs measured at
`160cf0e` preserved all exact claim/source identities and the originally
emitted dependency arrays in traversal order:

| Corpus | Original JSON bytes | Compact JSON bytes | Reduction |
| --- | ---: | ---: | ---: |
| V1 | 2,078 | 1,246 | 40.0% |
| V2 | 3,660 | 1,540 | 57.9% |

The previous measured provider calls were 542/1,025 completion tokens
(including 21/12 reasoning tokens), 13.421/23.550 seconds, respectively.
The byte reduction is offline evidence only, not a measured latency gain.
For a paired live trial, use the identical frozen additional-feature
benchmark with `BENCH_FEATURE_PROFILE=history_alias`,
`BENCH_FEATURE_CASES=task_history_distillation`,
`BENCH_FEATURE_CORPUS=v1` or `v2` and the same provider bridge, native
validation, actual model and grading. Compare real usable output and wall
time against the Default profile, not just the size of the wire response.
