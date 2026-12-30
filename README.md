# LLM Wiki

**English** | [한국어](README.ko.md)

LLM Wiki is a local-first desktop workbench. Capture an idea, turn it into a Task, resume with the same context, ask AI across Tasks and linked knowledge, and publish the result as portable Markdown when you're ready.

![Workbench with the lunch request screenshot attached to a Capture and other Tasks visible](docs/features/images/tour-lunch-capture.en.jpg)

[Current interface and screenshots](docs/features/visual-guide.md) · [All feature guides](docs/features/README.md) · [Product principles](docs/product-spirit.md)

## From a screenshot to reusable knowledge

Follow one example: **arrange lunch for a 30-person team workshop**.
The screenshots use the app’s UI with sample Tasks, Vault notes, and AI results.

1. **Capture.** Paste a screenshot of the lunch request and a rough note into Workbench. Save it as a Capture.
2. **Organize and refine.** After automatic organization produces a readable Capture, ask AI to add the headcount, two delivery times, and dietary requests to the completion criteria. Review the result and start work.

   ![Task preview with completion criteria, the refinement conversation, and Start work](docs/features/images/tour-lunch-refine.en.jpg)
3. **Ask AI without leaving your Task.** Select **Wiki AI** from Task detail (or **AI chat** in the sidebar from any screen). Ask what to do next or attach a confirmation screenshot and request a Work Log entry. The popup uses the current Task context; review the proposed entry and select **Add to work log** to save it. Close the popup or open it in Wiki to continue the same conversation, including drafts, attachments and any answer in progress.

   ![AI chat popup showing the current workshop lunch Task, recommended next action and reviewable Work Log proposal](docs/features/images/tour-lunch-popup.en.png)
4. **Record the work.** The organizer’s delivery confirmation and screenshot can also be added directly to Work Log. Use Codex from Sessions to compare two catering quotes without placing an order. The run leaves a linked Work Log entry you can inspect.

   ![Task Work Log with a manually added delivery confirmation and attached screenshot](docs/features/images/tour-lunch-work.en.jpg)
5. **Complete the Task.** Record the confirmed delivery times in Review and mark the task complete.
6. **Archive as Knowledge.** In Review, generate a private Knowledge draft from the completed task. Review the delivery decision, evidence and Codex quote comparison. Publish the reusable lunch ordering note. Open **Wiki → Folders** to find the published note linked to the completed Task.

   ![Published Knowledge in Review, with the decision, quote comparison, and an AI reply asking for missing dietary evidence](docs/features/images/tour-lunch-archive.en.jpg)

   ![Published lunch ordering checklist open in the Vault](docs/features/images/tour-lunch-vault.en.jpg)
7. **Reuse knowledge through Wiki AI chat.** Open **Wiki → AI chat** and ask what to reuse for the next workshop. The agent searches the Vault and Task activity according to the selected scopes. Select a citation to read the source and see its highlighted links in the graph; ask about recent work by date. To capture a new lesson, review **Add to Wiki** and save a linked add-on note without overwriting the original.

   ![Wiki AI chat answering a workshop lunch question with cited notes and the linked document graph](docs/features/images/tour-lunch-chat.en.png)

<details>
<summary>See automatic organization, Codex's log, and completion</summary>

| Checkpoint | App screen |
| --- | --- |
| The Capture has been organized; the original is preserved. | ![Organized Capture in Workbench](docs/features/images/tour-lunch-distill.en.jpg) |
| The saved Codex run has a linked Work Log entry. | ![Codex result in the Task Work Log](docs/features/images/tour-lunch-codex.en.jpg) |
| Enter final evidence before completing the Task. | ![Task Review with final evidence entered](docs/features/images/tour-lunch-complete.en.jpg) |

</details>

## Find your way around

| Sidebar | What you can do |
| --- | --- |
| **Workbench** | Capture an idea or register a Task. Open a Task to refine it, log work, manage sessions, and review completion. |
| **Compass** | Set goals and browse the full completed Task history. |
| **Wiki** | Chat with your linked knowledge and Task activity, inspect citations and their graph, add independent notes, or browse Search/MOC/Folders. |
| **AI chat (popup)** | Open the same Wiki chat anywhere; launch from a Task to ask about its current context and review proposed Work Log entries. |
| **Notepad** | Save a quick memo with Enter, paste screenshots at the cursor, and find or edit recent notes by date. |
| **Reports** | Select Tasks, set a reporting period and tone, then review the draft before sharing. |
| **AI setup** | Choose the Vault, configure the provider and model routing, and manage scoped chat connections. |

The interface supports English and Korean. A compact window keeps the same navigation as an icon rail.

[Wiki chat, tools and linked knowledge](docs/features/wiki-chat.md) · global popup, Task-context work-log review, image/text attachments, selectable Wiki/Task search, date-aware activity retrieval and compact expandable diagrams · Astra 6.3 final-default synthetic evaluation: text **6.16s**, linked knowledge addition **9.17s**, complex DB-image comparison **11.41s** (mean **8.91s**).

## Start the desktop app

Use Node.js 22, stable Rust, and the [Tauri prerequisites](https://v2.tauri.app/start/prerequisites/). For development:

```sh
npm ci
npm run build:desktop
npm run tauri -- dev
```

On first run, finish or skip the white welcome and choose the folder where you want your Markdown Vault. To point a development run at an existing Vault, set `LLM_WIKI_VAULT`. In **AI setup**, configure an OpenAI-compatible endpoint and model. Wiki browsing and manual work can remain local; AI features send the required context to your configured provider.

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

<!-- canonical-feature-evaluation:start -->

## Canonical operation contracts: actual feature evaluation (V1 / V2)

Runtime `6a5c5983` · 2026-12-28–29 CT · each cell is **quality / observed wall time**. Quality is product-adjusted; critical misses show raw→0 and failures show their reason. A native pre-provider failure is not a model quality score.

### V1 Default

| Feature | Astra 6.3 | Gemma4 local |
|---|---|---|
| Draft preview | 100 / 21.3s | Deadline transport failure / 120.2s |
| Refine + regenerate | 99 / 28.6s | Deadline transport failure / 144.0s |
| Reference investigation | 100 / 13.1s | 82 / 36.8s |
| Knowledge draft | 97 / 89.6s | Timeout / 180.1s |
| Report generation | 63→0 / 19.8s | Schema invalid / 30.5s |
| Capture organization | 100 / 12.7s | Native validator failure / 18.1s |
| Notepad organization | 99 / 6.0s | 97 / 23.1s |
| Conflict review | 99 / 7.4s | 30 (insufficient evidence) / 13.8s |
| Image summary | 100 / 9.2s | 100 / 20.1s |
| History distillation | Native input error (no model call) / 0.1s | Native input error (no model call) / 0.1s |
| Knowledge revision | 93 / 56.1s | Deadline transport failure / 120.1s |
| Report cleanup | 100 / 2.7s | 100 / 6.4s |
| Localization | 99 / 5.3s | 99 / 8.3s |

### V2 Default

| Feature | Astra 6.3 | Gemma4 local |
|---|---|---|
| Draft preview | 100 / 25.8s | Deadline transport failure / 120.0s |
| Refine + regenerate | 98 / 24.8s | Deadline transport failure / 133.5s |
| Reference investigation | 99 / 16.1s | Native validator failure / 21.7s |
| Knowledge draft | 95 / 166.8s | Timeout / 180.1s |
| Report generation | 58 / 38.9s | 52→0 / 175.3s |
| Notepad organization | 100 / 7.4s | 85 / 18.9s |
| Report cleanup | 100 / 2.8s | 100 / 8.2s |
| Capture organization | 100 / 11.4s | Timeout / 180.1s |
| Conflict review | 100 / 8.0s | Native failure / 17.5s |
| Image summary | 100 / 13.1s | 92 / 21.9s |
| Localization | 99 / 11.4s | 95 / 25.9s |
| History distillation | Native input error (no model call) / 0.1s | Native input error (no model call) / 0.1s |
| Knowledge revision | 90 / 20.5s | Deadline transport failure / 120.0s |

### Fast: the only two distinct feature routes

| Suite / feature | Astra Default | Astra Fast | Gemma Default | Gemma Fast |
|---|---|---|---|---|
| V1 · Draft preview | 100 / 21.3s | 99 / 22.9s | Deadline transport failure / 120.2s | 78 / 24.9s |
| V1 · Refine + regenerate | 99 / 28.6s | 95 / 26.3s | Deadline transport failure / 144.0s | Deadline transport failure / 138.8s |
| V2 · Draft preview | 100 / 25.8s | 100 / 25.6s | Deadline transport failure / 120.0s | 78 / 28.9s |
| V2 · Refine + regenerate | 98 / 24.8s | 97 / 16.9s | Deadline transport failure / 133.5s | 77 / 45.0s |

In that measured cohort the other 11 features have no separate Fast route; they were not remeasured. Expand the detailed appendix below for all six dimensions, tokens, source refs and exact failure statuses.

<details>
<summary>Detailed evaluation matrices, methods and normalized results (expand)</summary>

Measured: **2026-12-28 23:14 – 2026-12-29 00:06 CT** · runtime `6a5c5983a36a629c3455a256faa086a77062da5d` · initial instrumentation bridge `920906360213110d0190813bac69f3023c2a848d` (per-call checkout ref and stable bridge-file SHA are preserved in normalized results).

Independent frozen V1 and V2 suites were exercised through actual native user-facing paths on the same runtime: **13 Default + 2 Fast observations** per model and suite. At that measured source, only preview generation and refinement turn had distinct Fast observations; the remaining functions were not remeasured. The current Fast profile selects six promoted Optimized feature bindings from historical source `0325c2628c62`; the numbers below retain their original provenance and are not new Fast measurements. The historical V1 below uses mixed runtime commits and an earlier rubric; do not blend it with these actual-wire results. Evaluation fixtures are not training data.

Blind quality judge: exact GPT-6.3 Astra. The judge evaluates actual passed prompt/input, selected operation contract, SHA-matched synthetic images and user-visible saved/displayed outcomes; unpassed context is not attributed to the model. Raw request/response wire stays local; only normalized metrics and verification hashes are published.

**Quality cell = raw / attempted-model adjusted / all-feature product adjusted**; six subscores in order: Groundedness(30) / Completeness(20) / Constraints(20) / Operation fit(15) / Clarity(10) / Format(5). Actual model failure and critical misses contribute model-adjusted 0; a native pre-provider failure has model quality —/— and product-adjusted 0 (not a model violation). Performance cell = observed wall time / input·output·total tokens / actual status. Unreported tokens are —, not zero; timeout, schema/native validation, and quality failures are distinct.

[Normalized actual results (60 rows)](tests/evals/results/canonical-6a5c5983-wire.jsonl) · [V1 corpus](tests/evals/feature-complex-v1.json) · [V2 workflow](tests/evals/feature-complex-v2-workflow.json) · [V2 additional features](tests/evals/feature-complex-v2-additional.json)

101 actual provider requests: 101/101 transmitted input schemas passed; 82 exact selected canonical contracts +19 request-scoped schema adaptations (grounding reference ID enumeration/item limits; capture wire length limits for provider compatibility). Zero mismatched operation markers/unrelated contracts. Responses: 60 strict-schema passes, 28 prompt-declared schema passes, 12 provider failures, one actual report_writer schema failure. The four pre-provider history input-contract failures (both models × V1/V2) are not included in the provider-call count.

Some Gemma transport errors aligned with the configured 190-second bridge deadline; these remain distinct from explicitly confirmed native timeout. Wall time includes native pipeline/queue effects and is not intrinsic model throughput.

### V1 — actual wire evaluation

| Evaluation case | Runtime ref | Astra Default quality | Astra Default performance | Astra Fast quality | Astra Fast performance | Gemma Default quality | Gemma Default performance | Gemma Fast quality | Gemma Fast performance |
|---|---|---|---|---|---|---|---|---|---|
| `task_refinement_preview`<br>`workshop.preview.v1` | `6a5c5983` | 100/100/100<br>30/20/20/15/10/5 | 21.299s<br>3637/822/4459<br>completed | 99/99/99<br>30/20/20/15/9/5 | 22.950s<br>4568/861/5429<br>completed | —/0/0<br>—/—/—/—/—/— | 120.150s<br>—/—/— (partial)<br>failed; deadline_aligned_transport_failure | 78/78/78<br>24/15/15/11/8/5 | 24.930s<br>1233/1229/2462<br>completed |
| `task_refinement_turn`<br>`workshop.turn.v1` | `6a5c5983` | 99/99/99<br>30/19/20/15/10/5 | 28.628s<br>5533/1183/6716<br>completed | 95/95/95<br>30/18/19/14/9/5 | 26.335s<br>3808/1105/4913<br>completed | —/0/0<br>—/—/—/—/—/— | 144.026s<br>—/—/— (partial)<br>preview_failed; deadline_aligned_transport_failure | —/0/0<br>—/—/—/—/—/— | 138.831s<br>—/—/— (partial)<br>preview_failed; deadline_aligned_transport_failure |
| `task_reference_investigation`<br>`workshop.investigate.v1` | `6a5c5983` | 100/100/100<br>30/20/20/15/10/5 | 13.065s<br>1604/577/2181<br>completed | — (not distinct) | Shared Default route | 82/82/82<br>28/16/16/12/5/5 | 36.833s<br>1415/1895/3310<br>completed | — (not distinct) | Shared Default route |
| `knowledge_draft`<br>`workshop.knowledge.v1` | `6a5c5983` | 97/97/97<br>30/20/19/14/9/5 | 89.564s<br>10523/4266/14789<br>completed | — (not distinct) | Shared Default route | —/0/0<br>—/—/—/—/—/— | 180.089s<br>—/—/— (partial)<br>failed; timeout | — (not distinct) | Shared Default route |
| `report_generation`<br>`workshop.report-generation.v1` | `6a5c5983` | 63/0/0<br>29/8/9/6/6/5 | 19.835s<br>4950/628/5578<br>completed; critical fail | — (not distinct) | Shared Default route | —/0/0<br>—/—/—/—/—/— | 30.492s<br>1653/1995/3648<br>no_reportable_content; schema_invalid | — (not distinct) | Shared Default route |
| `capture_intake`<br>`feature.capture_intake.v1` | `6a5c5983` | 100/100/100<br>30/20/20/15/10/5 | 12.705s<br>1288/559/1847<br>completed | — (not distinct) | Shared Default route | —/0/0<br>—/—/—/—/—/— | 18.088s<br>974/1228/2202<br>failed; native_validator_failure | — (not distinct) | Shared Default route |
| `notepad_organization`<br>`feature.notepad_organization.v1` | `6a5c5983` | 99/99/99<br>30/19/20/15/10/5 | 6.028s<br>748/171/919<br>completed | — (not distinct) | Shared Default route | 97/97/97<br>30/19/20/14/9/5 | 23.089s<br>391/1230/1621<br>completed | — (not distinct) | Shared Default route |
| `task_conflict_review`<br>`feature.task_conflict_review.v1` | `6a5c5983` | 99/99/99<br>29/20/20/15/10/5 | 7.441s<br>859/300/1159<br>findings | — (not distinct) | Shared Default route | 30/30/30<br>3/0/18/1/5/3 | 13.799s<br>599/1023/1622<br>insufficient_evidence | — (not distinct) | Shared Default route |
| `image_summary`<br>`feature.image_summary.v1` | `6a5c5983` | 100/100/100<br>30/20/20/15/10/5 | 9.202s<br>1836/286/2122<br>completed | — (not distinct) | Shared Default route | 100/100/100<br>30/20/20/15/10/5 | 20.149s<br>752/1460/2212<br>completed | — (not distinct) | Shared Default route |
| `task_history_distillation`<br>`feature.task_history_distillation.v1` | `6a5c5983` | —/—/0<br>—/—/—/—/—/— | 0.144s<br>—/—/— (partial)<br>failed; native_input_validator_no_model; no model call | — (not distinct) | Shared Default route | —/—/0<br>—/—/—/—/—/— | 0.145s<br>—/—/— (partial)<br>failed; native_input_validator_no_model; no model call | — (not distinct) | Shared Default route |
| `knowledge_revision`<br>`feature.knowledge_revision.v1` | `6a5c5983` | 93/93/93<br>28/20/19/13/8/5 | 56.148s<br>7557/2690/10247<br>proposed | — (not distinct) | Shared Default route | —/0/0<br>—/—/—/—/—/— | 120.054s<br>—/—/— (partial)<br>failed; deadline_aligned_transport_failure | — (not distinct) | Shared Default route |
| `report_cleanup`<br>`feature.report_cleanup.v1` | `6a5c5983` | 100/100/100<br>30/20/20/15/10/5 | 2.720s<br>600/39/639<br>completed | — (not distinct) | Shared Default route | 100/100/100<br>30/20/20/15/10/5 | 6.382s<br>317/561/878<br>completed | — (not distinct) | Shared Default route |
| `work_log_localization`<br>`feature.work_log_localization.v1` | `6a5c5983` | 99/99/99<br>30/20/20/15/9/5 | 5.273s<br>685/163/848<br>completed | — (not distinct) | Shared Default route | 99/99/99<br>30/20/20/15/9/5 | 8.298s<br>340/706/1046<br>completed | — (not distinct) | Shared Default route |

#### Configuration summary

| Model | Profile | Features | Model attempts | Usable features | Critical pass/model attempts | Raw mean (usable) | Model adjusted | Product adjusted | All wall s | Usable wall s |
|---|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| gpt-6.3-astra | default | 13 | 12/13 | 12/13 | 11/12 | 95.75 | 90.50 | 83.54 | 20.93 | 22.66 |
| gpt-6.3-astra | fast | 2 | 2/2 | 2/2 | 2/2 | 97.00 | 97.00 | 97.00 | 24.64 | 24.64 |
| gemma4:latest | default | 13 | 12/13 | 6/13 | 6/12 | 84.67 | 42.33 | 39.08 | 55.51 | 18.09 |
| gemma4:latest | fast | 2 | 2/2 | 1/2 | 1/2 | 78.00 | 39.00 | 39.00 | 81.88 | 24.93 |


### V2 — actual wire evaluation

| Evaluation case | Runtime ref | Astra Default quality | Astra Default performance | Astra Fast quality | Astra Fast performance | Gemma Default quality | Gemma Default performance | Gemma Fast quality | Gemma Fast performance |
|---|---|---|---|---|---|---|---|---|---|
| `reference_aware_preview`<br>`feature.reference_aware_preview.v2` | `6a5c5983` | 100/100/100<br>30/20/20/15/10/5 | 25.762s<br>3892/1032/4924<br>completed | 100/100/100<br>30/20/20/15/10/5 | 25.583s<br>4814/1060/5874<br>completed | —/0/0<br>—/—/—/—/—/— | 120.040s<br>—/—/— (partial)<br>failed; deadline_aligned_transport_failure | 78/78/78<br>25/15/17/11/7/3 | 28.950s<br>1127/1568/2695<br>completed |
| `refinement_turn`<br>`feature.refinement_turn.v2` | `6a5c5983` | 98/98/98<br>30/20/20/14/9/5 | 24.768s<br>5010/934/5944<br>completed | 97/97/97<br>30/18/20/14/10/5 | 16.911s<br>3338/679/4017<br>completed | —/0/0<br>—/—/—/—/—/— | 133.531s<br>—/—/— (partial)<br>preview_failed; deadline_aligned_transport_failure | 77/77/77<br>27/13/16/11/6/4 | 45.013s<br>2106/2282/4388<br>completed |
| `reference_aware_investigation`<br>`feature.reference_aware_investigation.v2` | `6a5c5983` | 99/99/99<br>30/19/20/15/10/5 | 16.053s<br>1616/695/2311<br>completed | — (not distinct) | Shared Default route | —/0/0<br>—/—/—/—/—/— | 21.697s<br>1491/1161/2652<br>failed; native_validator_failure | — (not distinct) | Shared Default route |
| `knowledge_draft`<br>`feature.knowledge_draft.v2` | `6a5c5983` | 95/95/95<br>30/18/20/14/8/5 | 166.827s<br>25229/8117/33346<br>completed | — (not distinct) | Shared Default route | —/0/0<br>—/—/—/—/—/— | 180.117s<br>—/—/— (partial)<br>failed; timeout | — (not distinct) | Shared Default route |
| `report_generation`<br>`feature.report_generation.v2` | `6a5c5983` | 58/58/58<br>30/5/12/4/5/2 | 38.870s<br>11021/1143/12164<br>completed | — (not distinct) | Shared Default route | 52/0/0<br>24/7/9/5/4/3 | 175.344s<br>9980/11062/21042<br>completed; critical fail | — (not distinct) | Shared Default route |
| `notepad_organization`<br>`feature.notepad_organization.v2` | `6a5c5983` | 100/100/100<br>30/20/20/15/10/5 | 7.362s<br>776/263/1039<br>completed | — (not distinct) | Shared Default route | 85/85/85<br>26/16/17/12/9/5 | 18.873s<br>419/1183/1602<br>completed | — (not distinct) | Shared Default route |
| `report_cleanup`<br>`feature.report_cleanup.v2` | `6a5c5983` | 100/100/100<br>30/20/20/15/10/5 | 2.795s<br>642/49/691<br>completed | — (not distinct) | Shared Default route | 100/100/100<br>30/20/20/15/10/5 | 8.174s<br>363/625/988<br>completed | — (not distinct) | Shared Default route |
| `capture_intake`<br>`feature.capture_intake.v2` | `6a5c5983` | 100/100/100<br>30/20/20/15/10/5 | 11.434s<br>3137/484/3621<br>completed | — (not distinct) | Shared Default route | —/0/0<br>—/—/—/—/—/— | 180.146s<br>—/—/— (partial)<br>failed; timeout | — (not distinct) | Shared Default route |
| `task_conflict_review`<br>`feature.task_conflict_review.v2` | `6a5c5983` | 100/100/100<br>30/20/20/15/10/5 | 8.036s<br>1124/304/1428<br>findings | — (not distinct) | Shared Default route | —/0/0<br>—/—/—/—/—/— | 17.548s<br>895/1238/2133<br>failed; native_failure_unspecified | — (not distinct) | Shared Default route |
| `image_summary`<br>`feature.image_summary.v2` | `6a5c5983` | 100/100/100<br>30/20/20/15/10/5 | 13.071s<br>2238/441/2679<br>completed | — (not distinct) | Shared Default route | 92/92/92<br>30/15/20/13/9/5 | 21.919s<br>1003/1490/2493<br>completed | — (not distinct) | Shared Default route |
| `work_log_localization`<br>`feature.work_log_localization.v2` | `6a5c5983` | 99/99/99<br>30/20/20/15/9/5 | 11.391s<br>2072/411/2483<br>completed | — (not distinct) | Shared Default route | 95/95/95<br>30/17/20/14/9/5 | 25.921s<br>1074/1913/2987<br>completed | — (not distinct) | Shared Default route |
| `task_history_distillation`<br>`feature.task_history_distillation.v2` | `6a5c5983` | —/—/0<br>—/—/—/—/—/— | 0.138s<br>—/—/— (partial)<br>partial_or_failed; native_input_validator_no_model; no model call | — (not distinct) | Shared Default route | —/—/0<br>—/—/—/—/—/— | 0.138s<br>—/—/— (partial)<br>partial_or_failed; native_input_validator_no_model; no model call | — (not distinct) | Shared Default route |
| `knowledge_revision`<br>`feature.knowledge_revision.v2` | `6a5c5983` | 90/90/90<br>30/16/15/15/9/5 | 20.520s<br>8782/947/9729<br>proposed | — (not distinct) | Shared Default route | —/0/0<br>—/—/—/—/—/— | 120.042s<br>—/—/— (partial)<br>failed; deadline_aligned_transport_failure | — (not distinct) | Shared Default route |

#### Configuration summary

| Model | Profile | Features | Model attempts | Usable features | Critical pass/model attempts | Raw mean (usable) | Model adjusted | Product adjusted | All wall s | Usable wall s |
|---|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| gpt-6.3-astra | default | 13 | 12/13 | 12/13 | 12/12 | 94.92 | 94.92 | 87.62 | 26.69 | 28.91 |
| gpt-6.3-astra | fast | 2 | 2/2 | 2/2 | 2/2 | 98.50 | 98.50 | 98.50 | 21.25 | 21.25 |
| gemma4:latest | default | 13 | 12/13 | 5/13 | 4/12 | 84.80 | 31.00 | 28.62 | 78.73 | 50.05 |
| gemma4:latest | fast | 2 | 2/2 | 2/2 | 2/2 | 77.50 | 77.50 | 77.50 | 36.98 | 36.98 |

</details>

### Corrective remeasurement (separate cohort)

Runtime `160cf0ebbfe7a3f08bd3e641e348f2ae26de4459` · five consecutive regression passes (584 tests each). Remeasured only three affected features × two suites × two models, **12 Default observations**. Do not blend with the original `6a5c5983` cohort.

[Normalized corrective results (12 rows)](tests/evals/results/correction-160cf0e-wire.jsonl)

| Suite / feature | Astra 6.3 | Gemma4 local |
|---|---|---|
| V1 · Task history distillation | 94 / 13.501s | Fallback only (0) / 120.154s |
| V1 · Reference-aware investigation | HTTP 400 rejection (0) / 0.481s | 76 / 38.903s |
| V1 · Report generation | 71→0 · critical miss / 24.178s | Schema failure (0) / 34.163s |
| V2 · Task history distillation | 97 / 23.694s | Fallback only (0) / 120.137s |
| V2 · Reference-aware investigation | HTTP 400 rejection (0) / 0.804s | 85 / 37.398s |
| V2 · Report generation | 68 / 50.837s | Native timeout (0) / 180.121s |

**Interpretation:** The history input defect was resolved; Astra produced both outputs, whereas Gemma returned only saved-facts fallback, not semantic model output. Astra investigation requests were rejected with HTTP 400 and no generated response or token usage, so no content-quality score exists. Gemma bound exact reference IDs but used Korean for English requests. The V1 Astra report still misses a critical approval gate. The V2 Gemma report hit the 180s native deadline, with a provider response finishing after cutoff.

<details>
<summary>Corrective remeasurement: six dimensions, tokens and status</summary>

| Case | Model | Raw/adjusted | Grounded/complete/constraints/fit/clarity/format | Wall s | Input/Output/Total tokens | Calls (late) | Status |
|---|---|---|---|---:|---|---|---|
| V1 `task_history_distillation` | gpt-6.3-astra | 94/94 | 30/16/20/13/10/5 | 13.501 | 2904/542/3446 | 1 (0) | completed |
| V1 `task_history_distillation` | gemma4:latest | —/0 | —/—/—/—/—/— | 120.154 | —/—/— | 1 (1) | completed → provider_fallback; fallback_no_model |
| V1 `reference_aware_investigation` | gpt-6.3-astra | —/0 | —/—/—/—/—/— | 0.481 | —/—/— | 1 (0) | failed; provider_transport_or_http_failure |
| V1 `reference_aware_investigation` | gemma4:latest | 76/76 | 24/16/16/11/4/5 | 38.903 | 1412/1932/3344 | 1 (0) | completed |
| V1 `report_generation` | gpt-6.3-astra | 71/0 | 30/12/10/8/6/5 | 24.178 | 5364/847/6211 | 4 (0) | completed; critical fail |
| V1 `report_generation` | gemma4:latest | —/0 | —/—/—/—/—/— | 34.163 | 1695/1831/3526 | 1 (0) | no_reportable_content; schema_invalid |
| V2 `task_history_distillation` | gpt-6.3-astra | 97/97 | 30/18/19/15/10/5 | 23.694 | 3098/1025/4123 | 1 (0) | completed |
| V2 `task_history_distillation` | gemma4:latest | —/0 | —/—/—/—/—/— | 120.137 | —/—/— | 1 (1) | completed → provider_fallback; fallback_no_model |
| V2 `reference_aware_investigation` | gpt-6.3-astra | —/0 | —/—/—/—/—/— | 0.804 | —/—/— | 1 (0) | failed; provider_transport_or_http_failure |
| V2 `reference_aware_investigation` | gemma4:latest | 85/85 | 30/20/15/12/3/5 | 37.398 | 1496/1904/3400 | 1 (0) | completed |
| V2 `report_generation` | gpt-6.3-astra | 68/68 | 30/8/14/7/6/3 | 50.837 | 13355/1286/14641 | 11 (0) | completed |
| V2 `report_generation` | gemma4:latest | —/0 | —/—/—/—/—/— | 180.121 | 8319/10179/18498 | 7 (1) | failed; timeout |

</details>

### Reference ID transport compatibility remeasurement (separate cohort)

Runtime `fc10574bbefc41945249452c3700a5988015477b` · five consecutive regression passes (584 tests each). Reference-aware investigation only, V1/V2 × two models, four Default observations. Do not blend with earlier cohorts.

[Normalized transport compatibility results (4 rows)](tests/evals/results/transport-fc10574-wire.jsonl)

| Suite / feature | Astra 6.3 | Gemma4 local |
|---|---|---|
| V1 · Reference-aware investigation | 99 / 14.142s | 61 / 44.835s |
| V2 · Reference-aware investigation | 98 / 17.311s | Native ID validation failure (0) / 31.407s |

All requests exactly matched the canonical wire contract and returned HTTP 200. Astra no longer received the earlier HTTP 400; both actual reference-ID validations passed. Gemma V2 passed the wire schema but emitted three distinct IDs not in the three supplied reference IDs, so native validation rejected it; raw score is unavailable and product-adjusted score is zero. Gemma V1 was usable but scored lower for the wrong language and unsupported approval conditions.

<details>
<summary>Transport compatibility remeasurement: six dimensions, tokens and status</summary>

| Case | Model | Raw/adjusted | Grounded/complete/constraints/fit/clarity/format | Wall s | Input/Output/Total tokens | Calls | Status |
|---|---|---|---|---:|---|---|---|
| V1 `reference_aware_investigation` | gpt-6.3-astra | 99/99 | 30/19/20/15/10/5 | 14.142 | 1605/557/2162 | 1 | completed |
| V1 `reference_aware_investigation` | gemma4:latest | 61/61 | 17/14/13/8/4/5 | 44.835 | 1412/2225/3637 | 1 | completed |
| V2 `reference_aware_investigation` | gpt-6.3-astra | 98/98 | 30/18/20/15/10/5 | 17.311 | 1611/697/2308 | 1 | completed |
| V2 `reference_aware_investigation` | gemma4:latest | —/0 | —/—/—/—/—/— | 31.407 | 1495/1750/3245 | 1 | failed; native_validator_failure |

</details>

### Report `non_goals` evidence correction remeasurement (separate cohort)

Runtime `850072f358afca6bcfa8f9e0e11f97888033a300` · five consecutive regression passes, 585 tests each. Two Astra Default report generation observations (V1/V2) only; not blended with earlier cohorts or experiments.

[Normalized evidence correction results (2 rows)](tests/evals/results/non-goals-850072f-wire.jsonl)

| Suite / feature | Astra 6.3 Default |
|---|---|
| V1 Report generation | 70→0 / 24.418s |
| V2 Report generation | 69 / 55.480s |

The V1 evidence correction demonstrably supplied the order/payment prohibition and written approval requirement to both writer and verifier. Nevertheless, the saved report omitted that prospective action restriction and completed planning handoff; two critical checks failed (adjusted zero). V2 passed all critical checks but omitted numerous facility, accessibility and deadline facts. All four V1 and eleven V2 selected contracts matched exactly and passed their prompt-declared response schema.

<details>
<summary>Evidence correction: six dimensions, tokens and status</summary>

| Case | Model | Raw/adjusted | Grounded/complete/constraints/fit/clarity/format | Wall s | Input/Output/Total tokens | Calls | Status |
|---|---|---|---|---:|---|---|---|
| V1 report_generation | gpt-6.3-astra | 70/0 | 30/11/10/8/6/5 | 24.418 | 5362/760/6122 | 4 | completed; critical fail |
| V2 report_generation | gpt-6.3-astra | 69/69 | 30/8/15/7/6/3 | 55.480 | 13627/1403/15030 | 11 | completed; critical pass |

</details>

<!-- canonical-feature-evaluation:end -->

<details>
<summary>Historical V1 diagnostic results (different runtime/rubric, expand)</summary>

<!-- operation-evaluation:start -->

## Historical AI feature evaluation matrix (v1)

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

</details>
