# Current interface guide

**English** | [한국어](visual-guide.ko.md)

The main workspace captures show the point-color update; Task and Knowledge captures show the white-theme interface from `3898f3f` (2026-12-16). They use the real App in an isolated macOS WKWebView with synthetic data, not the installed app or a real AI service.

[Reproduce the captures](../testing/current-ui-capture.md)

## 1. Capture an idea or register a Task

The sidebar opens **Workbench**, **Compass**, **Wiki**, **Notepad**, **Reports**, and **AI setup**. Workbench saves the input as a Capture or registers it as a Task.
Active Tasks, recent completions and held work remain accessible from the board.
**Focus active work** gives current work more space.

![Full App Workbench with synthetic active, completed and held Tasks](images/accent-workbench.en.jpg)

*The pink logo dot and rose Save button accent the white workspace. Only active Task cards are charcoal with amber titles and status labels.*

See [Task-centered Workbench](conflict-gated-workflow.md) and
[Automatic Capture organization](capture-auto-distillation.md).

## 2. Refine inside the Task workspace

**Refine** places the saved work preview beside conversation and its evidence rail.
Task definition values remain editable in the preview; the duplicated definition
block has been removed. Review the goal, completion criteria, scope, constraints,
approach and assumptions before applying a preview to the Task.

![Task Refine tab with the work preview and expanded conversation rail](images/white-preview.en.jpg)

Type `@` to mention a saved document or section. Exact document versions and source
roles remain distinct. A sent message, discovered source or opened preview does not
apply a proposal. Saved preview edits and explicit Task adoption remain separate.

See [Reference-aware work previews](reference-aware-workbench.md).

## 3. Work in the four Task tabs

The tabs are **Work**, **Sessions**, **Refine** and **Review**. Work holds the
checklist and Work Log. Sessions holds saved work conversations and explicit Codex
runs. Refine holds the preview, definition editing and refinement chat. Review holds
completion and Knowledge review. A chat response does not complete or publish a Task.

![Task Work tab with a synthetic saved Work Log entry](images/white-task.en.jpg)

*The recorded Work Log describes a synthetic source/version check. A checked item
alone does not prove that work was performed or verified.*

The browser's file chooser follows the host system language; its label can remain
English in a Korean fixture. Product labels and authored fixture text use the stated locale.

See [Task work sessions](task-work-sessions.md) and
[Task lineage and Knowledge](lineage-knowledge-layer.md).

## 4. Ask AI while staying in your work

Open **AI chat** from the sidebar or **Wiki AI** from Task detail. The popup shares the full Wiki conversation, including attachments, drafts and responses in progress. Ask for a next action, attach evidence, or request a Work Log proposal. Review and explicitly save the entry; chat itself does not write the record.

![Task-context AI chat popup and reviewed work-log proposal](images/tour-lunch-popup.en.png)

See [Wiki chat and linked knowledge](wiki-chat.md).

## 5. Revise Knowledge before publication

After completion, Review shows a private Knowledge draft and a separate revision
conversation. Ask for a bounded correction; the request in the image is still unsent.
Private review notes are a separate record and do not send chat messages.

![Private Knowledge draft beside the expanded revision chat](images/white-knowledge.en.jpg)

Compare the returned proposal before applying it. Applying appends a private revision;
publication is a separate explicit action in Review.

![Knowledge revision proposal with its changed text and private apply action](images/white-knowledge-compare.en.jpg)

![New private Knowledge revision after applying the synthetic proposal](images/white-knowledge-applied.en.jpg)

*The applied draft remains private. These captures do not demonstrate native publication,
source indexing or a real model's ability to produce a valid correction.*

See [Evidence-bound Knowledge drafts](knowledge-distillation.md),
[Reviewed Knowledge archive](knowledge-archive.md) and
[Completion and Knowledge](completion-writeback-archive.md).

## 6. Ask Wiki AI and inspect its sources

**Wiki → AI chat** searches linked Vault notes and Task activity within the selected scopes. Click a citation to read the source and highlight connected notes in the graph. Save new facts as independent linked add-ons after review. Open the same conversation in the popup from another screen.

![Wiki AI chat with cited lunch ordering knowledge and source graph](images/tour-lunch-chat.en.png)

The two Wiki chat captures use current React UI with synthetic lunch examples in macOS WebKit (2026-12-30).

## 7. Open Vault notes, edit a memo, or draft a report

**Wiki → Folders** opens saved Markdown next to the folder tree. **Notepad** puts date-grouped notes on the left and editable tabs above the writing area. **Reports** keeps drafting and recent reports side by side when the window is wide enough.

![Vault folder tree beside the Markdown reader](images/accent-search.en.jpg)

![Notepad with date-grouped notes and an existing note open for editing](images/accent-notepad.en.jpg)

![Report setup beside the recent reports list](images/accent-reports.en.jpg)

## Historical evidence

Older screenshots and their [October audit](../testing/documentation-image-audit.md) remain dated records, not current UI. Conflict review's standalone component is not shown as a live Task tab.
