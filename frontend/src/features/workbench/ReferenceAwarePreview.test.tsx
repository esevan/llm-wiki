import { fireEvent, render, screen, waitFor } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";
import {
  ReferenceAwarePreview,
  type ReferenceAwarePreviewProps,
} from "./ReferenceAwarePreview";
import { fixtureVersion, fixtureWorkspace } from "./referencePreviewFixtures";
const callbacks = (): ReferenceAwarePreviewProps => ({
  workspace: fixtureWorkspace(2),
  onGenerate: vi.fn().mockResolvedValue(undefined),
  onInvestigate: vi.fn().mockResolvedValue(undefined),
  onRestore: vi.fn().mockResolvedValue(undefined),
  onSelect: vi
    .fn()
    .mockImplementation(async (version) => fixtureVersion(version)),
  onCompare: vi.fn().mockImplementation(async (left, right) => ({
    left: fixtureVersion(left),
    right: fixtureVersion(right),
    fields: [{ key: "goal", state: "changed" }],
  })),
  onSave: vi.fn().mockResolvedValue(undefined),
  onApply: vi.fn().mockResolvedValue(undefined),
  onOpenReference: vi.fn().mockImplementation(async (reference) => ({
    ...reference,
    markdown: "# Approval\nExact source body",
  })),
});
describe("Reference-aware preview", () => {
  it("sends one Apply while repeated clicks are pending and blocks leaving until it settles", async () => {
    const props = callbacks();
    let finish!: () => void;
    props.onApply = vi.fn().mockImplementation(() => new Promise<void>(resolve => { finish = resolve; }));
    props.onDirtyChange = vi.fn();
    render(<ReferenceAwarePreview {...props} />);
    const apply = screen.getByRole("button", { name: "Apply to Task" });
    fireEvent.click(apply); fireEvent.click(apply);
    expect(props.onApply).toHaveBeenCalledTimes(1);
    expect(apply).toBeDisabled();
    expect(props.onDirtyChange).toHaveBeenLastCalledWith(true);
    finish();
    await waitFor(() => expect(props.onDirtyChange).toHaveBeenLastCalledWith(false));
  });
  it("edits an independent title, preserves over-limit input and counts emoji as one", async () => {
    const props = callbacks();
    render(<ReferenceAwarePreview {...props} />);
    fireEvent.click(screen.getByRole("button", { name: "Edit preview" }));
    const title = screen.getByLabelText("Edit preview: Task title");
    fireEvent.change(title, { target: { value: "가".repeat(71) } });
    expect(title).toHaveValue("가".repeat(71));
    expect(screen.getByRole("button", { name: "Save preview" })).toBeDisabled();
    expect(screen.getByRole("alert")).toHaveTextContent("71/70");
    fireEvent.change(title, { target: { value: "😀".repeat(70) } });
    expect(screen.getByText(/70\/70/)).toBeVisible();
    fireEvent.click(screen.getByRole("button", { name: "Save preview" }));
    await waitFor(() => expect(props.onSave).toHaveBeenCalledWith(fixtureVersion(2), expect.objectContaining({ title: "😀".repeat(70), description: "Contract preview 2" })));
  });
  it("keeps legacy long descriptions and hashes intact and requires a shorter title before applying", () => {
    const props = callbacks();
    const current = props.workspace!.preview!.current!;
    delete current.fields.title;
    current.fields.description = "가".repeat(180);
    render(<ReferenceAwarePreview {...props} />);
    expect(screen.getAllByText("가".repeat(180)).length).toBe(2);
    expect(screen.getByRole("button", { name: "Apply to Task" })).toBeDisabled();
    expect(current.contentHash).toBe(fixtureVersion(2).contentHash);
    expect(current.fields.title).toBeUndefined();
  });
  it("keeps retrieval diagnostics in details while exposing partial generation", () => {
    const props = callbacks();
    props.workspace = { ...props.workspace, generationStatus: "partial", generationDiagnostics: ["retrieval.needed missing"], retrievalOutcome: "unverified" };
    render(<ReferenceAwarePreview {...props} />);
    expect(screen.getByText("Partial preview — review missing fields before applying.")).toBeVisible();
    expect(screen.getByText("Reference search is unverified.")).not.toBeVisible();
    expect(screen.getByText("retrieval.needed missing")).not.toBeVisible();
    fireEvent.click(screen.getByText("Reference search details"));
    expect(screen.getByText("Reference search is unverified.")).toBeVisible();
    expect(screen.getByText("retrieval.needed missing")).toBeVisible();
    expect(props.onGenerate).not.toHaveBeenCalled();
  });
  it("keeps routine retrieval decisions out of the draft and never warns for a valid title", () => {
    const props = callbacks();
    props.workspace = {...props.workspace, retrievalOutcome:"no_suitable_result", investigations:[{id:"search", contextRevision:1, state:"not_needed"}]};
    render(<ReferenceAwarePreview {...props} />);
    expect(screen.getByText("No suitable local evidence found")).not.toBeVisible();
    expect(screen.getByText("No search needed")).not.toBeVisible();
    expect(screen.queryByText(/Title must contain/)).not.toBeInTheDocument();
    expect(screen.getByText("Contract preview 2")).toBeVisible();
    fireEvent.click(screen.getByText("Reference search details"));
    expect(screen.getByText("No suitable local evidence found")).toBeVisible();
    expect(screen.getByText("No search needed")).toBeVisible();
  });

  it("keeps genuine optional search failure and missing-information findings visible", () => {
    const props = callbacks();
    props.workspace = {...props.workspace, investigations:[{id:"search", contextRevision:1, state:"failed"}], findings:[{id:"missing", priority:"critical", summary:"Confirm the billing table before applying", references:[]}]};
    render(<ReferenceAwarePreview {...props} />);
    expect(screen.getByText("Confirm the billing table before applying")).toBeVisible();
    expect(screen.getAllByRole("alert").length).toBeGreaterThan(1);
  });

  it("keeps zero-result filtering mounted and opens the exact version", async () => {
    const props = callbacks();
    render(<ReferenceAwarePreview {...props} />);
    fireEvent.click(document.querySelector("[data-control=preview-reference-tools] > summary")!);
    const search = screen.getByLabelText("Search references");
    fireEvent.change(search, { target: { value: "missing" } });
    expect(screen.getByText("No matching references")).toBeVisible();
    expect(search).toBeVisible();
    fireEvent.change(search, { target: { value: "Approval" } });
    fireEvent.click(
      screen.getByRole("button", { name: "Approval policy Approval" }),
    );
    await screen.findByText("Exact source body");
    expect(props.onOpenReference).toHaveBeenCalledWith(
      fixtureVersion().references[0],
      2,
    );
  });
  it("fetches complete history and comparison, and prevents historical apply", async () => {
    const props = callbacks();
    render(<ReferenceAwarePreview {...props} />);
    fireEvent.change(screen.getByLabelText("Version"), {
      target: { value: "1" },
    });
    await screen.findByText("Contract preview 1");
    expect(props.onSelect).toHaveBeenCalledWith(1);
    expect(
      screen.queryByRole("button", { name: "Apply to Task" }),
    ).not.toBeInTheDocument();
    fireEvent.change(screen.getByLabelText("Later version"), {
      target: { value: "2" },
    });
    fireEvent.click(screen.getByRole("button", { name: "Compare versions" }));
    await screen.findByRole("region", { name: "Version comparison" });
    expect(props.onCompare).toHaveBeenCalledWith(1, 2);
    fireEvent.click(screen.getByRole("button", { name: "Restore as new" }));
    await waitFor(() =>
      expect(props.onRestore).toHaveBeenCalledWith(fixtureVersion(1)),
    );
  });
  it("preserves edits against polling and sends the original version/hash to save", async () => {
    const props = callbacks();
    props.onSave = vi
      .fn()
      .mockRejectedValue(new Error("preview_head_conflict"));
    const view = render(<ReferenceAwarePreview {...props} />);
    fireEvent.click(screen.getByRole("button", { name: "Edit preview" }));
    fireEvent.change(screen.getByLabelText("Edit preview: Goal"), {
      target: { value: "User condition" },
    });
    view.rerender(
      <ReferenceAwarePreview {...props} workspace={fixtureWorkspace(3)} />,
    );
    expect(screen.getByLabelText("Edit preview: Goal")).toHaveValue(
      "User condition",
    );
    expect(
      screen.getByText(
        "A newer preview is available. Your edits are preserved.",
      ),
    ).toBeVisible();
    fireEvent.click(screen.getByRole("button", { name: "Save preview" }));
    await screen.findByRole("alert");
    expect(props.onSave).toHaveBeenCalledWith(
      fixtureVersion(2),
      expect.objectContaining({ goal: "User condition" }),
    );
    expect(screen.getByLabelText("Edit preview: Goal")).toHaveValue(
      "User condition",
    );
  });
  it("pins the open viewer version while a newer preview arrives", async () => {
    const props = callbacks();
    const view = render(<ReferenceAwarePreview {...props} />);
    fireEvent.click(document.querySelector("[data-control=preview-reference-tools] > summary")!);
    fireEvent.click(
      screen.getByRole("button", { name: "Approval policy Approval" }),
    );
    await screen.findByText("Exact source body");
    view.rerender(
      <ReferenceAwarePreview {...props} workspace={fixtureWorkspace(3)} />,
    );
    fireEvent.click(screen.getByRole("button", { name: "Next reference" }));
    await waitFor(() =>
      expect(props.onOpenReference).toHaveBeenLastCalledWith(
        fixtureVersion().references[1],
        2,
      ),
    );
  });
  it("keeps reading order and the active filter with 1,000 references", () => {
    const props = callbacks();
    const workspace = fixtureWorkspace();
    const references = Array.from({ length: 1_000 }, (_, index) => ({
      ...fixtureVersion().references[0],
      documentId: `document-${index}`,
      title: `Source ${String(index).padStart(4, "0")}`,
    }));
    workspace.preview!.current!.references = references;
    const view = render(
      <ReferenceAwarePreview {...props} workspace={workspace} />,
    );
    fireEvent.click(document.querySelector("[data-control=preview-reference-tools] > summary")!);
    const rows = () =>
      Array.from(
        document.querySelectorAll('[data-control="reference-row-open"]'),
      ).map((node) => node.getAttribute("aria-label"));
    expect(rows()).toHaveLength(20);
    fireEvent.change(screen.getByLabelText("Search references"), {
      target: { value: "Source 099" },
    });
    expect(rows()).toHaveLength(10);
    const updated = structuredClone(workspace);
    updated.preview!.current!.references = [
      { ...references[0], documentId: "new-source", title: "Source 099 new" },
      ...references,
    ];
    view.rerender(<ReferenceAwarePreview {...props} workspace={updated} />);
    expect(screen.getByLabelText("Search references")).toHaveValue(
      "Source 099",
    );
    expect(rows()).toHaveLength(10);
    expect(screen.getByText("New references are ready (1)")).toBeVisible();
    fireEvent.click(
      screen.getByRole("button", { name: "Show new references" }),
    );
    expect(rows().at(-1)).toContain("Source 099 new");
    fireEvent.change(screen.getByLabelText("Reference order"), {
      target: { value: "title" },
    });
    expect(rows()[0]).toContain("Source 099 new");
  });
  it("shows persisted assumption status separately from its basis", () => {
    const props = callbacks();
    props.workspace!.preview!.current!.assumptions = [
      {
        id: "confirmed",
        text: "Recorded condition",
        status: "confirmed",
        basis: "source",
        sourceClaimIds: ["c"],
      },
    ];
    render(<ReferenceAwarePreview {...props} />);
    fireEvent.click(screen.getByText("Assumptions (1)"));
    expect(
      screen.getByText("Confirmed assumption · Source evidence"),
    ).toBeVisible();
    expect(screen.getByText("Recorded condition")).toBeVisible();
  });
});

it("allows completed preview history inspection while disabling changes", async () => {
  const props = callbacks();
  render(<ReferenceAwarePreview {...props} readOnly />);
  for (const control of ["reference-preview-generate", "reference-preview-edit", "reference-preview-apply"]) {
    const button = document.querySelector(`[data-control="${control}"]`);
    if (button) expect(button).toBeDisabled();
  }
  const selector = document.querySelector('[data-control="draft-version-select"]')!;
  expect(selector).toBeEnabled();
  fireEvent.change(selector, {target:{value:"1"}});
  await waitFor(() => expect(props.onSelect).toHaveBeenCalledWith(1));
  expect(document.querySelector('[data-control="draft-version-restore"]')).toBeDisabled();
});
