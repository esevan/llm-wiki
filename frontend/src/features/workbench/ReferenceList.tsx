import { useMemo, useState } from "react";
import { referenceKey } from "../../components/referenceIdentity";
import type {
  ExactReferenceBinding,
  ReferenceUsageFact,
} from "../../types/taskWorkbench";
import { useReferenceWorkbenchText } from "./referenceWorkbenchText";

export interface ReferenceListProps {
  references: ExactReferenceBinding[];
  interactions?: ReferenceUsageFact[];
  disabled?: boolean;
  onOpen: (
    reference: ExactReferenceBinding,
    visible: ExactReferenceBinding[],
  ) => void;
  onUsage?: (
    reference: ExactReferenceBinding,
    kind: "used" | "excluded",
  ) => void;
}
const pageSize = 20;
const noInteractions: ReferenceUsageFact[] = [];
const documentKey = (reference: ExactReferenceBinding) =>
  JSON.stringify([reference.documentId, reference.documentVersion]);

export function ReferenceList({
  references,
  interactions = noInteractions,
  disabled,
  onOpen,
  onUsage,
}: ReferenceListProps) {
  const text = useReferenceWorkbenchText();
  const [query, setQuery] = useState("");
  const [status, setStatus] = useState("all");
  const [aspect, setAspect] = useState("all");
  const [type, setType] = useState("all");
  const [usage, setUsage] = useState("all");
  const [sort, setSort] = useState("reading");
  const [page, setPage] = useState(0);
  const [accepted, setAccepted] = useState(() => references.map(referenceKey));
  // Freeze row membership during reading. A new source or section is admitted
  // only by an explicit acceptance, filter or sort action.
  const order = useMemo(
    () => new Map(accepted.map((key, index) => [key, index])),
    [accepted],
  );
  const index = useMemo(() => {
    const options = {
      status: new Set<string>(),
      aspect: new Set<string>(),
      informationType: new Set<string>(),
    };
    const entries = references.map((reference) => {
      if (reference.status) options.status.add(reference.status);
      if (reference.aspect) options.aspect.add(reference.aspect);
      if (reference.informationType)
        options.informationType.add(reference.informationType);
      return {
        reference,
        key: referenceKey(reference),
        document: documentKey(reference),
        searchText:
          `${reference.title} ${reference.documentId} ${reference.path ?? ""} ${reference.section ?? ""} ${reference.excerpt ?? ""}`.toLocaleLowerCase(),
      };
    });
    return {
      entries,
      status: [...options.status].sort(),
      aspect: [...options.aspect].sort(),
      informationType: [...options.informationType].sort(),
    };
  }, [references]);
  const pending = useMemo(
    () => index.entries.filter(({ key }) => !order.has(key)),
    [index, order],
  );
  const usageByKey = useMemo(() => {
    const facts = new Map<string, Set<string>>();
    for (const { key, reference } of index.entries) {
      const kinds = new Set<string>();
      if (reference.claimIds?.length) kinds.add("used");
      facts.set(key, kinds);
    }
    for (const fact of interactions)
      facts.get(referenceKey(fact))?.add(fact.kind);
    return facts;
  }, [interactions, index]);
  const groups = useMemo(() => {
    const search = query.toLocaleLowerCase();
    const filtered = index.entries
      .filter(({ reference, key, searchText }) => {
        const kinds = usageByKey.get(key);
        return (
          order.has(key) &&
          searchText.includes(search) &&
          (status === "all" || reference.status === status) &&
          (aspect === "all" || reference.aspect === aspect) &&
          (type === "all" || reference.informationType === type) &&
          (usage === "all" ||
            (usage === "discovered" ? !kinds?.size : kinds?.has(usage)))
        );
      })
      .sort(
        (left, right) =>
          (order.get(left.key) ?? 0) - (order.get(right.key) ?? 0),
      );
    const documents = new Map<string, ExactReferenceBinding[]>();
    const seen = new Set<string>();
    for (const { reference, key, document } of filtered) {
      if (seen.has(key)) continue;
      seen.add(key);
      const sections = documents.get(document);
      if (sections) sections.push(reference);
      else documents.set(document, [reference]);
    }
    const result = [...documents.entries()];
    if (sort === "title")
      result.sort(
        ([leftKey, left], [rightKey, right]) =>
          left[0].title.localeCompare(right[0].title) ||
          leftKey.localeCompare(rightKey),
      );
    return result;
  }, [index, order, query, status, aspect, type, usage, sort, usageByKey]);
  const totalPages = Math.max(1, Math.ceil(groups.length / pageSize));
  const currentPage = Math.min(page, totalPages - 1);
  const visibleGroups = groups.slice(
    currentPage * pageSize,
    (currentPage + 1) * pageSize,
  );
  const visibleReferences = visibleGroups.flatMap(([, sections]) => sections);
  const acceptArrivals = () => {
    if (pending.length) {
      setAccepted((previous) => {
        const known = new Set(previous);
        const arrivals = pending
          .map(({ key }) => key)
          .filter((key) => !known.has(key));
        return arrivals.length ? [...previous, ...arrivals] : previous;
      });
    }
  };
  const changeFilter = (change: () => void) => {
    acceptArrivals();
    setPage(0);
    change();
  };
  const labels: Record<string, string> = {
    content: text.aspectContent,
    applicability: text.aspectApplicability,
    decision: text.aspectDecision,
    exploration: text.aspectExploration,
    knowledge: text.typeKnowledge,
    idea: text.typeIdea,
    reference: text.typeReference,
    raw: text.typeRaw,
    moc: text.typeMoc,
    current: text.currentStatus,
    historical: text.historicalStatus,
    unverified: text.unverified,
    deferred: text.deferred,
    rejected: text.rejected,
    viewed: text.usageViewed,
    mentioned: text.usageMentioned,
    used: text.usageUsed,
    adopted: text.usageAdopted,
    excluded: text.usageExcluded,
    discovered: text.usageDiscovered,
  };
  const label = (value: string) => labels[value] ?? value;
  return (
    <section
      className="reference-aware-reference-list"
      aria-label={text.references}
    >
      <h4>{text.references}</h4>
      <div className="reference-list-controls">
        <label>
          {text.search}
          <input
            data-control="reference-list-search"
            value={query}
            onChange={(event) =>
              changeFilter(() => setQuery(event.target.value))
            }
          />
        </label>
        <label>
          {text.filter}
          <select
            data-control="reference-list-filter"
            value={status}
            onChange={(event) =>
              changeFilter(() => setStatus(event.target.value))
            }
          >
            <option value="all">{text.all}</option>
            {index.status.map((value) => (
              <option key={value} value={value}>
                {label(value)}
              </option>
            ))}
          </select>
        </label>
        <label>
          {text.aspectFilter}
          <select
            data-control="reference-list-aspect"
            value={aspect}
            onChange={(event) =>
              changeFilter(() => setAspect(event.target.value))
            }
          >
            <option value="all">{text.allAspects}</option>
            {index.aspect.map((value) => (
              <option key={value} value={value}>
                {label(value)}
              </option>
            ))}
          </select>
        </label>
        <label>
          {text.typeFilter}
          <select
            data-control="reference-list-type"
            value={type}
            onChange={(event) =>
              changeFilter(() => setType(event.target.value))
            }
          >
            <option value="all">{text.allTypes}</option>
            {index.informationType.map((value) => (
              <option key={value} value={value}>
                {label(value)}
              </option>
            ))}
          </select>
        </label>
        <label>
          {text.usageFilter}
          <select
            data-control="reference-list-usage"
            value={usage}
            onChange={(event) =>
              changeFilter(() => setUsage(event.target.value))
            }
          >
            <option value="all">{text.allUsage}</option>
            {[
              "discovered",
              "viewed",
              "mentioned",
              "used",
              "adopted",
              "excluded",
            ].map((value) => (
              <option key={value} value={value}>
                {label(value)}
              </option>
            ))}
          </select>
        </label>
        <label>
          {text.sort}
          <select
            data-control="reference-list-sort"
            value={sort}
            onChange={(event) =>
              changeFilter(() => setSort(event.target.value))
            }
          >
            <option value="reading">{text.stable}</option>
            <option value="title">{text.titleSort}</option>
          </select>
        </label>
      </div>
      {pending.length > 0 && (
        <div className="reference-arrivals" role="status">
          <span>
            {text.newReferences} ({pending.length})
          </span>
          <button
            type="button"
            data-control="reference-list-accept"
            onClick={acceptArrivals}
          >
            {text.showNewReferences}
          </button>
        </div>
      )}
      {!groups.length && <p role="status">{text.emptyReferences}</p>}
      {visibleGroups.map(([key, sections]) => (
        <article className="reference-document-group" key={key}>
          <header>
            <h5>{sections[0].title || sections[0].documentId}</h5>
            <small>
              {sections[0].documentId} · {text.sourceVersion}{" "}
              {sections[0].documentVersion}
            </small>
          </header>
          {sections.map((reference) => (
            <div className="reference-row" key={referenceKey(reference)}>
              <button
                data-control="reference-row-open"
                type="button"
                aria-label={`${reference.title || reference.documentId} ${reference.section || reference.documentVersion}`}
                onClick={() => onOpen(reference, visibleReferences)}
              >
                {reference.section || text.wholeDocument}
                <small>
                  {[
                    reference.aspect,
                    reference.informationType,
                    reference.status,
                  ]
                    .filter((value): value is string => Boolean(value))
                    .map(label)
                    .join(" · ")}
                </small>
                <small>
                  {[...(usageByKey.get(referenceKey(reference)) ?? [])]
                    .map(label)
                    .join(" · ")}
                </small>
              </button>
              {onUsage && (
                <span>
                  <button
                    data-control="reference-mark-used"
                    type="button"
                    disabled={disabled}
                    aria-label={`${text.use}: ${reference.title} ${reference.section ?? ""}`}
                    onClick={() => onUsage(reference, "used")}
                  >
                    {text.use}
                  </button>
                  <button
                    data-control="reference-mark-excluded"
                    type="button"
                    disabled={disabled}
                    aria-label={`${text.exclude}: ${reference.title} ${reference.section ?? ""}`}
                    onClick={() => onUsage(reference, "excluded")}
                  >
                    {text.exclude}
                  </button>
                </span>
              )}
            </div>
          ))}
        </article>
      ))}
      {groups.length > 0 && (
        <nav className="reference-pagination" aria-label={text.referencePages}>
          <button
            type="button"
            data-control="reference-list-previous"
            disabled={currentPage === 0}
            onClick={() => setPage(currentPage - 1)}
          >
            {text.previousPage}
          </button>
          <span role="status">
            {text.page} {currentPage + 1} / {totalPages} · {groups.length}{" "}
            {text.documents}
          </span>
          <button
            type="button"
            data-control="reference-list-next"
            disabled={currentPage + 1 === totalPages}
            onClick={() => setPage(currentPage + 1)}
          >
            {text.nextPage}
          </button>
        </nav>
      )}
    </section>
  );
}
