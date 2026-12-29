# Task-centered Workbench

**English** | [한국어](conflict-gated-workflow.ko.md)


Workbench keeps Capture at the top, with active Tasks and recent completions directly below. **Focus active work** hides other sections. Refined definitions show **Refined - Revision N**; applied refinement is not an ongoing execution state. Explicit Subtasks expand below their parent with indentation. See [Refinement and Subtasks](refinement-preview-status.md) for boundary context, automatic parent completion and Knowledge publication.

## Capture and shape work

Capture a thought, problem, or existing solution without choosing a mandatory sequence of stages.
The compact two-line Workbench entry keeps the Capture and Task choices with its save action below
the text, where the row wraps when the available width is narrow.
Simple work can become a **Task** immediately. Use [Refinement](refinement-preview-status.md) when
more context or a reviewable proposal is useful; preserve solutions already recorded in the Capture.
Press **Enter** in the Workbench entry to save it; use **Shift+Enter** for a line break. Enter during
IME composition is left to the composition, so the text can be completed safely.

A Capture can lead to multiple Problems and Tasks. The Connection panel is for Task-to-Task work.
Search the Workbench by a Task title or its original Capture, choose a recent or completed Task,
and then choose prerequisite, related, or split-from. Internal Task IDs are never required. These
links preserve the flow of work without
imposing a one-to-one relationship. Related work is visible and can be unlinked from either Task;
prerequisites retain their direction.

## Resume from the board

Below Capture, **Active tasks** lists in-progress Tasks, **Recently completed** shows the latest five completions, and **On hold** opens a separate list. Use Compass → **Completed tasks** for full history. The category board separates **Inbox**, **Refining**, and **Refined Tasks**, and each item appears once. In-progress Tasks stay in the active panel even if they have a refinement session. Cards keep their category name and available actions; narrow windows stack the lanes.

Use the search bar at the top of Workbench to find cards by title, available description, original Capture text, distilled Capture text, or category. It searches the loaded board locally (case-insensitive, all typed words must match), including active, held, nested and older completed Tasks. Results open the same Task or refinement; clearing the search returns to the normal board without changing workflow state. Work Logs and Vault documents are not searched by this bar.

A Task is distinct from a Task in progress. Start work explicitly, then complete it with evidence;
a completed Task can be reopened. Refinement readiness shows which preparation fields are filled
and which still need attention. A field can be marked not applicable with a reason. Readiness helps
resume work and does not create another mandatory approval gate.

## Keep the work record

Opening a Task opens a focused modal over the Workbench. The background is unavailable while the
dialog is open; `Escape` or **Close Task detail** returns focus to the opener when it remains
available. Escape applies only to the topmost dialog even if focus leaves it, including during
loading or a load error. Unsaved-change confirmation and mutation-time close restrictions remain
in effect. The detail includes **Work**, **Refine**, and **Review**: Work places the current Task
definition, checklist, and decisions on the left and the Work Log on the right. On wide
windows the Task context uses about 60% of the split, while the log retains a minimum
width of 320px; narrow windows stack the sections. Refine reads the definition and enters an explicit edit mode; Review groups
readiness, conflict review, completion, and Knowledge. The dialog keeps its own scroll
surface and uses the available window height on narrow screens. Task-local drafts and the selected
tab remain available while the Workbench is open. The definition is read-only here,
can be collapsed, and shows the current detail, outcome, scope, non-goals, and validation criteria
without reopening Refine. On a wide, tall desktop, Task context and the Work Log feed scroll
independently in the available modal height. In narrower or shorter windows, the feed keeps a
bounded scrolling area within the regular modal. The Work Log heading and entry composer remain
outside the feed, above the newest-first records. Pane scroll positions and unsent drafts are
restored when returning to Work or reopening the Task. Saved screenshots display as thumbnails;
select one to enlarge it in a popup, then select the enlarged image, backdrop, close button,
or Escape to dismiss it and return focus to the thumbnail.
In-progress Tasks initially open Work, Tasks not yet started open Details, and completed Tasks open
Review. Later openings restore the Task's selected tab. Work shows up to five unfinished checklist
items initially; expand the list to see all items, including completed ones.
On macOS, an unhandled Escape outside a dialog suppresses WebKit’s default cancel action so the main window can remain in full screen; native dialogs and IME composition keep their own behavior.

Task detail keeps six editable definition fields—title, detail, outcome, scope, non-goals, and
validation criteria—beside Work Log entries, attachments, comments, checklists, and decisions.
The read-only current definition in Work renders saved Markdown headings, emphasis, lists, code,
quotations and tables with the same safe renderer as Knowledge. The saved source is not rewritten,
and Work Log scrolling, image previews and checklist actions remain independent.
**Original capture** preserves the text used to start a Task, including one created directly from
the Workbench, so later refinement does not hide its starting point. The Details tab also shows a
Task journey: an evidence-backed trace of the original idea, refinements, recorded work, decisions,
and completion. Its pale chronological connectors show recorded order only; they do not claim that one event caused
another. Opening it reads a saved graph or queues one durable refresh. AI may supply descriptive
labels of up to 48 characters and optional evidence-backed relationship suggestions;
the recorded events, their order, and chronological links remain immutable. Select a node to open
the recorded Activity in a focus-trapped detail dialog, including its time, source content,
structured changes, results, and clearly labelled AI relationship evidence. Previous, next, and
linked-event controls move through the same dialog, and closing it restores the selected graph
position and keyboard focus. A current saved graph is
reused, and a missing or failed AI interpretation falls back to short local labels and the recorded
chronology.
The journey is laid out as a spacious three-column flowchart so long labels remain readable. Start,
decision, and completed events use distinct shapes and restrained status colors; these are visual cues
for their recorded event types, not additional workflow states. Decisions, definition changes,
completion, and junction nodes receive additional visual prominence. Recorded timestamps appear on nodes,
and a gap of at least one day receives a localized break marker on its connector without changing
the diagram's fixed spacing. On a narrow window the same sequence stacks into one readable column.
Separate crosslinks show only AI interpretations supported by recorded evidence: **Supersedes** means
a later event replaces an earlier choice, **Derived from** means later work explicitly stems from
earlier material, and **Requires** means the earlier event is a prerequisite. Line patterns and end
shapes distinguish these meanings without relying on color. Selecting a connected node emphasizes
its incident crosslinks and reveals their rationale and quoted evidence; chronology alone never
creates one of these relationships.

Before generating a Knowledge draft, draft preparation ensures that current lineage exists by reusing a
current saved graph or generating and persisting a fallback or AI interpretation. The draft can use
recorded evidence together with decision evolution, replaced choices, derived outcomes, and true
prerequisites. Inferred links remain reviewable suggestions rather than proven causes. Before drafting,
Review shows the current lineage; after a draft exists, it shows the exact lineage snapshot stored with
that draft. Loading, fallback, and failure states remain explicit, and a failed lineage refresh can be
retried. The user still reviews the draft and decides separately whether to publish it.
See [Task lineage and Knowledge](lineage-knowledge-layer.md) for the dedicated journey and
generation contract.
Press **Enter** in a Work Log entry to add it; use **Shift+Enter** for a line break.
Checklist items and Work Log comments also submit with **Enter**. Empty input and Enter during IME composition do not submit.
Paste a screenshot into the Work Log entry to attach it directly; an image-only entry is allowed,
and ordinary text paste continues to insert text normally. The selected attachment filename remains
visible until the entry is added or replaced.
Saved image attachments appear inline in their Work Log entries, including images imported from legacy records. Other attachments display their filenames. Saving an image also queues Korean and English AI summaries; existing images offer a summary action, and completed summaries follow the interface language.
Work Log entries appear newest first, and each recorded entry shows its date and time in the local
locale.
Edits stay local until **Save changes**. An independent saved mutation or refresh preserves a dirty
definition draft; it does not silently replace those six fields. Saving sends the draft's expected
Task revision. If the same field changed elsewhere, compare the latest record with the user's draft
and deliberately keep the draft or use the latest value. A failed save keeps the input and its
error visible for retry.

Closing Task detail or selecting another Task with a dirty definition asks the user to **Save**,
**Discard**, or **Keep editing**. The shell keeps an open detail mounted while its route is hidden,
so normal navigation does not discard that draft. This is explicit-save protection for Task
definition fields, not Task autosave: it does not promise durability on app quit/crash or cover
every auxiliary form.

Use **Add completion evidence** to begin completion. Completing a Task does not automatically
complete related Tasks. Creating a private Knowledge draft and publishing it are also separate
explicit decisions; see [Completion and Knowledge](completion-writeback-archive.md).

## Review conflicts without blocking work

Conflict review runs asynchronously and preserves its attempts and evidence. Cancel or retry a
review from its controls. A result becomes stale when the relevant Task or Capture, Vault evidence,
or review scope changes. Failure does not turn missing evidence into a clear result, and a conflict
does not automatically approve or block a Task.

Queue can also open reports retained from the previous workflow. Their visible conflict-decision
controls save the user's decision and note; they do not restore the retired Problem approval flow.

## Remove a Workbench item

Each Capture, Task, and migrated Problem card has a Delete action. Task detail also offers Delete. The confirmation shows the item title; Keep item or Escape cancels it. Unsaved Task changes first require a save, discard, or keep-editing choice. Confirmed deletion preserves the original record and hides it from the Workbench. Cancelling leaves the card in place; a failed request leaves the confirmation open with the error. Confirmed items disappear after refresh, while related Knowledge records and vault files remain intact. A pending refinement result cannot make a deleted item visible again.

Related Spec Kit: [012 — Task-centered Workbench](../../specs/012-task-centered-workbench/spec.md).
Historical contract: [002 — Conflict-Gated Workflow](../../specs/002-conflict-gated-workflow/spec.md).

Refinement also occupies a workspace column rather than floating above the Workbench. Capture refinement shows Workbench and refinement in equal columns; Task refinement keeps the mounted Task detail on the left and refinement on the right, preserving unsaved Task inputs and the selected tab. Narrow windows show refinement with a return action. Conversation and a document-style proposed-result preview are visible together, with the private saved note in a disclosure. Each proposal remains unapplied until explicitly accepted; editing updates its actual fields. Accepted Task changes refresh the retained detail. Workbench-only legacy Problem refinement uses the same dock layout with its existing preview and APIs.
