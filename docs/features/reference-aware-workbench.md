# Reference-aware work previews

[한국어](reference-aware-workbench.ko.md) | **English**

![Task Refine with the work preview and conversation, without duplicated definitions](images/white-preview.en.jpg)

*Full App with synthetic data in a nonpersistent WKWebView; browser fixture evidence.*

New preview generation writes a substantive description of the work, retaining
concrete context, decisions and the intended approach when recorded. The goal
states the intended outcome. Background, scope and approach add distinct
information rather than repeating the description. The completion checklist
groups related procedural steps into independently verifiable outcomes, usually
zero to three items, without imposing a hard limit or discarding explicit
independent acceptance criteria. Material constraints, completion criteria,
assumptions and exact source bindings are retained. Existing stored versions and explicit Apply checks are unchanged.

The optional **Fast (experimental)** agent profile tries one strict combined
planning-and-preview request when no previous source-bound draft or explicit
reference context requires the ordinary workflow. If retrieval is needed,
the same retrieval decision, exact local references and finalizer are used.
Invalid experimental output falls back to the ordinary workflow. The default
profile always uses the existing two-stage generation. A new conversation
message still gets a separate assistant reply before its preview is prepared.
The generated draft retains the exact agent's prompt ID/version; no Task or
reference is applied automatically. The generation workspace stores local
stage timings and metadata-only model/input/image sizes and token counts when
the provider supplies them. These figures are diagnostic, not a promise of
speed or model quality.

Preview planning and final writing each use the shared **AI request timeout (seconds)** in AI setup (default 180; range 1–3600). The deadline includes the complete response body. These stages run sequentially with local retrieval between them, so the whole preview can exceed one request deadline. Queue waiting is outside that deadline. Saving a timeout applies to new requests without restarting. A timeout leaves the job failed and available for an explicit retry; preview generation does not automatically retry.

Refinement now prepares its work proposal through a retrieval plan, relevant local
Vault evidence, and a structured final preview. When a complete retrieval plan requests necessary search, it finishes before the preview is saved. Absent context is omitted instead of creating assumptions; an
unnecessary search, an empty search and a failed operation remain distinct states.
The canonical Task changes only after an explicit apply.

Each generated preview stores description, background, goal, scope, non-goals,
constraints, completion criteria, initial approach and assumptions. Used claims retain
exact document versions and sections. Finding a document does not mark it used or
adopted. A source, Task, conversation or saved preview change during generation keeps
the late result from replacing the current preview.

Optional investigation runs independently of the conversation and does not retry
forever. It classifies evidence as critical, supporting or ancillary. Current critical
and supporting findings can ground the next reply once; ancillary evidence remains in
the reference data. A newer conversation makes unfinished older investigation stale.

The native application supports reading, comparing, editing and restoring immutable
preview versions. Restore appends a new preview and leaves Task history unchanged.
Explicit apply checks the current preview, content hash, Task revision, conversation,
hierarchy and sources in one transaction. Failed checks preserve the user's work.
Opening Refinement starts the first preview automatically when no preview or pending
job exists. The workspace reloads saved previews and background findings while the
conversation remains available. Editing keeps the original preview version and hash;
a newer background result cannot overwrite an unsaved edit. Save or cancel the edit
before leaving, and use Apply to Task when the current preview is ready.

Type @ in the message composer to search local documents and sections. Arrow keys and
Enter insert an exact mention without sending. Text and mention bindings are saved
before Send and restored when Refinement reopens. Only sent mentions enter conversation
context. References group passages under exact document versions, with 20 documents per page.
Text, status, evidence aspect, information type and recorded-use filters remain
available with zero results. New sources and sections wait behind Show new references;
accepting them or changing a filter/sort is explicit and preserves reading order. Check references starts another bounded optional
investigation without blocking the composer. Exact sources remain openable after an
indexed file move; unavailable old content produces a recoverable read error.

See the [feature specification](../../specs/019-reference-aware-workbench/spec.md) and
[native adapter contract](../../specs/019-reference-aware-workbench/contracts/application-api.md).

The reference viewer keeps exact document-version and section bindings through
back/forward navigation. Loading failures offer retry, and closing restores focus to
the source control. Version comparisons request both saved versions explicitly;
restoring a historical version is a separate action from applying a Task change.

Select several lookup results and use Insert selected mentions to add them in selection
order, or press Enter/Space in the composer to insert the active result. Lookup rows
include source identity and version to distinguish duplicate titles. Backspace/Delete
removes a whole bound token; editing its text or pasting a readable label does not
silently create a source binding. The preview shows each assumption's saved status
separately from its basis. Recorded viewing and mentioning remain distinct from actual
use, adoption and exclusion in the reference filters.

Actual use follows a Capture into the Task created by its recorded acceptance or apply
decision. Sharing an origin Capture does not share references between Tasks. Knowledge
retains exact document versions and sections, combining use and counterevidence with
the stored statements they grounded. Viewing, mentioning and discovery alone do not
create publication links. An explicit exclusion remains effective until the user marks
that source used again; automatic generation or adoption does not undo it.

## Partial generated previews

Absent optional strings and lists are filled with empty values. A missing title, description or goal can reuse the exact Task context in the displayed draft. Capture text can supply an unrefined description; an unavailable goal remains incomplete. Apply replaces the entire Task definition with the reviewed draft, including empty fields, without merging values from the existing Task.

An incomplete retrieval decision skips the lookup and marks reference coverage unchecked, rather than claiming no search was necessary. Missing optional investigation is skipped. Partial previews expose their diagnostics for user review. Explicit wrong types, invalid supplied references and unsupported source-backed assumption bindings remain errors. These repairs do not add a model request or retry: planning and finalization still use one request each.

Generated preview text is limited to 12,000 Unicode characters per field, rather than UTF-8 bytes. Errors identify the field and distinguish a wrong JSON type from excess length. Omitted fields inherited from saved Task/Capture context display the complete original text in the draft; they are not silently truncated to fit a model-output limit.

Structured preview requests now send a strict JSON Schema to the provider. `description`, `background`, `goal`, `scope`, and `nonGoals` are strings; `constraints`, `completionCriteria`, and `initialApproach` are string arrays. The prompt includes a string example for multi-line scope. A returned scope array remains a type error; it is never silently joined or adopted. Provider refusal or incomplete output is reported before preview application. Existing missing optional-field recovery and explicit user Apply are preserved.

Preview source bindings use request-local reference IDs. Search results and explicit mentions are merged before IDs are assigned; the provider schema permits only those IDs. The application restores the exact document, revision, and section from the request snapshot, then runs the existing claim, assumption, revision, and transaction checks. Unknown IDs, duplicate claim/reference bindings, and malformed references fail without dropping evidence. With no references, claimSources must be empty. This adds no model call or automatic retry; Knowledge keeps its separate exact-source and quote contract.

Refinement keeps the Task title separate from its description. Chat can request a title change; Edit preview also edits the title directly. New or changed Task titles must contain 1-70 Unicode scalar values, counted consistently by JSON Schema, Rust and the UI; this is not a 140-byte limit. Korean syllables and ordinary emoji each count as one; combining marks and joined emoji contain multiple values. Over-limit edits remain visible and cannot be saved or applied. The reviewed draft title is applied with the other fields. Historical previews without a title keep their original bytes and hash and display their full description as a compatibility title; shorten and save an over-limit legacy title before applying. No title enforcement call or automatic retry is added.

Apply to Task commits the reviewed revision, records it as refined and completes the refinement session in one transaction. The Workbench closes refinement, refreshes the lanes and opens the acknowledged Task, including when a Capture becomes a Task. Existing Tasks keep their identity. Failed Apply retains the preview; the acknowledged Task definition and checklist appear immediately in Work, even if the post-save refresh is delayed. Reference, head, context and Task revision checks still apply.

General Task edits may retain an unchanged legacy title over 70 characters. Refinement Apply always requires a valid title, including a title recovered from an older preview or omitted AI output; explicitly edit and save a shorter title first.

### Retrieval contracts and draft saves

Retrieval plans use separate search/no-search schema branches. No-search plans require empty queries and null requery. Search plans require 1-4 nonblank queries and at most 2 requery queries, each limited to 500 Unicode characters. Unsupported aspects are rejected before dispatch. Missing legacy controls remain explicitly unverified without invented evidence or model retries.

After an acknowledged preview edit, the saved version remains current even if refreshing fails. Refresh failure is reported separately; the next edit uses the saved version and hash. Knowledge drafts without an evidence snapshot are read-only. Generate a new draft to recover editable, source-bound content.

If Knowledge correction is acknowledged but the subsequent read fails, the UI retains the acknowledged body separately and offers a read-only recovery screen. Editing, restoration, notes, and publication stay unavailable until the canonical Task, revision, content hash and body are confirmed. Retrying recovery only reads; it does not repeat the correction or invent evidence metadata. Responses from an earlier Task cannot update a different Task after navigation.

Routine search decisions, empty search outcomes and technical diagnostics are available in collapsed **Reference search details**. Search diagnostics, including unverified retrieval, remain in collapsed details; actual partial-generation guidance and evidenced critical findings remain visible. Title validation appears beside an invalid current title; valid titles have no error guidance.

Workbench cards stay 320 px wide on desktop and shrink only when the available lane is narrower. When the available Workbench content width is below 1,200 px, preparation lanes stack vertically in priority order: Refined Tasks, Refining, then Inbox. Each lane scrolls horizontally and keeps its fixed-size cards. Wider workspaces retain the left-to-right layout and keyboard-focusable vertical card scrollers; headings stay outside each scroller.

![Narrow Workbench with priority-ordered horizontal card lanes](images/workbench-compact-lanes.en.png)

Workbench cards use a fixed 320 × 240 px desktop size. Each lane uses its available width for additional card columns without stretching cards; wide lanes keep their independent vertical scroll and compact lanes use horizontal scroll. Titles and original-content previews show at most two lines with ellipsis, and actions share a consistent bottom baseline. Full text remains available in Task detail or Capture refinement. The Subtasks button opens the parent Task detail, where its hierarchy can expand without changing board card size.

The preview starts with summary, goal and completion criteria. Scope, constraints
and approach are expandable; editing and comparison retain all existing fields.
New previews do not create completion criteria from missing context. Applying replaces the entire Task checklist in the same transaction, including checked and manually added items. All new items start unchecked; an empty or omitted criteria list clears the checklist. Generating alone changes no Task. Checking records user checklist state; it is not proof
of execution or evidence verification and does not complete or publish the Task.

The wide Refinement screen keeps the preview in a large reading card on the left. The existing conversation is at the upper right, with short evidence titles and excerpts below it. Full source filters remain available in the evidence disclosure. The reading and support columns scroll independently; narrow windows stack the preview, conversation, then evidence.

The preview modal and main reading card expand with the window, including ultrawide displays. Prose line length is constrained inside the fluid surface; the existing chat and evidence remain in the supporting column.

Preview keeps the main reading area and gives the existing chat/evidence rail a responsive width (340–720 px on desktop), stacking below the preview on narrow windows. Task Refine shows one generated preview instead of repeating the saved definition below it. If no generated preview is available, the existing Task definition remains editable in that same preview position. An already-open legacy definition edit stays recoverable until saved or discarded.

## Task lifecycle and completed history

Opening Refine reads the existing session without reactivating an applied refinement. Preview generation and later refinement conversations have their own lifecycle: a Task with an applied refinement stays in Refined Tasks until an explicit Task lifecycle action changes its placement. A received Task can still enter the initial refining flow.

Work Log entries and comments render Markdown, including headings, lists, tables, code and the shared compact diagram viewer. Use **Copy** to copy the original Markdown, **Edit** to change the raw text in a plain textarea, and **Delete** with confirmation. Manual Work Log deletion also removes its attachments and comments. A linked Codex execution's original evidence remains read-only, and completed Tasks must be explicitly reopened before editing existing records. Comments on active Tasks can be independently edited or deleted. Use Shift+Enter for a newline in the comment composer.

![Rendered Work Log and comment](images/worklog-markdown.en.png)

![Plain Markdown textarea for editing](images/worklog-edit.en.png)

Completed Tasks expose past refinement, saved preview versions, comparisons, references and sessions for reading. They reject new refinement messages, preview generation, edits, restoration and application, including results that finish after completion. Task definitions, checklist state, decisions, links and existing Work Log evidence are read-only. Knowledge draft correction, review and publication remain separate and available. An explicit reopen preserves the original completion record before allowing new work.

### Fast refinement turns and investigation

The Fast profile can fuse the reply and preview decision, only when the exact
pre-reply session and head still match. It retains the normal retrieval and
finalization gates for required or explicitly selected references. Investigation
uses request-local IDs restored to exact document revisions before validation.
Invalid output or changed context uses the established guarded path; no proposal
is automatically applied. Default keeps the original workflow.

### Experimental compact preview wire

The opt-in `latency_v3` profile extends `latency_v2` and changes only its
prefetched preview representation. The finalizer emits short claim keys (`id`,
`r`, `role`) and can use `null` for no optional investigation. The controller
restores the canonical typed fields and no-investigation state before the
existing source membership, revision and persistence validations. The original
Fast fallback, full preview text, explicit source roles, and human review
boundary remain intact. This experiment does not impose output-length caps.
Its effect on live quality and elapsed time must be measured independently.

`preview_compact_facts` independently tests the same compact preview transport
with additional fact-preservation guidance: keep material costs, quantities,
intermediate totals and permission-sensitive actions while removing repetitive
prose, not detail. `fused_turn_compact` independently keeps the fused reply and
preview generation contract, with explicit `null` representations for no
retrieval and no optional investigation. Omitting these required fields is
rejected; actual needed retrieval retains its original structured intent.
Both variants inherit `latency_v2`; native scope, revision, source and save
checks remain unchanged. Neither is a measured speed or quality guarantee.

`latency_final` combines the measured candidate routes: fact-preserving
compact preview, compact fused turn, and the independent Capture low-effort
preference with `latency_v2`'s exact-input Knowledge text catalogue and History
citation aliases. The slower Knowledge claim-compact experiment is excluded.
Default and Fast remain unchanged; select `latency_final` explicitly in AI
settings to use it. On 2026-12-29 the exact Astra 6.3 paired V1/V2 evaluation
(source `18e911d528c4`) measured 25 common-success cases: mean quality
98.00 to 98.08 and mean elapsed time 15.49 to 13.98 seconds. The candidate
completed all 26 cases, with 13 at or below 10 seconds; Fast completed 25,
with 11 at or below 10 seconds. The unmatched failure was on an unchanged
Report Cleanup route. Preview V1 quality declined from 99 to 95. Knowledge
remained the main latency bottleneck, and the 10-second suite target was not
achieved. The profile remains experimental, not a replacement for Fast.
