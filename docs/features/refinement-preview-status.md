# Context-preserving Refinement

**English** | [한국어](refinement-preview-status.ko.md)

Refinement helps turn a Capture or Task into reviewable work while preserving its original context.
A Capture that already contains a solution does not have to discover that solution again. Simple work
can become a Task directly; refinement and Problem approval are not mandatory gates.

Task details and refinement dialogs expand with the window, keeping outer gutters and scrollable content. Refinement uses separate preview and conversation panes on wide windows; narrow or short windows use a single scroll flow so the composer and actions remain reachable. Problem refinement also grows with the window, and proposal editing offers a wider reading and editing area. Small confirmation dialogs keep their compact size.



Completed AI answers in refinement and Explore use the same Markdown reader as Knowledge and execution reports. It supports headings, lists, tables, code fences, Mermaid and safe static SVG. Diagrams can be enlarged by clicking them or the enlargement control, closed with another click, the close button or Escape, and inspected as escaped source. The in-progress answer remains plain text until the presentation completes; user messages and editable fields retain their original text.

## Images in Capture and refinement

Capture and refinement messages accept multiple images per entry, using **Attach image** or pasting
from the clipboard into the text field. PNG, JPEG, GIF and WebP files up to 10 MB each are supported.
A thumbnail and filename appear before sending; **Remove image** removes only that image. Text is
optional when an image is attached. Selecting or pasting more images appends them to the existing attachments.

Saved images remain in the local database and appear when reopening refinement. The original
Capture image and conversation images are sent to the configured AI provider for both chat and
proposal generation; these requests need a model that supports image input. Provider failures
remain visible and do not discard saved images. Unsent refinement images survive closing and
reopening the panel during the current app session, and failed sends retain the attachment.

Saving an image-only Capture automatically starts AI analysis of its text, tables, and key content, then prepares an initial refinement preview. Open Refine to review the result; no extra message is required. Older image-only Captures start this analysis on their first refinement open if no conversation exists. Reopening does not repeat the analysis. Uncertain details should be identified instead of guessed, and applying the proposal remains a user decision.


After a proposal is applied, Workbench keeps the updated board even if an earlier background read finishes later. Refreshing the board does not interrupt the first automatic preview for a new Capture.

## Work in the refinement panel

When a loading work draft appears above proposed results, a 24px section gap separates the draft card from the results heading.

Open **Refine** from a Capture or Task, or resume the saved refinement shortcut in Workbench.
Refinement opens in a focused dialog: the proposed result stays in a scrollable left pane while the
full conversation history and composer stay together in a right-hand chat pane. The rest of Workbench
is unavailable until the dialog closes. Closing restores keyboard focus after the dialog has been removed. The docked conversation’s Context control expands or collapses context independently of its preview selection. The docked conversation permits the next message as soon as the response is received, without waiting for its text animation. Keep working notes with the proposed result; the saved notes,
scroll position, and conversation history support returning later. New messages scroll the conversation to the bottom. The view follows answer animation and image loading until you scroll up to read earlier messages.

**Send** or `Enter` submits a message; `Shift+Enter` inserts a line break. `Ctrl+Enter` and `Cmd+Enter`
also submit. Send is
unavailable while the current submission or response is being processed. Every provider turn includes
the original Capture and ordered conversation history, even after a transient draft is cleared.

On wide windows, the preview uses roughly 60% of the workspace and the chat uses 40%. The conversation
occupies the height of its column, with its own scrolling history and an unchanged composer at the bottom.
Linked evidence remains available by scrolling the support column. On narrow or short windows, the panes stack. Short conversations sit directly above
the composer; new messages appear below earlier messages, moving the history upward. While a response is being prepared, the conversation shows
an accessible localized status with an animated ellipsis. The current refinement endpoint returns a complete
assistant message after polling; when that new message arrives, the panel reveals it progressively as a
presentation effect. Stored conversation history is shown immediately and is not replayed. Opening the
refinement dialog keeps the underlying Workbench scroll position fixed until the dialog closes.

A background preview can produce proposals. Review each proposal separately: edit, accept, or reject it.
Accepting one proposal does not accept its siblings. Chat responses and proposal retrieval proceed independently; a delayed read still displays the latest proposals.
Task proposal previews show the complete meaningful Task result fields—title, detail, outcome, scope,
non-goals, and validation criteria—including responses that return the detail as `body` or nest the result;
accepting the proposal preserves those values in the Task detail.

## Refine the same Task and focus active work

Refinement updates the existing Task ID and creates a new definition revision. A Capture is promoted
to a Task with the same ID; subsequent refinement continues that Task. The original leaves Inbox
and is shown on its card and under **Original capture** in Task details. Reopening refinement from
the Task resumes the original Capture conversation. Tasks created with different IDs by earlier
versions retain their IDs and use their existing Capture links. A provider response labelled “new Task”
in an existing Task session is treated as a Task revision, so Apply does not create an unrelated copy.
An already applied preview can be edited and applied again to the same Task without another AI call.
The entire Task definition and checklist are replaced by the reviewed draft; checklist items start unchecked. Existing work logs remain intact. The application may advance the Task revision
only through its own prior applied preview lineage; independent changes to the Task definition still
require a fresh preview. Applying the exact already-adopted version again is a no-op.
After Apply, the Task workspace shows **Refined - Revision N**. Applying a Task
preview returns to **Work**. Refinement is separate from execution state: **Start work** moves the Task to **In progress**. Applied sessions
leave the Refining shortcuts. Workbench places all in-progress Tasks immediately below Capture, with **Focus
active work** to hide the other sections without losing selection or drafts.
When an accepted preview replaces the canonical Task title, the mounted Workbench card and Task
detail use the same brief content transition for that exact applied revision. Background polling,
reopening the app, browsing history, and ordinary navigation render titles without replaying it.

## Explicit Subtasks

Propose a Subtask only when the user asks to split out independently completable work.
The **Split into a subtask** action explicitly creates it; ordinary refinement cannot create a child.
API clients must include the top-level `intent: "split"` when applying a Subtask. The preview states why it needs a separate
boundary, its parent, scope, non-goals and validation criteria. Accepting it also accepts the parent
Knowledge rollup described below. The parent and children appear as an expandable, indented tree;
Task detail links to the parent, siblings and children. Historical `split_from` links remain provenance,
not ownership. Hierarchy members retain their records; deleting them is blocked to preserve completion
and Knowledge evidence.

Every Task refinement includes its parent, siblings and children, including their scope and non-goals.
A changed family snapshot invalidates a pending proposal: refine again before applying. This avoids
applying a split based on outdated boundaries, including after accepting another Subtask proposal.

Completing a Subtask with evidence creates a cumulative Knowledge revision on its parent and
**automatically publishes it to the same parent Vault document**. Other Subtasks remain open. The
parent closes automatically when every Subtask is complete, and completed nested parents roll up
to their own parents. Reopening a child reopens completed ancestors while preserving historical
completion evidence and Knowledge revisions.

Completion and local Knowledge revision creation commit together; retrying the same completion
cannot create duplicates. A durable publication outbox retries after reopening the Task or restarting
the application. External edits to the Vault file are preserved and publication errors remain visible
on the parent. Restore the expected file or resolve the edited document before retrying publication.

## Interruptions and errors

- Provider or proposal-loading errors remain visible. Previously saved context is preserved.
- If loading the session, job status, or proposals fails, use **Retry** to reload the saved result
  without resending the AI request. Message and workspace-note drafts remain in the panel.
- If an assistant response is confirmed failed, the message submitted in the open panel returns
  to the composer when it is empty, so the user can choose to send it again.
- After opening a session, status polling uses read requests and waits for each request to finish
  before starting another.
- Refinement writes acquire the database writer slot before reading state, with bounded waiting
  for contention. This prevents stale read snapshots from failing when promoted to writes.
- Closing saves the current workspace notes and position. If saving fails, the panel stays open
  with the error and the notes so closing can be retried.
- Closing during a provider job does not cancel that durable server job. Its late response must not
  overwrite a different open item; reopening the original item can recover the saved result.
- Returning after a successful save, including an app restart, restores the saved refinement workspace.


### Independent chat and preview

Chat requests generate a short answer first. Once it is saved, Send becomes available again. Full
proposal generation runs separately as **Refinement preview** in the AI queue, with its own progress,
cancellation, and retry. The preview can keep updating while you send the next message. A preview
failure leaves the saved chat answer available; retry from the queue or send another message.

A new message supersedes older preview work. Delayed results and proposals from an earlier turn cannot
replace or apply over the current conversation. Closing the dialog leaves background work running;
reopening restores its status. If the application exits during generation, the interrupted preview
can be retried from the queue after restart. Changes still require explicit review and Apply.

## Keyboard behavior

Refinement and Task detail keep Tab and Shift+Tab inside the topmost dialog, including the saved-note
disclosure. Focus that leaves the dialog, or is lost when a control is disabled or removed, returns
inside. `Escape` is handled even when focus has fallen onto the page background; it applies only to
the topmost dialog and cancels the default key action. Task detail also handles it while loading or
showing a load error. A blocked close during a Task mutation still consumes the key. Unsaved Task
changes retain their confirmation, and refinement saves its draft before closing; a save failure
keeps the dialog open. Closing restores focus to the trigger when available. Native confirmation
dialogs and IME composition retain their own Escape handling. `Enter`, `Cmd+Enter`, and `Ctrl+Enter` send only
outside an active IME composition. Real macOS fullscreen, Korean IME, and VoiceOver verification
remain manual checks.

## Continue a migrated Problem

Problem-only records from the previous workflow remain discoverable through **Refine**. Their
conversation uses the existing Context/Detail Preview. The Preview status opens Context; a loading
error leaves a visible retry action. Apply a generated Preview only after reviewing it.

Applying changes creates a new Problem revision. The active conversation follows that revision,
and a later reviewed Task proposal retains its exact Problem provenance. A stale change is rejected
instead of silently overwriting newer work. Tracking the conversation and accepting a Task remain
explicit user decisions; no retired Problem approval or Solution-creation step is required.

The previous **Explore next Solution** and **Create Problem** modal routes are not entrypoints in the
current Task Workbench. They do not define required stages for new work.

## Verification scope

Automated scenarios cover ordered multi-turn requests, preserved Capture context, proposal decisions,
retry, interruptions, and exact Problem provenance. Deterministic local provider tests verify request
contents and workflow behavior; they do not establish real-model answer quality or latency.

See the [interactive coverage record](../testing/interactive-coverage.md) for actual packaged results
and exclusions, and the [Task-centered Workbench guide](conflict-gated-workflow.md) for the full flow.

Related Spec Kit: [012 — Task-centered Workbench](../../specs/012-task-centered-workbench/spec.md),
[005 — Refinement Preview Status](../../specs/005-refinement-preview-status/spec.md).

## Migrated Problem refinement

Migrated Problem-only items retain their existing context and preview controls, but open as native modal dialogs above the current page. Their dialog is mounted outside the Workbench application container, so it does not depend on a Workbench grid column or participate in page flow. Background interaction stays blocked until dismissal; opening the same dialog again does not create another modal instance.

Task and Capture refinement remain body-portal dialogs. Opening or restoring focus does not scroll the document, and refinement does not hide the underlying Task list as an inline workspace column. Closing restores the document scroll position and leaves unsent conversation input available on reopen.

Workbench refreshes keep the newest requested board snapshot. A delayed read
from before Apply cannot move an acknowledged refined Task back into refinement.
Applying a preview preserves running and held execution states; rejected Apply
requests leave the card in its existing lane.

## One Task workspace

Open a Task by its title, card, or Open Task action. Normal Tasks start on **Work**,
completed Tasks on **Review**, and Refining entries on **Refine**, unless a
remembered tab is restored. Opening Work does not start a refinement session.
The **Refine** tab replaces
separate Task refinement dialogs and the former Details tab. It shows the
unapplied proposal beside the conversation and evidence; saved Task definition
fields remain below the preview and can still be edited directly. **Work** keeps
the checklist above the Work Log. **Sessions** and **Review** keep their existing
execution and publication boundaries.

A Capture has only refinement before its first Apply. Apply opens the resulting
Task workspace. Existing directly registered and legacy Tasks keep all tabs,
even when they have no refinement receipt. Running and held Tasks retain their
execution state when refined again. Inbox and Refining cards keep a Refine entry;
Task cards with Open Task do not show a duplicate Refine action. Other Task tabs
also use the Refine tab instead of a duplicate button.

Tab navigation and closing preserve unsent conversations and save workspace
state. Unsaved preview edits block leaving until saved or canceled; canonical
Task and Knowledge edits retain their save/discard guards. Returning to a Task
restores its remembered tab and drafts without a second modal or focus trap.

Task tabs own a shared section spacing rule: the first panel starts one spacing
step below Task actions, and subsequent panels use the same spacing without
adding their own top margin. This applies to Refine, Work, Sessions, and Review.

## Automatic incoming preparation

While the app window is running, regardless of the selected screen, incoming Captures are prepared oldest first, one at a time. An existing running refinement pauses the automatic queue. Existing sessions, saved previews, failed generations and user conversations are not automatically overwritten or retried. Switching screens does not stop preparation. Closing the app stops picking new items; saved native job state is checked when reopened. Incoming items added through native tools are detected within five seconds. Unchanged polling results preserve card rendering.

Cards show the refinement round and current state: refining, awaiting your review, or needs attention. Generated drafts wait for user review and explicit adoption. This queue does not apply proposals, create Tasks, or publish Knowledge. Further rounds use the existing refinement conversation.

The existing Capture title/content preparation runs first. Automatic refinement waits for its current-source result to finish and be applied; failed, stale, or pending title jobs are not bypassed. It uses that saved context and does not write back to or regenerate the Capture title.
