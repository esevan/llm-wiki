# Report writing

[한국어](report-writing.ko.md) · [Feature specification](../../specs/022-report-writing/spec.md)


The report reading view also renders Markdown, Mermaid and sanitized static SVG with the same enlargement/source controls as AI conversations and Knowledge. Editing and copying retain the underlying Markdown rather than replacing diagrams with rendered images. Invalid visuals leave the report prose readable.

## Create a draft

Open **Reports**. Choose the recipient, language, tone, period, and Tasks. For each Task, select progress reporting or a decision request and optionally add emphasis. **Adjust layout** adds or reorders the contents, summary, takeaways, TL;DR, or a custom section without introducing new facts. Saved tone templates stay on this device.

**Generate and save to Wiki** creates one unsent Markdown draft in `Reports/Drafts/`. New files use a YYMMDD prefix and the generated title, with a number for duplicates. Existing reports keep their paths. Setting the recipient neither sends the report nor changes Vault permissions.

## How evidence is used

- Work Logs, saved completion reports, and eligible final reports from successful Runs supply context. For a completed Task, the latest completion is included even if outside the selected dates. Older facts carry their source dates; when there is no recorded change in the period, the report says so and gives the last prior activity date if available.
- Records of at least 1 MB are sent in chunks to the configured AI provider to select exact excerpts. The app verifies each excerpt against the source. Source files stay unchanged; incomplete compression is flagged for review.
- The app drafts and checks one Task at a time, then adds sections from verified claims and adjusts transitions without changing facts or order. Unsupported sections can be omitted while verified sections are saved. Review notes explain omissions or response failures and stay out of the saved or copied draft. No reportable sections means no file. Review AI wording before sharing.

## Reopen, retry, or edit

- **Recent reports** shows generation and save progress. Retry failed generation with its saved inputs, or retry only the save if the draft already exists.
- **Reuse settings** restores Tasks, their intent and emphasis, and layout with the other settings. Relative periods recalculate; custom dates require confirmation. Remove unavailable Tasks explicitly. Previous report text isn't used as input.
- **Edit sections** changes titles and bodies, with undo for deletions. **Preview AI cleanup** compares a proposal with the current edit; save your edits or apply the reviewed proposal. An external change is never overwritten. If the original is missing or changed, the last saved snapshot can be edited as a separate copy without AI cleanup.
- Reports are separate from Task Knowledge publication and search. HTTP and HTTPS links open in the system browser.

The application does not turn absent context into a report claim or a checklist action. It omits unsupported facts while preserving actual recorded failures and explicit open issues.


### Experimental disabled agents

Selecting `lean_report` in AI setup skips independent model verification and
the final presentation call. Native validation continues: no unverified claim
is promoted to confirmed status. The report may have no reportable content;
native factual activity lines can still appear when applicable. Review notes
show when configured stages were disabled. Default report generation is unchanged.

The report evidence collector includes the selected task revision's explicit
non-goals as a separate, bounded specification source, identified by its
revision and `non_goals` field. This preserves documented action restrictions
and approval boundaries even when long task detail is abbreviated. It does
not infer permissions from task status or change the report verification flow.

### Fast report generation

Fast batches task and additional sections with exact request-local quotation IDs
and restores the original quotations before native source, scope, date and numeric
checks. Invalid batch output uses the declared per-task fallback. A separate
AI semantic reviewer is not used; writer-grounded evidence and review notes
make this distinction explicit. Default retains independent evidence review.
