import { act, fireEvent, render, screen, within } from "@testing-library/react";
import { expect, it, vi } from "vitest";
import type { ApplicationResponse } from "../../types/application";
import { TaskDetail } from "./TaskDetail";

const completion = vi.hoisted(() => ({ preview: vi.fn(), control: vi.fn() }));
vi.mock("../../services/taskExecutionClient", () => ({ taskCompletionClient: completion, taskExecutionClient: {} }));
vi.mock("./RefinementPanel", () => ({ RefinementPanel: () => null }));
// Isolate the regular completion form from the independent Knowledge workspace.
vi.mock("./KnowledgeReviewPanel", () => ({ KnowledgeReviewPanel: () => null }));

const task = {
  id: "completion-task",
  kind: "task",
  taskRevision: 2,
  state: "in_progress",
  title: "Independent work",
  workLog: [],
  checklist: [],
  decisions: [],
  readinessEntries: [],
};

function response(body: unknown, status = 200): ApplicationResponse {
  return { ok: status < 400, status, json: async <T,>() => body as T, text: async () => "", body: null };
}

it("offers reviewed stop-and-complete from the normal Task completion button", async () => {
  const documentLanguage = document.documentElement.lang;
  const previousBridge = window.llmWikiApplication;
  document.documentElement.lang = "en";
  const prototype = HTMLDialogElement.prototype;
  const originals = new Map(["showModal", "close"].map(name =>
    [name, Object.getOwnPropertyDescriptor(prototype, name)]));
  for (const [name, open] of [["showModal", true], ["close", false]] as const) {
    Object.defineProperty(prototype, name, {
      configurable: true,
      value(this: HTMLDialogElement) { this.open = open; },
    });
  }
  let rejectNormalCompletion!: (value: ApplicationResponse) => void;
  const normalCompletion = new Promise<ApplicationResponse>(resolve => { rejectNormalCompletion = resolve; });
  completion.preview.mockResolvedValue({
    taskId: task.id, taskRevision: 2, taskState: "in_progress", reviewHash: "review",
    runs: [{ id: "run", instruction: "Finish draft", status: "running" }], queued: [], responses: [],
  });
  const request = vi.fn(({ path }: { path: string }) =>
    path === `/tasks/${task.id}/completions` ? normalCompletion : Promise.resolve(response(task)));
  window.llmWikiApplication = { request };

  const view = render(<TaskDetail taskId={task.id} onClose={vi.fn()} onChanged={vi.fn()} />);
  try {
    // The task load fixture is already resolved. Flush that known effect before
    // looking for controls rather than polling the whole document as CI runs.
    await act(async () => {});
    fireEvent.click(screen.getByRole("tab", { name: "Review" }));
    const review = within(screen.getByRole("tabpanel", { name: "Review" }));
    const evidence = review.getByRole("textbox", { name: "Completion evidence" });
    fireEvent.change(evidence, { target: { value: "Report saved" } });
    const complete = review.getByRole("button", { name: "Complete Task" });
    expect(complete).toBeEnabled();

    // Hold the native response until React settles the initiating click.
    await act(async () => { fireEvent.click(complete); });
    expect(request).toHaveBeenCalledWith(expect.objectContaining({
      method: "POST",
      path: `/tasks/${task.id}/completions`,
      body: expect.stringContaining('"evidence":"Report saved"'),
    }));
    expect(completion.preview).not.toHaveBeenCalled();

    await act(async () => {
      rejectNormalCompletion(response({ detail: "active_task_execution" }, 409));
    });
    const dialog = screen.getByRole("dialog", { name: "Stop executions and complete?" });
    expect(dialog).toHaveProperty("open", true);
    expect(within(dialog).getByText("Finish draft")).toBeVisible();
    expect(completion.preview).toHaveBeenCalledExactlyOnceWith(task.id);
    expect(completion.control).not.toHaveBeenCalled();
  } finally {
    view.unmount();
    window.llmWikiApplication = previousBridge;
    document.documentElement.lang = documentLanguage;
    for (const [name, descriptor] of originals) {
      if (descriptor) Object.defineProperty(prototype, name, descriptor);
      else Reflect.deleteProperty(prototype, name);
    }
  }
});
