import type { WorkbenchItem, WorkbenchSnapshot } from "../../types/taskWorkbench";

const normalized = (value: string) => value.normalize("NFKC").toLowerCase();

function searchFields(item: WorkbenchItem, category: string): string[] {
  const fields = [category, item.category ?? ""];
  if (item.kind === "capture") {
    const display = item.captureDistillation?.display;
    return [...fields, item.text, display?.title ?? "", display?.content ?? "", display?.context ?? "", ...(display?.explicitRequests ?? [])];
  }
  if (item.kind === "task") {
    return [...fields, item.title, item.detail ?? "", item.originCaptureText ?? "",
      ...Object.values(item.contentVersions ?? {}).flatMap(version => [version?.title ?? "", version?.detail ?? ""])];
  }
  return [...fields, item.title];
}

/** Match only the already-loaded board projection; never load task detail or mutate the board. */
export function workbenchSearchMatches(categories: WorkbenchSnapshot["categories"], query: string): Set<string> {
  const terms = normalized(query).trim().split(/\s+/).filter(Boolean);
  const matches = new Set<string>();
  if (!terms.length) return matches;
  for (const category of categories) {
    for (const item of category.items) {
      const fields = searchFields(item, category.label).map(normalized);
      if (terms.every(term => fields.some(field => field.includes(term)))) matches.add(`${item.kind}:${item.id}`);
    }
  }
  return matches;
}
