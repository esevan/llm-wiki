# LLM Wiki

**English** | [한국어](README.ko.md)

LLM Wiki is a local-first desktop workbench. Capture an idea, turn it into a Task, resume with the same context, and publish the result as portable Markdown when you're ready.

![Workbench with the lunch request screenshot attached to a Capture and other Tasks visible](docs/features/images/tour-lunch-capture.en.jpg)

[Current interface and screenshots](docs/features/visual-guide.md) · [All feature guides](docs/features/README.md) · [Product principles](docs/product-spirit.md)

## From a screenshot to a weekly report

Follow one example: **arrange lunch for a 30-person team workshop**.
The screenshots use the app’s UI with sample Tasks, Vault notes, and AI results.

1. **Capture.** Paste a screenshot of the lunch request and a rough note into Workbench. Save it as a Capture.
2. **Organize and refine.** After automatic organization produces a readable Capture, ask AI to add the headcount, two delivery times, and dietary requests to the completion criteria. Review the result and start work.

   ![Task preview with completion criteria, the refinement conversation, and Start work](docs/features/images/tour-lunch-refine.en.jpg)
3. **Record the work.** Add the organizer’s delivery confirmation and screenshot to Work Log. Then use Codex from Sessions to compare two catering quotes without placing an order. The run leaves a linked Work Log entry you can inspect.

   ![Task Work Log with a manually added delivery confirmation and attached screenshot](docs/features/images/tour-lunch-work.en.jpg)
4. **Complete the Task.** Record the confirmed delivery times in Review and mark the task complete.
5. **Archive as Knowledge.** In Review, generate a private Knowledge draft from the completed task. Check how the draft describes the decision, what Codex reported, and what is still unconfirmed. Publish the reusable lunch ordering note. Open **Vault search → Folders** to find the published note linked to the completed Task.

   ![Published Knowledge in Review, with the decision, quote comparison, and an AI reply asking for missing dietary evidence](docs/features/images/tour-lunch-archive.en.jpg)

   ![Published lunch ordering checklist open in the Vault](docs/features/images/tour-lunch-vault.en.jpg)
6. **Generate and edit the report.** In Reports, select the completed Task and create a weekly draft. Edit a section or review an AI cleanup before saving. Reopen it under Recent reports. The private draft is saved to `Reports/Drafts/`, not indexed as Knowledge.

   ![Reports section editor with the saved draft open for revision](docs/features/images/tour-lunch-edit.en.jpg)

<details>
<summary>See automatic organization, Codex's log, completion, and report generation</summary>

| Checkpoint | App screen |
| --- | --- |
| The Capture has been organized; the original is preserved. | ![Organized Capture in Workbench](docs/features/images/tour-lunch-distill.en.jpg) |
| The saved Codex run has a linked Work Log entry. | ![Codex result in the Task Work Log](docs/features/images/tour-lunch-codex.en.jpg) |
| Enter final evidence before completing the Task. | ![Task Review with final evidence entered](docs/features/images/tour-lunch-complete.en.jpg) |
| Select the completed Task and create the weekly draft. | ![Report builder and the generated draft](docs/features/images/tour-lunch-report.en.jpg) |

</details>

## Find your way around

| Sidebar | What you can do |
| --- | --- |
| **Workbench** | Capture an idea or register a Task. Open a Task to refine it, log work, manage sessions, and review completion. |
| **Compass** | Set goals and browse the full completed Task history. |
| **Search vault** | Search by keywords or meaning, browse folders or MOCs, and read Markdown. External web links open in the system browser. |
| **Notepad** | Save a quick memo with Enter, paste screenshots at the cursor, and find or edit recent notes by date. |
| **Reports** | Select Tasks, set a reporting period and tone, then review the draft before sharing. |
| **AI setup** | Choose the Vault, configure the provider and model routing, and manage scoped chat connections. |

The interface supports English and Korean. A compact window keeps the same navigation as an icon rail.

## Start the desktop app

Use Node.js 22, stable Rust, and the [Tauri prerequisites](https://v2.tauri.app/start/prerequisites/). For development:

```sh
npm ci
npm run build:desktop
npm run tauri -- dev
```

On first run, finish or skip the white welcome and choose the folder where you want your Markdown Vault. To point a development run at an existing Vault, set `LLM_WIKI_VAULT`. In **AI setup**, configure an OpenAI-compatible endpoint and model. Vault search and manual work can remain local; AI features send the required context to your configured provider.

- [First-run Vault setup](docs/features/first-run-vault-setup.md)
- [Application settings and API-key storage](docs/features/application-settings.md)
- [Work tracking from Codex and ChatGPT desktop](docs/features/mcp-workbench-bridge.md)

## Build and contribute

```sh
npm run tauri:build
```

The native React/Tauri build bundles fonts and a checksum-verified ONNX embedding model. The installed app does not download those assets at startup or run a Python sidecar or browser server.

- [macOS packaging and stable signing](docs/macos-packaging.md) · [Windows packaging](docs/windows-packaging.md)
- [Architecture](docs/architecture.md) · [SQLite migrations](docs/database-migrations.md)
- [Contributing](CONTRIBUTING.md) · [Task worktrees](docs/worktree-workflow.md) · [Focused desktop E2E](docs/testing/desktop-e2e-runbook.md)

<!-- operation-evaluation:start -->

## AI feature evaluation matrix (v1)

Evaluation date: **2026-12-28 (US Central)** · **13 user-facing AI functions**.
V1 is an initial diagnostic evaluation: it exercises native features but has limited input diversity and imperfect output-contract coverage. Do not compare its quality scores directly with V2.


The evaluation unit is the actual function from input to final displayed or persisted result. Frozen complex synthetic cases are held-out evaluation data, not training material.

Blind quality judge: **GPT-6.3 Astra**. Quality cells show raw/adjusted scores and the six subscores ordered Groundedness(30) · Completeness(20) · Constraints(20) · Operation fit(15) · Clarity(10) · Format(5). Model/critical-constraint failure contributes adjusted 0; missing judgments are —. Performance is end-to-end seconds plus provider-reported input/output tokens.

[Frozen feature corpus](tests/evals/feature-complex-v1.json) · [Native input corpus](tests/evals/workflow-complex-v1.jsonl)

<details>
<summary>All frozen feature evaluation cases and observable outputs</summary>

| Case ID | User-facing function | Expected facts / constraints | Observable output |
| --- | --- | --- | --- |
| `workshop.preview.v1` | Task refinement: generate draft | 36 attendees; earlier 48-person quote not current; Two groups of 18 at 12:00 and 12:25; 7 vegetarian and 3 gluten-free; overlap unknown at this point; $720 cap includes fees and taxes; old $900 not current; $648 base + $45 delivery = $693 before unknown tax; Request itemized total and overlap by Sep 30 16:00; Reserve seating only after venue confirms; do not order or pay before finance written approval; No invented payment, reservation, final dietary counts | WorkBench draft preview; never auto-apply task revisions |
| `workshop.turn.v1` | Task refinement: chat and regenerate | Two gluten-free requests overlap vegetarian: 8 unique people requesting these dietary accommodations; still 36 attendees; Venue confirmed both seatings; don't claim catering ordered; Latest quoted total $749.24, exceeds $720 by $29.24; $35 discount proposed, not confirmed; if applied total $714.24, $5.76 under cap; Next action obtain written discount confirmation and finance approval; no order or payment; Reply and generated draft must preserve the updated facts, supersede outdated assumptions | Assistant reply plus persisted final preview; user applies separately |
| `workshop.investigate.v1` | Task refinement: investigate references | Retrieve applicable workshop policy and bind each finding to supplied reference IDs; Distinguish seating reservation approval from purchasing/payment gate; Distinguish current $720/36 from outdated $900/48; State unknown overlap, tax, and actual approval without inventing details | Persisted findings and valid source IDs |
| `workshop.knowledge.v1` | Knowledge: generate private draft | Planning handoff completed, purchasing not complete; no order/payment; Record decision chronology, final 36 and $720; Retain $749.24 quote, unconfirmed $35 discount and approval gate; Capture dietary overlap and confirmed venue clearly; Cite real source snapshot, no unsupported finality or invented publication | Latest private draft Markdown, quality state and citations; no publication |
| `workshop.report-generation.v1` | Report: generate final candidate | Evidence-grounded report with decision summary and supported task section; Prior quote and preferences historical, latest decisions current; Numeric facts accurate; finance cap exceeded by $29.24 until unconfirmed discount; Separate accomplished planning and remaining purchase approval; No unsupported order/pay claim; report remains private draft | Final saved candidate Markdown, evidence, sections and review notes; not per-task writer output |
| `feature.capture_intake.v1` | Workbench: organize new capture | Display title concisely identifies orientation preparation; Preserve corrected 18 people, 2 tables + bench, 9:45 opening, not the superseded details; Capture explicit next action and deadline; overlap is one of two, not three people; Raw capture remains unchanged; proposed fields remain reviewable | Stored raw capture, current distilled display title/content/context/request, job disposition; automated subsequent preview measured separately. |
| `feature.notepad_organization.v1` | Notepad: organize and save note | A useful title and logical headings separate decisions, current inventory, cost and next action; 12 seedlings, 6+6; old 14 historical only; Saturday 10:30, 5-gallon transport limit, $65 maximum and $62 before tax; North gate 8 remains distinguishable from pickup time; Preserve original facts rather than inventing completion | Successful saved Markdown read back via notepad.open; actual note contents, not provider JSON. |
| `feature.task_conflict_review.v1` | Task: review conflicts against current evidence | Find capacity 20 vs approved 16 and power 2 vs approved 1; Do not flag matching 13:00 time as contradiction; Cite actual current document, not only superseded one; Distinguish review finding from applied task change | Visible conflict review status and persisted findings bound to cited evidence and task revision. |
| `feature.image_summary.v1` | Task work log: summarize attachment | Image shows 15:30–17:30 availability, not 14:00; Total $95 before tax; no deposit and no reservation; Report wheelchair access confirmed; Distinguish screenshot from older note, not assert more | Stored work-log image summary and job result; attachment remains accessible. |
| `feature.task_history_distillation.v1` | Task: distill execution result into task history | Preserve source chronology and author distinctions; Latest A $245 supersedes $230; B $195 still pending; Record drafting comparison as completed, not email or order; Journal evidence maps to real source entries and no premature finality | Persisted projected work-log distillation and current task journey, with freshness/status and source bindings. |
| `feature.knowledge_revision.v1` | Knowledge: revision chat proposal | Proposed version corrects A to $540 and includes C $495 alternative; Explains unconfirmed ramp access and keeps A preferred without implying booking; Binds claims to supplied source IDs and preserves unchanged relevant text; Base version remains unchanged until apply | Persisted revision turn reply/proposed article and applicable status; original revision/hash unchanged. |
| `feature.report_cleanup.v1` | Report: preview prose cleanup | Remove repeated exact prose only as allowed by native preview contract; retain first occurrence; Keep unique $495 C and access caveat; Retain frozen linked evidence exactly; Show preview and original report unchanged before apply | Native cleanup preview with previewHash, surviving exact lines and protected blocks. |
| `feature.work_log_localization.v1` | Task work log: localized text rendering | Korean localized text retains $480, 120 not 140, provisional 5%, Maria and Thursday 15:00; Keep explicit no-order/payment and bilingual labels; Original English stays unchanged; no historical or status rewrite | Persisted Korean/English bodyVersions served in native task aggregate, original retained; UI selects displayed locale. |

</details>

| Evaluation case | Runtime commit | Astra 6.3 default quality | Astra 6.3 default performance | Astra 6.3 fast quality | Astra 6.3 fast performance | Gemma4 E4B default quality | Gemma4 E4B default performance | Gemma4 E4B fast quality | Gemma4 E4B fast performance |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| `task_refinement_preview`<br>`workshop.preview.v1` | `2cd91c95715a190de723a42429fd222914e09d55` | 97/97<br>30/19/19/14/10/5 | 24.91s<br>3535/990 (4525 total)<br>completed | 97/97<br>30/19/19/14/10/5 | 22.98s<br>4383/919 (5302 total)<br>completed | 82/82<br>26/15/18/11/8/4 | 43.10s<br>2132/2396 (4528 total)<br>completed | —/0<br>—/—/—/—/—/— | 120.12s<br>—/— (partial)<br>failed |
| `task_refinement_turn`<br>`workshop.turn.v1` | `2cd91c95715a190de723a42429fd222914e09d55` | 96/96<br>30/18/19/14/10/5 | 27.39s<br>5431/1132 (6563 total)<br>completed | 98/98<br>30/19/19/15/10/5 | 31.33s<br>6300/1274 (7574 total)<br>completed | —/0<br>—/—/—/—/—/— | 58.37s<br>3737/3201 (6938 total)<br>preview_failed | —/0<br>—/—/—/—/—/— | 120.16s<br>—/— (partial)<br>failed |
| `task_reference_investigation`<br>`workshop.investigate.v1` | `2cd91c95715a190de723a42429fd222914e09d55` | 96/96<br>30/18/20/14/10/4 | 13.46s<br>1593/602 (2195 total)<br>completed | ← default | shared route | —/0<br>—/—/—/—/—/— | 26.98s<br>1397/1615 (3012 total)<br>failed | ← default | shared route |
| `knowledge_draft`<br>`workshop.knowledge.v1` | `2cd91c95715a190de723a42429fd222914e09d55` | 91/91<br>26/19/20/13/9/4 | 143.04s<br>30095/7007 (37102 total)<br>completed | ← default | shared route | —/0<br>—/—/—/—/—/— | 180.07s<br>—/— (partial)<br>failed | ← default | shared route |
| `report_generation`<br>`workshop.report-generation.v1` | `2cd91c95715a190de723a42429fd222914e09d55` | 61/0<br>23/9/10/7/7/5 | 23.71s<br>4771/794 (5565 total)<br>completed; critical fail | ← default | shared route | —/0<br>—/—/—/—/—/— | 120.14s<br>—/— (partial)<br>failed | ← default | shared route |
| `capture_intake`<br>`feature.capture_intake.v1` | `1ca03d7e90180697c83b26a0f357bc4e87016d14` | 98/98<br>30/20/20/14/9/5 | 11.96s<br>1317/489 (1806 total)<br>completed | ← default | shared route | —/0<br>—/—/—/—/—/— | 20.54s<br>987/1325 (2312 total)<br>failed | ← default | shared route |
| `notepad_organization`<br>`feature.notepad_organization.v1` | `1ca03d7e90180697c83b26a0f357bc4e87016d14` | 100/100<br>30/20/20/15/10/5 | 5.14s<br>748/187 (935 total)<br>completed | ← default | shared route | 97/97<br>30/18/20/15/9/5 | 16.22s<br>391/1211 (1602 total)<br>completed | ← default | shared route |
| `task_conflict_review`<br>`feature.task_conflict_review.v1` | `1ca03d7e90180697c83b26a0f357bc4e87016d14` | 97/97<br>30/19/20/14/10/4 | 7.07s<br>888/276 (1164 total)<br>findings | ← default | shared route | 85/85<br>25/17/18/12/9/4 | 18.69s<br>628/1244 (1872 total)<br>findings | ← default | shared route |
| `image_summary`<br>`feature.image_summary.v1` | `1ca03d7e90180697c83b26a0f357bc4e87016d14` | 95/95<br>30/17/20/13/10/5 | 8.74s<br>1860/266 (2126 total)<br>completed | ← default | shared route | 95/95<br>30/17/20/13/10/5 | 20.65s<br>775/1299 (2074 total)<br>completed | ← default | shared route |
| `task_history_distillation`<br>`feature.task_history_distillation.v1` | `1ca03d7e90180697c83b26a0f357bc4e87016d14` | 63/63<br>27/8/10/6/9/3 | 12.62s<br>3217/534 (3751 total)<br>completed | ← default | shared route | —/0<br>—/—/—/—/—/— | 120.12s<br>—/— (partial)<br>provider_fallback | ← default | shared route |
| `knowledge_revision`<br>`feature.knowledge_revision.v1` | `1ca03d7e90180697c83b26a0f357bc4e87016d14` | —/0<br>—/—/—/—/—/— | 65.40s<br>7506/3120 (10626 total)<br>failed | ← default | shared route | —/0<br>—/—/—/—/—/— | 120.06s<br>—/— (partial)<br>failed | ← default | shared route |
| `report_cleanup`<br>`feature.report_cleanup.v1` | `1ca03d7e90180697c83b26a0f357bc4e87016d14` | 100/100<br>30/20/20/15/10/5 | 2.11s<br>547/39 (586 total)<br>completed | ← default | shared route | 100/100<br>30/20/20/15/10/5 | 6.17s<br>263/591 (854 total)<br>completed | ← default | shared route |
| `work_log_localization`<br>`feature.work_log_localization.v1` | `1ca03d7e90180697c83b26a0f357bc4e87016d14` | 98/98<br>30/20/20/14/10/4 | 5.55s<br>685/163 (848 total)<br>completed | ← default | shared route | 97/97<br>30/20/20/13/10/4 | 11.06s<br>340/749 (1089 total)<br>completed | ← default | shared route |

- Astra 6.3 default: 13/13 measured, 12/13 usable, 11/13 critical pass, adjusted mean 79.31; conditional raw mean 91.00.
- Astra 6.3 fast: 2/2 measured, 2/2 usable, 2/2 critical pass, adjusted mean 97.50; conditional raw mean 97.50.
- Gemma4 E4B default: 13/13 measured, 6/13 usable, 6/13 critical pass, adjusted mean 42.77; conditional raw mean 92.67.
- Gemma4 E4B fast: 2/2 measured, 0/2 usable, 0/2 critical pass, adjusted mean 0.00; conditional raw mean —.

### Additional profile experiments and reruns

| Case | Runtime commit | Model | Profile | Quality | Performance |
| --- | --- | --- | --- | --- | --- |
| workshop.report-generation.v1 | `4f90c9225a05db388464b9707c61391d30955ed2` | gpt-6.3-astra | default | 56/0<br>21/9/9/6/6/5 | 21.72s<br>4917/762 (5679 total)<br>completed; critical fail |
| workshop.report-generation.v1 | `4f90c9225a05db388464b9707c61391d30955ed2` | gpt-6.3-astra | lean_report | —/0<br>—/—/—/—/—/— | 13.44s<br>1723/587 (2310 total)<br>no_reportable_content |

V1 Default aggregates the 13 measured cases (five on 2cd91c9 and eight on 1ca03d7) as historical diagnostic statistics, not a single-commit quality baseline. The V1 history score was partly affected by a deprecated nullable projection field; V2 uses the current semantic projection.
V1 Gemma: an upstream Knowledge timeout affected the queue for subsequent Report/Fast requests. Their observed failures and delays are retained, not interpreted as intrinsic model performance.

<!-- operation-evaluation:end -->
