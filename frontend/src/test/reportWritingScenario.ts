import { invoke } from "@tauri-apps/api/core";
import { reportClient } from "../services/reportClient";
import type { InteractionCoverage } from "./interactionCoverage";
import { taskInteractiveManifest } from "./interactionCoverageManifest";
import { waitFor, waitForAsync } from "./desktopWait";

const title = "Report acceptance task";
const quote = "We verified 12 migrations in the acceptance fixture.";
const forbidden = /99 rollbacks|unsupported_content_omitted|롤백 99건/;

type Harness = {
  coverage: InteractionCoverage;
  api<T>(path: string, method?: "GET" | "POST" | "PUT" | "DELETE", body?: Record<string, unknown>): Promise<T>;
  create(title: string): Promise<unknown>;
  task(title: string): Promise<{ id: string; taskRevision: number; state: string; workLog?: Array<{ body?: string }>; publication?: unknown }>;
  click(el: HTMLElement, label: string): void;
  prepareClick(el: HTMLElement, label: string): Promise<void>;
  enter(element: HTMLInputElement | HTMLTextAreaElement, value: string): void;
  step(message: string): Promise<void>;
};

function required<T extends HTMLElement>(control: string, within: ParentNode = document): T {
  const element = within.querySelector<T>(`[data-control="${control}"]`);
  if (!element) throw new Error(`Missing report control ${control}`);
  return element;
}

function observe(harness: Harness, element: HTMLElement) {
  const scope = element.closest(".report-view") ?? element.parentElement!;
  harness.coverage.observe(scope, "report-writing");
}
async function effect(harness: Harness, control: string, check: () => boolean) {
  await waitFor(check, `${control} effect`);
  harness.coverage.assertEffect(control, check);
}
async function click(harness: Harness, control: string, within: ParentNode = document, check?: () => boolean) {
  const element = required(control, within);
  await harness.prepareClick(element, control);
  observe(harness, element);
  harness.coverage.interact(control, () => harness.click(element, control));
  if (check) await effect(harness, control, check);
}
async function disclosure(harness: Harness, control: string, within: ParentNode = document) {
  const element = required<HTMLDetailsElement>(control, within);
  if (element.open) return;
  const summary = element.querySelector("summary")!;
  await harness.prepareClick(summary, control);
  observe(harness, element);
  harness.coverage.interact(control, () => harness.click(summary, control));
  await effect(harness, control, () => element.open);
}
async function choose(harness: Harness, control: string, value: string, check?: () => boolean) {
  const select = required<HTMLSelectElement>(control);
  observe(harness, select);
  harness.coverage.interact(control, () => {
    select.value = value;
    select.dispatchEvent(new Event("change", { bubbles: true }));
  });
  await effect(harness, control, check ?? (() => select.value === value));
}
async function enter(harness: Harness, control: string, value: string, within: ParentNode = document, check?: () => boolean) {
  const field = required<HTMLInputElement | HTMLTextAreaElement>(control, within);
  observe(harness, field);
  harness.coverage.interact(control, () => harness.enter(field, value));
  await effect(harness, control, check ?? (() => field.value === value));
}
const has = (control: string) => !!document.querySelector(`[data-control="${control}"]`);
const reader = () => document.querySelector<HTMLElement>(".report-reader")!;
const formRow = (name: string) => [...document.querySelectorAll<HTMLElement>(".report-task label")].find(el => el.textContent?.includes(name));
const selectTask = async (harness: Harness, name: string, expected: boolean) => {
  await waitFor(() => !!formRow(name), "rendered report task option");
  const row = formRow(name)!;
  if (required<HTMLInputElement>("report-task-choose", row).checked === expected) return;
  await click(harness, "report-task-choose", row, () => required<HTMLInputElement>("report-task-choose", row).checked === expected);
};
const period = (harness: Harness, mode: string) => click(harness, `report-toggle-${mode}`, document, () => required(`report-toggle-${mode}`).getAttribute("aria-pressed") === "true");
const setAddBlock = async (harness: Harness, type: string) => {
  const layout = required<HTMLDetailsElement>("report-layout");
  await waitFor(() => has("report-add-block"), "open layout React contents");
  const prior = layout.querySelectorAll("ol > li").length;
  return await choose(harness, "report-add-block", type, () => layout.querySelectorAll("ol > li").length === prior+1);
};

async function form(harness: Harness, locale: "en" | "ko") {
  if (!required<HTMLInputElement>("report-recipient").value) await enter(harness, "report-recipient", "Acceptance team");
  await choose(harness, "report-language", locale);
  await selectTask(harness, title, true);
  if (locale === "en") await enter(harness, "report-emphasis", "Carry this known emphasis forward");
  await disclosure(harness, "report-layout");
  await waitFor(() => has("report-add-block"), "open layout React contents");
  if (!has("report-block-options")) {
    await setAddBlock(harness, "summary");
    await setAddBlock(harness, "toc");
  }
  if (locale === "ko") {
    const tocRow = required("report-layout").querySelector<HTMLElement>("ol > li:last-child")!;
    await disclosure(harness, "report-block-options", tocRow);
    await enter(harness, "report-block-instruction", "번호 목록", tocRow);
  }
  await click(harness, "report-generate", document, () => !!reader());
}

function taskSnapshot(task: Awaited<ReturnType<Harness["task"]>>) {
  return JSON.stringify({ id: task.id, revision: task.taskRevision, state: task.state, workLog: task.workLog?.map(entry => entry.body), publication: task.publication });
}

export async function prepareReportWriting(harness: Harness, providerUrl: string): Promise<string> {
  await harness.api("/provider/config", "PUT", { base_url: providerUrl, model: "deterministic-report", api_key: "desktop-e2e-key" });
  for (let index = 0; index < 51; index++) {
    const name = `Fixture pagination ${String(index).padStart(2, "0")}`;
    const seeded = await harness.api<{ id: string; taskRevision: number }>("/tasks", "POST", { title: name, inputText: name });
    await harness.api(`/tasks/${encodeURIComponent(seeded.id)}/transitions`, "POST", { expectedTaskRevision: seeded.taskRevision, to: "in_progress" });
  }
  await harness.create(title);
  let task = await harness.task(title);
  await harness.api(`/tasks/${encodeURIComponent(task.id)}/transitions`, "POST", { expectedTaskRevision: task.taskRevision, to: "in_progress" });
  task = await harness.task(title);
  await harness.api(`/tasks/${encodeURIComponent(task.id)}/work-log`, "POST", {
    expectedTaskRevision: task.taskRevision, body: quote,
  });
  const snapshot = taskSnapshot(await harness.task(title));
  await click(harness, "sidebar-view-reports", document, () => !document.querySelector<HTMLElement>(".report-view")?.hidden);
  await period(harness, "custom");
  await enter(harness, "report-task-query", title, document, () => !!formRow(title));
  await form(harness, "en");
  await waitFor(() => !!document.querySelector('[data-control="report-retry-save"]'), "visible retry after injected Vault collision");
  await click(harness, "report-retry-save", reader(), () =>
    !required<HTMLButtonElement>("report-retry-save", reader()).disabled &&
    reader().dataset.reportStage === "external_conflict" && !has("report-copy"));

  const { reports } = await reportClient.list("");
  const failed = reports[0] && await reportClient.status(reports[0].reportId);
  if (reports.length !== 1 || !failed?.canRetrySave) throw new Error("Expected one saved-state report draft");
  await harness.step("Visible form generated an English report; a real isolated Vault path collision exposed retry.");
  return JSON.stringify({ id: failed.reportId, snapshot });
}

async function verifyCopy(harness: Harness, body: string, hidden: string) {
  const preview = reader();
  await waitFor(() => preview.dataset.reportStage === "saved" &&
    !!preview.querySelector(".report-paper")?.textContent?.includes(body) &&
    !!preview.querySelector('[data-control="report-edit"]') &&
    !!preview.querySelector('[data-control="report-copy"]'), "saved supported report with edit and copy");
  const paper = preview.querySelector(".report-paper")!;
  if (paper.textContent?.includes(hidden)) throw new Error("Report omitted claim leaked");
  await disclosure(harness, "report-sources", paper);
  await click(harness, "report-edit", preview, () => !!preview.querySelector(".report-editor"));
  await waitFor(() => !!preview.querySelector(".report-review"), "an omission reason shown in the editor");
  await click(harness, "report-close-editor", preview, () => !preview.querySelector(".report-editor"));
  const original = Object.getOwnPropertyDescriptor(navigator, "clipboard");
  let copied = "";
  Object.defineProperty(navigator, "clipboard", { configurable: true, value: { writeText: async (text: string) => { copied = text; } } });
  try {
    await click(harness, "report-copy", preview, () => copied.includes(body));
    await waitFor(() => copied.length > 0, "report copy handoff");
    if (!copied.includes(body) || forbidden.test(copied) || copied.includes("llm_wiki_kind") || !copied.includes("](#")) throw new Error("Share copy lost content or TOC links, or exposed private metadata");
    if (body.startsWith("마이그레이션") && !copied.includes("## 목차\n\n1. [")) throw new Error("Korean numbered TOC setting did not reach the copied Markdown");
  } finally {
    if (original) Object.defineProperty(navigator, "clipboard", original);
    else Reflect.deleteProperty(navigator, "clipboard");
  }
}

export async function restoreReportWriting(harness: Harness, token: string) {
  const { id, snapshot } = JSON.parse(token) as { id: string; snapshot: string };
  await click(harness, "sidebar-view-reports", document, () => !document.querySelector<HTMLElement>(".report-view")?.hidden);
  await waitFor(() => !!document.querySelector('[data-control="report-open"]'), "restarted report history");
  await click(harness, "report-open", document, () => has("report-retry-save"));
  await click(harness, "report-history-retry-save", document, () => has("report-copy"));
  await waitForAsync(async () => (await reportClient.status(id)).stage === "saved", "same draft saved by retry");
  await verifyCopy(harness, "Verified 12 migrations.", "99 rollbacks");
  await harness.step("Restarted with the persisted English candidate, retried save through the UI, and verified reviewed content and the clipboard payload.");

  await click(harness, "report-reuse", document, () => has("report-use-previous-dates"));
  await click(harness, "report-dismiss-previous-dates", document, () => !has("report-use-previous-dates"));
  await click(harness, "report-reuse", document, () => has("report-use-previous-dates"));
  await click(harness, "report-use-previous-dates", document, () => has("report-start")&&!has("report-use-previous-dates"));
  await waitFor(() => !!formRow(title) && required<HTMLInputElement>("report-task-choose",formRow(title)!).checked &&
    required<HTMLInputElement>("report-emphasis",formRow(title)!).value === "Carry this known emphasis forward", "restored task selection and emphasis");
  await harness.step("Restored selected task and emphasis; custom dates still require an explicit choice.");
  await runComposerControls(harness);
  await harness.step("Exercised report composer controls.");
  await form(harness, "ko");
  await waitFor(() => !!document.querySelector(".report-paper")?.textContent?.includes("마이그레이션 12건을 검증했습니다."), "new Korean report");
  await verifyCopy(harness, "마이그레이션 12건을 검증했습니다.", "롤백 99건");
  await harness.step("Korean report saved, reviewed, and copied cleanly.");
  const { reports } = await reportClient.list("");
  if (reports.length !== 2 || !reports.every(report => report.stage === "saved")) throw new Error("Bilingual report history did not retain both documents");
  await enter(harness, "report-recipient", "No supported content");
  await click(harness, "report-generate");
  let omittedId:string|undefined;
  await waitForAsync(async () => {
    const { reports: list } = await reportClient.list("No supported content");
    if (!list.length) return false;
    const omitted = await reportClient.status(list[0].reportId);
    if(omitted.stage !== "no_reportable_content")return false;
    omittedId=omitted.reportId;
    if(omitted.relativePath||omitted.markdown||omitted.sections?.length||!omitted.reviewNotes?.length)
      throw new Error("Unsupported-only native result violated its no-file, omission-only contract.");
    return true;
  }, "all-unsupported report has no output path or Markdown");
  try {
    await waitFor(() => {
      const visible=reader();
      return visible?.dataset.reportId===omittedId&&visible?.dataset.reportStage==="no_reportable_content"&&
        !visible.querySelector('[data-control="report-copy"]')&&!!visible.querySelector(".report-review");
    }, "review-only empty report");
  } catch(error) {
    const visible=reader();
    throw new Error(`${String(error)}; expected=${omittedId}; reader=${visible?.dataset.reportId??"none"} stage=${visible?.dataset.reportStage??"none"} review=${visible?.querySelectorAll(".report-review").length??0} copy=${!!visible?.querySelector('[data-control="report-copy"]')}`);
  }
  await harness.step("Unsupported-only report kept no file path, Markdown, or copy action.");
  const index = await invoke<{ status: number }>("vault_command", { operation: { name: "vault.index", input: { semantic: false } } });
  if (index.status !== 200) throw new Error("Isolated lexical Vault indexing failed");
  const ordinary = await harness.api<{ results: Array<{ path: string }> }>("/search?q=Startup%20indexing");
  if (!ordinary.results.some(result => result.path === "startup.md" || result.path.startsWith("startup-"))) throw new Error("Ordinary Vault search is broken");
  const draftSearch = await harness.api<{ results: Array<{ path: string }> }>("/search?q=Verified%2012%20migrations");
  if (draftSearch.results.some(result => result.path.startsWith("Reports/"))) throw new Error("Report was indexed as ordinary Knowledge");
  if (taskSnapshot(await harness.task(title)) !== snapshot) throw new Error("Report generation mutated the source Task");
  await harness.step("After lexical reindex, normal Markdown remained searchable and report drafts did not.");
  await enter(harness, "report-recipient", "Cancel this draft");
  await click(harness, "report-generate", document, () => has("report-cancel"));
  await waitFor(() => reader()?.dataset.reportStage==="generating", "cancellation fixture entered running generation");
  const cancelledId=reader().dataset.reportId;
  await click(harness,"report-cancel",reader(),()=>reader().dataset.reportId===cancelledId&&
    reader().dataset.reportStage==="cancelled"&&!has("report-cancel")&&!has("report-copy"));
  await waitForAsync(async () => {
    const [listed] = (await reportClient.list("Cancel this draft")).reports;
    if(!listed||listed.reportId!==cancelledId)return false;
    const result=await reportClient.status(listed.reportId);
    return result.stage==="cancelled"&&!result.relativePath&&!result.markdown;
  }, "cancelled report cannot write a Wiki document");
  await harness.step("Cancelled report cannot write a Wiki document.");
  await runEditorControls(harness, id);
  await runSnapshotRecovery(harness, id);
  // The isolated provider returns malformed content for this exact fixture.
  // Retry must produce only one new job with the same editable inputs.
  await enter(harness, "report-history-query", "Retry invalid fixture");
  await enter(harness, "report-recipient", "Retry invalid fixture");
  await click(harness, "report-generate", document, () => has("report-history-retry-generation"));
  const [invalid] = (await reportClient.list("Retry invalid fixture")).reports;
  if (!invalid) throw new Error("Missing failed report fixture");
  const before = await reportClient.status(invalid.reportId);
  await click(harness, "report-history-retry-generation", document, () =>
    reader()?.dataset.reportId !== invalid.reportId && reader()?.dataset.reportStage === "generation_failed");
  const retries = (await reportClient.list("Retry invalid fixture")).reports;
  if (retries.length !== 2) throw new Error("Expected exactly one generation retry");
  const after = await reportClient.status(retries.find(report => report.reportId !== invalid.reportId)!.reportId);
  if (before.stage !== "generation_failed" || after.stage !== "generation_failed" ||
      before.failureDiagnostic?.stage !== "draft" || before.failureDiagnostic.reason !== "content_schema" ||
      after.failureDiagnostic?.stage !== "draft" || after.failureDiagnostic.reason !== "content_schema" ||
      before.markdown || after.markdown || before.relativePath || after.relativePath ||
      !before.request || !after.request || before.request.operationId === after.request.operationId ||
      JSON.stringify({...before.request,operationId:""}) !== JSON.stringify({...after.request,operationId:""}))
    throw new Error("Retry fixture did not preserve original inputs and fail closed");
  await harness.step("A failed generation retried with the same inputs, one new operation, and no saved file.");

  const observed = harness.coverage.report();
  const reportControls = taskInteractiveManifest.filter(control => control.family === "F75");
  const missing = reportControls.filter(control => !observed.assertedIds.includes(control.id));
  const unexpected = observed.unknownEnabled.filter(control => control.startsWith("report-writing"));
  const undocumented = observed.undocumentedDisabled.filter(control => control.startsWith("report-"));
  if (missing.length || unexpected.length || undocumented.length) {
    throw new Error(`Report controls incomplete: missing=${missing.map(control => control.id).join(",")} unknown=${unexpected.join(",")} undocumented disabled=${undocumented.join(",")}`);
  }
  await harness.step(`Verified effects for all ${reportControls.length} registered report controls.`);
  await harness.step("Generated and copied a separate Korean report; both reports survived in history, the unsupported-only attempt saved no document, the source Task stayed unchanged, and ordinary Vault search excluded the report drafts.");
}

async function runComposerControls(harness: Harness) {
  await period(harness, "month");
  await period(harness, "week");
  await period(harness, "custom");
  const current = new Date();
  const day = (date: Date) => [date.getFullYear(), (date.getMonth()+1).toString().padStart(2, "0"), date.getDate().toString().padStart(2, "0")].join("-");
  current.setDate(current.getDate() - 6);
  await enter(harness, "report-start", day(current));
  await enter(harness, "report-end", day(new Date()));
  await choose(harness, "report-tone-template", "Technical progress", () => required<HTMLInputElement>("report-tone").value.includes("technical implications"));
  await enter(harness, "report-tone", "Concise");
  await disclosure(harness, "report-tone-tools");
  await enter(harness, "report-tone-name", "Smoke tone");
  await click(harness, "report-tone-save", document, () => required<HTMLSelectElement>("report-tone-template").value === "Smoke tone");
  await click(harness, "report-tone-delete", document, () => ![...required<HTMLSelectElement>("report-tone-template").options].some(option => option.value === "Smoke tone"));

  await enter(harness, "report-task-query", "nothing will match this", document, () => document.querySelectorAll(".report-task").length <= 1 && !has("report-tasks-more"));
  await enter(harness, "report-task-query", "");
  await choose(harness, "report-task-state", "completed", () => required<HTMLSelectElement>("report-task-state").value === "completed");
  await choose(harness, "report-task-state", "in_progress");
  await waitFor(() => has("report-tasks-more") && !required<HTMLButtonElement>("report-tasks-more").disabled, "initial page with more report tasks");
  const count = document.querySelectorAll(".report-task").length;
  await click(harness, "report-tasks-more", document, () => document.querySelectorAll(".report-task").length > count);
  await selectTask(harness, title, true);
  await click(harness, "report-use-previous-task-settings", document, () => required<HTMLInputElement>("report-emphasis").value === "Carry this known emphasis forward");
  await click(harness, "report-toggle-decision", document, () => required('report-toggle-decision').getAttribute('aria-pressed') === 'true');
  await click(harness, "report-toggle-report", document, () => required('report-toggle-report').getAttribute('aria-pressed') === 'true');
  await enter(harness, "report-emphasis", "Keep the confirmed migration count");

  await harness.step("Paginated task picker and exercised previous task settings.");
  await selectTask(harness, "Fixture pagination 00", true);
  await disclosure(harness, "report-layout");
  await setAddBlock(harness, "blank");
  const layout = required<HTMLDetailsElement>("report-layout");
  const row = layout.querySelector<HTMLElement>("ol > li:last-child")!;
  await disclosure(harness, "report-block-options", row);
  await enter(harness, "report-block-title", "A temporary section", row, () => row.querySelector("strong")?.textContent === "A temporary section");
  await enter(harness, "report-block-instruction", "Cite only included and confirmed work", row);
  await click(harness, "report-block-task-scope", row, () => required<HTMLInputElement>("report-block-task-scope", row).checked);
  await click(harness, "report-block-reset-scope", row, () => !row.querySelector('[data-control="report-block-reset-scope"]'));
  await click(harness, "report-move-up", row, () => layout.querySelector("ol > li:last-child") !== row);
  await click(harness, "report-move-down", row, () => layout.querySelector("ol > li:last-child") === row);
  await click(harness, "report-remove-block", row, () => !layout.contains(row));
  await selectTask(harness, "Fixture pagination 00", false);
  // Reuse preserves the original output blocks for the Korean report.
}

async function runEditorControls(harness: Harness, reportId: string) {
  await enter(harness, "report-history-query", "Acceptance team", document,
    () => [...document.querySelectorAll('[data-control="report-open"]')].length === 2);
  const open = [...document.querySelectorAll<HTMLElement>('[data-control="report-open"]')].at(-1)!;
  await harness.prepareClick(open, "Open English draft again");
  harness.click(open, "Open English draft again");
  await waitFor(() => !!reader().querySelector(".report-paper")?.textContent?.includes("Verified 12 migrations."), "reopened English draft");
  await click(harness, "report-edit", document, () => !!reader().querySelector(".report-editor"));
  await enter(harness, "report-edit-title", "Reviewed verified results");
  await enter(harness, "report-edit-body", "- Retained first.\n- Retained second.\n- Retained first.");
  const sections = reader().querySelectorAll<HTMLElement>(".report-editor > section");
  const deleted = sections[1];
  await click(harness, "report-delete-section", deleted, () => !!deleted.querySelector('[data-control="report-restore"]'));
  await click(harness, "report-restore", deleted, () => !!deleted.querySelector('[data-control="report-delete-section"]'));
  await click(harness, "report-delete-section", deleted, () => !!deleted.querySelector('[data-control="report-restore"]'));
  await click(harness, "report-cleanup-preview", document, () => has("report-apply-cleanup"));
  await click(harness, "report-dismiss-cleanup", document, () => !has("report-apply-cleanup"));
  await click(harness, "report-save-edits", document, () => has("report-save-copy"));
  await click(harness, "report-cleanup-preview", document, () => has("report-apply-cleanup"));
  await click(harness, "report-apply-cleanup", document, () => !!reader().querySelector(".report-editor .report-error") && has("report-save-copy"));
  await click(harness, "report-save-copy", document, () => !reader().querySelector(".report-editor"));
  if ((await reportClient.status(reportId)).stage !== "saved") throw new Error("Original report not retained after safe copy");
  await waitFor(() => !!reader().querySelector(".report-paper")?.textContent?.includes("Reviewed verified results"), "AI-cleaned report copy");
  if (reader().querySelector(".report-paper")?.textContent?.match(/Retained first\./g)?.length !== 1) throw new Error("Duplicate cleanup was not applied");
}


async function runSnapshotRecovery(harness: Harness, id: string) {
  await harness.step("Synthetic external-edit boundary ready.");
  await waitForAsync(async () => {
    const status = await reportClient.status(id);
    return status.stage === "external_conflict" && !!status.copyBaseHash && !status.markdown;
  }, "detecting the isolated external file edit without exposing stale copy");
  const history = [...document.querySelectorAll<HTMLButtonElement>('[data-control="report-open"]')];
  const original = history.at(-1)!;
  await harness.prepareClick(original, "Open externally modified original");
  harness.click(original, "Open externally modified original");
  await waitFor(() => has("report-recover-snapshot"), "reopened persisted external conflict for snapshot recovery");
  await click(harness, "report-recover-snapshot", document, () => !!reader().querySelector(".report-editor"));
  if (has("report-cleanup-preview") || has("report-save-edits")) throw new Error("Stale snapshot must only offer save copy");
  await click(harness, "report-save-copy", document, () => !reader().querySelector(".report-editor"));
  await waitFor(() => !!reader().querySelector(".report-paper")?.textContent?.includes("Verified 12 migrations."), "separately saved snapshot");
  await harness.step("Saved a separately reviewed last snapshot after external edits without overwriting the original.");
}
