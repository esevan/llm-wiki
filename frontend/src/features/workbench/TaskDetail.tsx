import { StopAndCompleteDialog } from "./StopAndCompleteDialog";
import { taskMoveError } from "./taskMove";
import { ItemActionsMenu } from "./ItemActionsMenu";
import { taskTitleLength, validTaskTitle } from "../../services/taskTitle";
import { localizedTask } from "./taskContent";
import { useCallback, useEffect, useImperativeHandle, useLayoutEffect, useMemo, useRef, useState, type ReactNode, type Ref } from "react";
import { createPortal } from "react-dom";
import { taskClient } from "../../services/taskClient";
import { formatSystemTime, parseNativeTimestamp } from "../../services/systemTime";
import type { LineageSnapshot, TaskAggregate, TaskExecutionWorkLogLink, TaskApplicationEvent, TaskCard, InputImage } from "../../types/taskWorkbench";
import { ContentRevisionTransition } from "../../components/ContentRevisionTransition";
import { KnowledgeMarkdown } from "../../components/KnowledgeMarkdown";
import { KnowledgeReviewPanel, type KnowledgeArchiveOperation, type KnowledgeArchiveOrganizeRequest, type KnowledgeArchivePrepareRequest, type KnowledgeArchivePublishRequest, type KnowledgeArchiveRecoverRequest, type KnowledgeReviewPanelHandle } from "./KnowledgeReviewPanel";
import { RefinementPanel, type RefinementPanelHandle } from "./RefinementPanel";
import { TaskJourneyGraph } from "./TaskJourneyGraph";
import { WorkLogText } from "./WorkLogText";
import { WorkLogDistillation } from "./WorkLogDistillation";
import { TaskWorkSessions, type WorkSessionDraft } from "./TaskWorkSessions";
import { useTaskWorkbenchText } from "./taskWorkbenchText";
import { useModalInteraction } from "./useModalInteraction";

import { acknowledgeSave, baseline, definitionOf, editDraft, keepEdits, mergeSnapshot, type DefinitionField, type DetailState } from "./taskDraft";

export type TaskDetailHandle = { requestLeave: (proceed: () => void) => void };

type DetailScrollLock = {
  count: number;
  rootOverflow: string;
  bodyOverflow: string;
};

let detailScrollLock: DetailScrollLock | undefined;

type DetailTab = "work" | "sessions" | "details" | "review";
type KnowledgeDraft = {
  draftRevision: number;
  bodyMarkdown: string;
  savedBodyMarkdown?: string;
  contentHash: string;
  sourceHash?: string;
  state: string;
  lineage?: NonNullable<TaskAggregate["publication"]>["lineage"];
};

const orderedWorkLog = (workLog: TaskAggregate["workLog"] = []) =>
  workLog
    .map((log, index) => ({ log, index }))
    .sort((left, right) => {
      const leftTime = left.log.createdAt ? Date.parse(left.log.createdAt) : Number.NaN;
      const rightTime = right.log.createdAt ? Date.parse(right.log.createdAt) : Number.NaN;
      if (Number.isNaN(leftTime) || Number.isNaN(rightTime)) {
        return Number.isNaN(leftTime) === Number.isNaN(rightTime) ? left.index - right.index : Number.isNaN(leftTime) ? 1 : -1;
      }
      return rightTime - leftTime || left.index - right.index;
    })
    .map(({ log }) => log);

function workLogTimestamp(createdAt: string | undefined, formatter: Intl.DateTimeFormat) {
  const raw = createdAt?.trim() ?? "";
  if (!raw) return "";
  const date = parseNativeTimestamp(raw);
  return Number.isNaN(date.valueOf()) ? raw : formatter.format(date);
}

function WorkLogExecutionDetails({ summary, execution, renderEvidence }: {
  summary: string;
  execution: TaskExecutionWorkLogLink;
  renderEvidence: (execution: TaskExecutionWorkLogLink) => ReactNode;
}) {
  const [open, setOpen] = useState(false);
  return <details data-control="task-worklog-original-details" className="work-log-execution"
    aria-label="Codex execution" onToggle={event => setOpen(event.currentTarget.open)}>
    <summary>{summary}</summary>
    {open ? renderEvidence(execution) : null}
  </details>;
}
type WorkLogImage = { src: string; name: string; opener: HTMLButtonElement };

function WorkLogImagePopup({ image, close, closeLabel }: { image: WorkLogImage; close: () => void; closeLabel: string }) {
  const panel = useRef<HTMLDivElement>(null);
  const closeButton = useRef<HTMLButtonElement>(null);
  useModalInteraction(panel, 40, close);
  useEffect(() => {
    closeButton.current?.focus();
    return () => { if (image.opener.isConnected) image.opener.focus({ preventScroll: true }); };
  }, [image.opener]);
  return createPortal(
    <div className="task-worklog-image-overlay" data-control="task-worklog-image-overlay" onClick={close}>
      <div className="task-worklog-image-dialog" ref={panel} role="dialog" aria-modal="true" aria-label={image.name} onClick={event => event.stopPropagation()}>
        <button ref={closeButton} type="button" className="task-worklog-image-close" data-control="task-worklog-image-close" onClick={close} aria-label={closeLabel}>×</button>
        <button type="button" className="task-worklog-image-full" aria-label={`${closeLabel}: ${image.name}`} onClick={close}>
          <img src={image.src} alt={image.name} />
        </button>
      </div>
    </div>, document.body,
  );
}

export type DetailSession = {
  detailState?: DetailState;
  entry: string;
  check: string;
  decision: string;
  attachment?: File;
  comments: Record<string, string>;
  completionEvidence: string;
  relatedTaskId: string;
  relatedTaskSearch: string;
  relationshipKind: "prerequisite" | "split_from" | "related";
  readinessReasons: Record<string, string>;
  knowledgeDraft?: KnowledgeDraft;
  knowledgeReviewDirty?: boolean;
  tab: DetailTab;
  editing: boolean;
  scrollTop: number;
  workLogScrollTop?: number;
  workContextScrollTop?: number;
  workSessionDrafts?: Map<string, WorkSessionDraft>;
};

export function TaskDetail({
  taskId,
  wikiPanelOpen=false,
  onClose,
  onChanged,
  onRequestDelete,
  initialRefinement,
  initialTab,
  messageDrafts,
  imageDrafts,
  onTaskApplication,
  application,
  onOpenTask,
  refreshKey,
  suppressInitialFocus,
  sessions,
  queueKnowledgeDraft,
  queueImageSummary,
  queueAIOrigin,
  openJourney,
  onPrepareKnowledgeArchive,
  onOrganizeKnowledgeArchive,
  onPublishKnowledgeArchive,
  onKnowledgeArchiveStatus,
  onRetryKnowledgeArchive,
  onRecoverKnowledgeArchive,
  ref,
}: {
  taskId: string;
  wikiPanelOpen?:boolean;
  onOpenTask?: (id: string) => void;
  onClose: () => void;
  onChanged: () => void;
  onRequestDelete?: (title: string) => void;
  initialRefinement?: boolean;
  initialTab?: DetailTab;
  messageDrafts?: Map<string, string>;
  imageDrafts?: Map<string, InputImage[]>;
  onTaskApplication?: (application: TaskApplicationEvent) => void;
  application?: TaskApplicationEvent;
  refreshKey?: number;
  suppressInitialFocus?: boolean;
  sessions?: Map<string, DetailSession>;
  queueKnowledgeDraft?: KnowledgeDraft;
  queueImageSummary?: { entryId: string };
  queueAIOrigin?: {sessionId?:string;revision?:number;turnId?:string;view?:string};
  openJourney?: boolean;
  onPrepareKnowledgeArchive?: (request: KnowledgeArchivePrepareRequest) => Promise<import("../../types/taskWorkbench").KnowledgeArchiveProposal>;
  onOrganizeKnowledgeArchive?: (request: KnowledgeArchiveOrganizeRequest) => Promise<import("../../types/taskWorkbench").KnowledgeArchiveProposal>;
  onPublishKnowledgeArchive?: (request: KnowledgeArchivePublishRequest) => Promise<KnowledgeArchiveOperation>;
  onKnowledgeArchiveStatus?: (operationId: string) => Promise<KnowledgeArchiveOperation>;
  onRetryKnowledgeArchive?: (operationId: string) => Promise<KnowledgeArchiveOperation>;
  onRecoverKnowledgeArchive?: (request: KnowledgeArchiveRecoverRequest) => Promise<KnowledgeArchiveOperation>;
  ref?: Ref<TaskDetailHandle>;
}) {
  const text = useTaskWorkbenchText();
  const displayLocale = document.documentElement.lang;
  const fallbackSessions = useRef(new Map<string, DetailSession>());
  const detailSessions = sessions ?? fallbackSessions.current;
  const session = detailSessions.get(taskId);
  const initialScrollTop = useRef(session?.scrollTop ?? 0);
  const restoredScroll = useRef(false);
  const hadSession = useRef(Boolean(session));
  const [detailState, setDetailState] = useState<DetailState | undefined>(session?.detailState);
  const loaded = Boolean(detailState);
  const [error, setError] = useState("");
  const [imageQueueError, setImageQueueError] = useState("");
  const [imagePreview, setImagePreview] = useState<WorkLogImage>();
  const [entry, setEntry] = useState(session?.entry ?? "");
  const [check, setCheck] = useState(session?.check ?? "");
  const [decision, setDecision] = useState(session?.decision ?? "");
  const [attachment, setAttachment] = useState<File | undefined>(session?.attachment);
  const [comments, setComments] = useState<Record<string, string>>(session?.comments ?? {});
  const refinementRef = useRef<RefinementPanelHandle>(null);
  const refinementMessages = useRef(new Map<string, string>());
  const refinementImages = useRef(new Map<string, InputImage[]>());
  const [stopCompletion, setStopCompletion] = useState(false);
  useEffect(() => setStopCompletion(false), [taskId]);
  const [completionEvidence, setCompletionEvidence] = useState(session?.completionEvidence ?? "");
  const [relatedTaskId, setRelatedTaskId] = useState(session?.relatedTaskId ?? "");
  const [relatedTaskSearch, setRelatedTaskSearch] = useState(session?.relatedTaskSearch ?? "");
  const [relatedTasks, setRelatedTasks] = useState<TaskCard[]>();
  const [relatedTasksError, setRelatedTasksError] = useState("");
  const [relationshipKind, setRelationshipKind] = useState<
    "prerequisite" | "split_from" | "related"
  >(session?.relationshipKind ?? "related");
  const [readinessReasons, setReadinessReasons] = useState<
    Record<string, string>
  >(session?.readinessReasons ?? {});
  const [knowledgeDraft, setKnowledgeDraft] = useState<KnowledgeDraft | undefined>(() =>
    session?.knowledgeDraft && {
      ...session.knowledgeDraft,
      savedBodyMarkdown: session.knowledgeDraft.savedBodyMarkdown ?? session.knowledgeDraft.bodyMarkdown,
    },
  );
  const [knowledgeReviewDirty, setKnowledgeReviewDirty] = useState(session?.knowledgeReviewDirty ?? false);
  const [tab, setTab] = useState<DetailTab>(session?.tab ?? "work");
  const [knowledgeReviewMounted, setKnowledgeReviewMounted] = useState(session?.tab === "review");
  const [executionFocus, setExecutionFocus] = useState<{ sessionId: string; runId?: string }>();
  const [editing, setEditing] = useState(session?.editing ?? false);
  const workSessionDrafts = useRef(session?.workSessionDrafts ?? new Map<string, WorkSessionDraft>()).current;
  const [showCompletedChecklist, setShowCompletedChecklist] = useState(false);
  const [mutationBusy, setMutationBusy] = useState(false);
  const [lineage, setLineage] = useState<LineageSnapshot>();
  const [lineageExpanded, setLineageExpanded] = useState(Boolean(openJourney));
  const [lineageRetrying, setLineageRetrying] = useState(false);
  const lineageLoadSequence = useRef(0);
  const [closePrompt, setClosePrompt] = useState(false);
  const pendingLeave = useRef<(() => void) | undefined>(undefined);
  const panelRef = useRef<HTMLElement>(null);
  const workLogListRef = useRef<HTMLDivElement>(null);
  const workContextRef = useRef<HTMLElement>(null);
  const workLogScrollTop = useRef(session?.workLogScrollTop ?? 0);
  const workContextScrollTop = useRef(session?.workContextScrollTop ?? 0);
  useLayoutEffect(() => {
    if (!loaded || tab !== "work") return;
    if (workLogListRef.current) workLogListRef.current.scrollTop = workLogScrollTop.current;
    if (workContextRef.current) workContextRef.current.scrollTop = workContextScrollTop.current;
  }, [loaded, tab]);

  const knowledgeReviewRef = useRef<KnowledgeReviewPanelHandle>(null);
  const modalRef = useRef<HTMLDivElement>(null);
  const headingRef = useRef<HTMLHeadingElement>(null);
  const pendingTabFocus = useRef<string | undefined>(undefined);
  const focusInTab = (nextTab: DetailTab, selector: string) => {
    const proceed = () => {
      if (tab === nextTab) panelRef.current?.querySelector<HTMLElement>(selector)?.focus();
      else { pendingTabFocus.current = selector; setTab(nextTab); }
    };
    if (tab === "details" && nextTab !== tab && refinementRef.current) refinementRef.current.requestLeave(proceed);
    else proceed();
  };
  useLayoutEffect(() => {
    if (!pendingTabFocus.current) return;
    panelRef.current?.querySelector<HTMLElement>(pendingTabFocus.current)?.focus();
    pendingTabFocus.current = undefined;
  }, [tab]);
  useEffect(() => { if (initialRefinement) setTab("details"); }, [initialRefinement]);
  useEffect(() => { if (tab === "review") setKnowledgeReviewMounted(true); }, [tab]);
  const loadSequence = useRef(0);
  const currentTaskIdRef = useRef(taskId);
  currentTaskIdRef.current = taskId;
  useEffect(() => { currentTaskIdRef.current = taskId; return () => { currentTaskIdRef.current = ""; }; }, [taskId]);
  const mutationQueue = useRef<Promise<void>>(Promise.resolve());
  const mutationBusyRef = useRef(false);
  useEffect(() => {
    detailSessions.set(taskId, { detailState, entry, check, decision, attachment, comments, completionEvidence, relatedTaskId, relatedTaskSearch, relationshipKind, readinessReasons, knowledgeDraft, knowledgeReviewDirty, tab, editing, workSessionDrafts, scrollTop: restoredScroll.current ? panelRef.current?.scrollTop ?? 0 : initialScrollTop.current, workLogScrollTop: workLogScrollTop.current, workContextScrollTop: workContextScrollTop.current });
  }, [attachment, check, comments, completionEvidence, decision, detailSessions, detailState, editing, entry, knowledgeDraft, knowledgeReviewDirty, readinessReasons, relatedTaskId, relatedTaskSearch, relationshipKind, session?.scrollTop, tab, taskId, workSessionDrafts]);
  useEffect(() => {
    const panel = panelRef.current;
    if (loaded && panel && !restoredScroll.current) {
      panel.scrollTop = initialScrollTop.current;
      restoredScroll.current = true;
    }
    return () => {
      const current = detailSessions.get(taskId);
      if (current) current.scrollTop = panel?.scrollTop ?? current.scrollTop;
    };
  }, [detailSessions, loaded, taskId]);
  const load = useCallback(async () => {
    const sequence = ++loadSequence.current;
    try {
      const next = await taskClient.task(taskId);
      if (sequence === loadSequence.current) {
        setError("");
        setDetailState((current) => current ? mergeSnapshot(current, next) : baseline(next));
        const publication = next.publication;
        if (publication?.state === "draft" && publication.draftRevision && publication.contentHash && publication.bodyMarkdown) {
          const persistedDraft = {
            draftRevision: publication.draftRevision,
            bodyMarkdown: publication.bodyMarkdown,
            savedBodyMarkdown: publication.bodyMarkdown,
            contentHash: publication.contentHash,
            sourceHash: publication.sourceHash,
            state: publication.state,
            lineage: publication.lineage,
          };
          setKnowledgeDraft((current) => current ?? persistedDraft);
        }
        if (!hadSession.current) {
          setTab(initialRefinement || openJourney ? "details" : initialTab ?? (next.state === "completed" ? "review" : "work"));
          hadSession.current = true;
        }
      }
    } catch (e) {
      if (sequence === loadSequence.current)
        setError(String(e instanceof Error ? e.message : e));
    }
  }, [initialRefinement, initialTab, openJourney, taskId]);
  useEffect(() => {
    const sequences = loadSequence;
    void load();
    return () => { ++sequences.current; };
  }, [load, refreshKey]);
  const loadLineage = useCallback(async () => {
    const sequence = ++lineageLoadSequence.current;
    try { const next = await taskClient.lineage(taskId); if (sequence === lineageLoadSequence.current) setLineage(next); }
    catch (e) { setError(String(e instanceof Error ? e.message : e)); }
  }, [taskId]);
  useEffect(() => {
    if (!(lineageExpanded || tab === "review") || !detailState?.persisted) return;
    void loadLineage();
  }, [detailState?.persisted, displayLocale, lineageExpanded, loadLineage, refreshKey, tab]);
  useEffect(() => {
    if (openJourney && loaded) { setTab("details"); setLineageExpanded(true); }
  }, [loaded, openJourney]);
  useEffect(() => {
    const status = lineage?.journeyStatus?.status;
    if (!(lineageExpanded || tab === "review") || !["queued", "running", "retryable"].includes(status ?? "")) return;
    const timer = window.setTimeout(() => void loadLineage(), 700);
    return () => window.clearTimeout(timer);
  }, [lineage, lineageExpanded, loadLineage, tab]);
  useEffect(() => {
    let cancelled = false;
    setRelatedTasksError("");
    setRelatedTasks(undefined);
    void taskClient
      .workbench()
      .then((snapshot) => snapshot.categories
        .flatMap((category) => category.items)
        .filter((item): item is TaskCard => item.kind === "task" && item.id !== taskId)
        .map(localizedTask)
        .sort((left, right) => (right.lastUserActivityAt ?? "").localeCompare(left.lastUserActivityAt ?? "")))
      .then((tasks) => { if (!cancelled) setRelatedTasks(tasks); })
      .catch((cause) => {
        if (!cancelled) setRelatedTasksError(String(cause instanceof Error ? cause.message : cause));
      });
    return () => { cancelled = true; };
  }, [taskId]);
  const pendingWorkLogRefresh = useRef<{taskId:string; again:boolean; promise:Promise<void>} | undefined>(undefined);
  const refreshSessionWorkLog = useCallback((invalidate = false): Promise<void> => {
    if (currentTaskIdRef.current !== taskId) return Promise.resolve();
    const existing = pendingWorkLogRefresh.current;
    if (existing?.taskId === taskId) {
      if (invalidate) existing.again = true;
      return existing.promise;
    }
    const pending = {taskId, again:false, promise:Promise.resolve()};
    pendingWorkLogRefresh.current = pending;
    pending.promise = (async () => {
      try {
        do {
          pending.again = false;
          await load();
        } while (pending.again && currentTaskIdRef.current === taskId);
      } finally {
        if (pendingWorkLogRefresh.current === pending) pendingWorkLogRefresh.current = undefined;
      }
    })();
    return pending.promise;
  }, [load, taskId]);
  const invalidateSessionWorkLog = useCallback(() => { void refreshSessionWorkLog(true); }, [refreshSessionWorkLog]);
  const openSessionWorkLog = async (entryId: string) => {
    const expectedTask = taskId;
    await refreshSessionWorkLog();
    if (currentTaskIdRef.current === expectedTask) focusInTab("work", `#work-log-${entryId}`);
  };
  const workLogJobsPending = detailState?.persisted.workLog?.some(log =>
    [log.imageSummaryJob, log.translationJob].some(job =>
      ["queued", "running", "retryable"].includes(job?.status ?? ""))) ||
    (tab === "work" && (detailState?.persisted.workLogRefreshPending ||
      detailState?.persisted.workLog?.some(log =>
        ["queued", "running", "retryable"].includes(log.distillationJob?.status ?? "") ||
        ["queued", "running", "awaiting_response"].includes(log.execution?.status ?? ""))));
  useEffect(() => {
    if (!workLogJobsPending) return;
    let stopped = false;
    let timer: ReturnType<typeof setTimeout>;
    const poll = async () => {
      if (!mutationBusyRef.current) await refreshSessionWorkLog();
      if (!stopped) timer = setTimeout(() => void poll(), 1000);
    };
    timer = setTimeout(() => void poll(), 1000);
    return () => { stopped = true; clearTimeout(timer); };
  }, [workLogJobsPending, refreshSessionWorkLog, tab]);
  useEffect(() => {
    const refresh = () => { if (!mutationBusyRef.current) void load(); };
    window.addEventListener("llm-wiki:image-summary-updated", refresh);
    return () => window.removeEventListener("llm-wiki:image-summary-updated", refresh);
  }, [load]);
  useEffect(() => {
    if (!queueKnowledgeDraft) return;
    setKnowledgeDraft((current) => current?.draftRevision === queueKnowledgeDraft.draftRevision && current.contentHash === queueKnowledgeDraft.contentHash
      ? current
      : { ...queueKnowledgeDraft, savedBodyMarkdown: queueKnowledgeDraft.bodyMarkdown });
    setTab("review");
  }, [queueKnowledgeDraft]);
  useEffect(() => {
    if (queueImageSummary) setTab("work");
  }, [queueImageSummary]);
  useEffect(() => {
    if (!queueImageSummary || tab !== "work" || !loaded) return;
    const entry = [...(panelRef.current?.querySelectorAll<HTMLElement>("[data-work-log-entry]") ?? [])]
      .find(node => node.dataset.workLogEntry === queueImageSummary.entryId);
    entry?.focus();
  }, [queueImageSummary, tab, loaded]);
  const update = (operation: () => Promise<TaskAggregate>) => {
    if (mutationBusyRef.current) return Promise.resolve();
    mutationBusyRef.current = true;
    setMutationBusy(true);
    const pending = mutationQueue.current.then(async () => {
      await operation();
      await load();
      onChanged();
    });
    mutationQueue.current = pending.catch((e) => {
      setError(taskMoveError(e, text));
    });
    void pending
      .finally(() => {
        mutationBusyRef.current = false;
        setMutationBusy(false);
      })
      .catch(() => undefined);
    return pending;
  };
  const editDefinition = (field: DefinitionField, value: string) => {
    if (mutationBusyRef.current) return;
    setDetailState((current) => current && editDraft(current, field, value));
  };
  const requestTaskLeave = useCallback((proceed: () => void) => {
    if (mutationBusyRef.current) return;
    if (detailState?.dirty.size || knowledgeReviewDirty) {
      pendingLeave.current = proceed;
      setClosePrompt(true);
    } else proceed();
  }, [detailState, knowledgeReviewDirty]);
  const requestLeave = useCallback((proceed: () => void) => {
    requestTaskLeave(() => {
      if (refinementRef.current) refinementRef.current.requestLeave(proceed);
      else proceed();
    });
  }, [requestTaskLeave]);
  useImperativeHandle(ref, () => ({ requestLeave }), [requestLeave]);
  useModalInteraction(modalRef, 10, () => {
    if (mutationBusyRef.current) return;
    if (closePrompt) { pendingLeave.current = undefined; setClosePrompt(false); }
    else requestLeave(onClose);
  });
  useEffect(()=>{
    const expand=()=>{
      if(modalRef.current!==Array.from(document.querySelectorAll('[data-task-detail-modal="true"]')).at(-1))return;
      requestLeave(()=>{onClose();window.dispatchEvent(new Event('llm-wiki:expand-wiki-chat'));});
    };
    window.addEventListener('llm-wiki:request-wiki-expand',expand);
    return()=>window.removeEventListener('llm-wiki:request-wiki-expand',expand);
  },[requestLeave,onClose]);
  const finishLeave = () => {
    const proceed = pendingLeave.current;
    pendingLeave.current = undefined;
    setClosePrompt(false);
    proceed?.();
  };
  useEffect(() => {
    if (closePrompt) panelRef.current?.querySelector<HTMLButtonElement>("[data-control='task-draft-guard-save']")?.focus();
  }, [closePrompt]);
  useEffect(() => {
    if (loaded && !suppressInitialFocus && !panelRef.current?.closest(".view:not(.active)")) headingRef.current?.focus({ preventScroll: true });
  }, [loaded, suppressInitialFocus]);
  useEffect(() => {
    const root = document.documentElement;
    const body = document.body;
    if (detailScrollLock) detailScrollLock.count += 1;
    else {
      detailScrollLock = {
        count: 1,
        rootOverflow: root.style.overflow,
        bodyOverflow: body.style.overflow,
      };
      root.style.overflow = "hidden";
      body.style.overflow = "hidden";
    }
    return () => {
      const lock = detailScrollLock;
      if (!lock || --lock.count > 0) return;
      root.style.overflow = lock.rootOverflow;
      body.style.overflow = lock.bodyOverflow;
      detailScrollLock = undefined;
    };
  }, []);
  useEffect(()=>{
    if(!queueAIOrigin||!loaded)return;
    if(queueAIOrigin.sessionId){setExecutionFocus({sessionId:queueAIOrigin.sessionId});setTab("sessions");}
    else {setTab("review");setKnowledgeReviewMounted(true);}
  },[queueAIOrigin,loaded]);
  const focusedQueueResult = useRef<KnowledgeDraft | undefined>(undefined);
  useEffect(() => {
    if (!queueKnowledgeDraft || !loaded || tab !== "review"
        || knowledgeDraft?.draftRevision !== queueKnowledgeDraft.draftRevision
        || focusedQueueResult.current === queueKnowledgeDraft) return;
    const frame = requestAnimationFrame(() => {
      const panel = panelRef.current;
      const preview = panel?.querySelector<HTMLElement>(".knowledge-review");
      if (!panel || !preview) return;
      const headerHeight = panel.querySelector<HTMLElement>(".task-detail-header")?.offsetHeight ?? 0;
      panel.scrollTop += preview.getBoundingClientRect().top - panel.getBoundingClientRect().top - headerHeight - 12;
      preview.focus({ preventScroll: true });
      focusedQueueResult.current = queueKnowledgeDraft;
    });
    return () => cancelAnimationFrame(frame);
  }, [knowledgeDraft?.draftRevision, loaded, queueKnowledgeDraft, tab]);
  const encodeAttachment = async () => {
    if (!attachment) return undefined;
    const bytes = new Uint8Array(await attachment.arrayBuffer());
    let binary = "";
    bytes.forEach((byte) => {
      binary += String.fromCharCode(byte);
    });
    return {
      name: attachment.name,
      mediaType: attachment.type,
      data: btoa(binary),
    };
  };
  const createKnowledgeDraft = async () => {
    if (!task || task.state !== "completed") return;
    await taskClient.knowledgeDraft(task.id, revision);
  };
  const canonicalTask = detailState && { ...detailState.persisted, ...detailState.draft };
  const task = canonicalTask && (editing || detailState!.dirty.size ? canonicalTask : localizedTask(canonicalTask));
  const logLocale = displayLocale || navigator.language;
  const logs = task?.workLog;
  const logTimeZone = logs?.length ? Intl.DateTimeFormat().resolvedOptions().timeZone : undefined;
  const workLogTimeFormatter=useMemo(()=>new Intl.DateTimeFormat(logLocale,{dateStyle:"medium",timeStyle:"short",timeZone:logTimeZone}),[logLocale,logTimeZone]);
  const displayedWorkLogs = useMemo(() => orderedWorkLog(logs).map(log => ({log,timestamp:workLogTimestamp(log.createdAt,workLogTimeFormatter)})),[logs,workLogTimeFormatter]);
  const addWorkLog = () => {
    if (!task || (!entry.trim() && !attachment) || mutationBusyRef.current) return;
    void encodeAttachment()
      .then((file) =>
        update(() =>
          taskClient.workLog(task.id, revision, entry, file).then((next) => {
            setEntry("");
            setImageQueueError(next.imageSummaryQueueError ?? "");
            if (next.translationQueueError) setError(next.translationQueueError);
            setAttachment(undefined);
            return next;
          }),
        ),
      )
      .then(() => {
        if (currentTaskIdRef.current !== task.id) return;
        workLogScrollTop.current = 0;
        const current = detailSessions.get(taskId);
        if (current) current.workLogScrollTop = 0;
        requestAnimationFrame(() => {
          if (currentTaskIdRef.current === task.id && workLogListRef.current) workLogListRef.current.scrollTop = 0;
        });
      })
      .catch((e) => setError(String(e instanceof Error ? e.message : e)));
  };
  const saveDraft = async () => {
    if (!detailState || !detailState.dirty.size || detailState.conflicts.length || mutationBusyRef.current) return false;
    if (detailState.dirty.has("title") && !validTaskTitle(detailState.draft.title)) { setError(text.titleLengthError); return false; }
    mutationBusyRef.current = true;
    setMutationBusy(true);
    setError("");
    try {
      const patch = Object.fromEntries([...detailState.dirty].map((field) => [field, detailState.draft[field]]));
      const partial = await taskClient.revise(detailState.persisted.id, detailState.baseRevision, patch);
      acknowledgeSave(detailState, partial); // Validate before treating the write as acknowledged.
      setDetailState((current) => acknowledgeSave(detailState, partial, current?.persisted));
      // Invalidate pre-save GETs before performing the ordered refresh.
      const sequence = ++loadSequence.current;
      try {
        const refreshed = await taskClient.task(detailState.persisted.id);
        if (sequence === loadSequence.current) {
          setDetailState((current) => current && mergeSnapshot(current, refreshed));
        }
      } catch (refreshError) {
        setError(`${text.savedRefreshFailed} ${String(refreshError instanceof Error ? refreshError.message : refreshError)}`);
      }
      onChanged();
      return true;
    } catch (saveError) {
      setError(String(saveError instanceof Error ? saveError.message : saveError));
      // Fetch a comparison after stale revision failure; merge keeps dirty input
      // and the original base whenever a server edit overlaps it.
      if (String(saveError).includes("head_conflict")) await load();
      return false;
    } finally {
      mutationBusyRef.current = false;
      setMutationBusy(false);
    }
  };
  // The currently opened Task is context for the current conversation even
  // if the AI panel is closed. Closing it only releases the screen context.
  const contextTaskId=task?.id,contextTaskTitle=task?.title;
  useEffect(()=>{
    if(!contextTaskId)return;
    window.dispatchEvent(new CustomEvent("llm-wiki:task-context",{detail:{taskId:contextTaskId,taskTitle:contextTaskTitle,open:true}}));
  },[contextTaskId,contextTaskTitle]);
  useEffect(()=>{
    if(!contextTaskId)return;
    return()=>{window.dispatchEvent(new CustomEvent("llm-wiki:task-context",{detail:{taskId:contextTaskId,open:false}}));};
  },[contextTaskId]);
  const modal = (content: ReactNode) => createPortal(
    <div ref={modalRef} tabIndex={-1} className="task-detail-modal-layer" data-task-detail-modal="true" data-task-detail-id={contextTaskId??taskId} role={wikiPanelOpen?"dialog":undefined} aria-modal={wikiPanelOpen?true:undefined} aria-label={wikiPanelOpen?(task?.title??text.taskDetails):undefined}>
      <div className="task-detail-modal-backdrop" aria-hidden="true" />
      {content}
    </div>,
    document.body,
  );
  if (!task)
    return modal(
      <aside className="task-detail" role={wikiPanelOpen?"region":"dialog"} aria-modal={wikiPanelOpen?undefined:true} aria-label={text.taskDetails} aria-live="polite">
        <header><h2>{error || text.loading}</h2><button type="button" data-control="task-detail-close" aria-label={text.closeTaskDetail} onClick={onClose}>×</button></header>
        {error && <button type="button" data-control="task-detail-retry" onClick={() => void load()}>{text.retry}</button>}
      </aside>,
    );
  const revision = detailState.persisted.taskRevision;
  const definitions: Array<{ field: DefinitionField; label: string; control: string; value: string }> = [
    { field: "title", label: text.title, control: "task-revision-title", value: task.title },
    { field: "detail", label: text.detail, control: "task-revision-detail", value: task.detail ?? "" },
    { field: "outcome", label: text.outcome, control: "task-revision-outcome", value: task.outcome ?? "" },
    { field: "scope", label: text.scope, control: "task-revision-scope", value: task.scope ?? "" },
    { field: "nonGoals", label: text.nonGoals, control: "task-revision-non-goals", value: task.nonGoals ?? "" },
    { field: "validationCriteria", label: text.criteria, control: "task-revision-criteria", value: task.validationCriteria ?? "" },
  ];
  const taskDefinition = (<section className="task-panel task-definition-panel reference-aware-preview task-definition-fallback" data-control="task-definition-fallback">
        <h3>{text.previewTitle}</h3>
        <div className="task-definition-actions">
          <button type="button" disabled={task.state === "completed"} data-control="task-definition-edit" onClick={() => setEditing(true)} hidden={editing}>{text.edit}</button>
          {editing && <button type="button" data-control="task-definition-cancel" onClick={() => { setDetailState((current) => current && baseline(current.persisted)); setEditing(false); }}>{text.cancel}</button>}
        </div>
        {editing ? definitions.map(({ field, label, control, value }) => (
          <label key={field}>{label}<textarea disabled={task.state === "completed"} data-control={control} value={value} aria-label={label} aria-invalid={field === "title" && detailState.dirty.has("title") && !validTaskTitle(value)} onChange={(event) => editDefinition(field, event.target.value)} />{field === "title" && <small>{text.titleLengthError} ({taskTitleLength(value)}/70)</small>}</label>
        )) : (
          <dl className="task-definition-read">
            {definitions.filter(({ field, value }) => field !== "title" && value.trim()).map(({ field, label, value }) => <div key={field}><dt>{label}</dt><dd>{value}</dd></div>)}
          </dl>
        )}
        <button
          type="button"
          data-control="task-revision-save"
          hidden={!editing}
          disabled={task.state === "completed" || !editing || !detailState.dirty.size || detailState.conflicts.length > 0 || mutationBusy || (detailState.dirty.has("title") && !validTaskTitle(detailState.draft.title))}
          onClick={() => void saveDraft().then((saved) => saved && setEditing(false))}
        >
          {text.saveChanges}
        </button>
      </section>);
  const taskById = new Map((relatedTasks ?? []).map((candidate) => [candidate.id, candidate]));
  const taskSearch = relatedTaskSearch.trim().toLocaleLowerCase();
  const linkedTaskIds = new Set((task.relationships ?? []).map((link) => link.targetTaskId));
  const matchingRelatedTasks = (relatedTasks ?? []).filter((candidate) =>
    !linkedTaskIds.has(candidate.id) && (!taskSearch || [candidate.title, candidate.originCaptureText ?? ""]
      .some((value) => value.toLocaleLowerCase().includes(taskSearch))),
  );
  const selectedRelatedTask = taskById.get(relatedTaskId);
  const draftJourneySnapshot = knowledgeDraft?.lineage?.journey;
  const reviewJourney = draftJourneySnapshot?.journey;
  const visibleJourney = tab === "review" ? reviewJourney ?? lineage?.journey : lineage?.journey;
  const visibleModelStatus = tab === "review" && reviewJourney ? draftJourneySnapshot?.modelStatus : lineage?.modelStatus;
  const visibleModelError = tab === "review" && reviewJourney ? draftJourneySnapshot?.modelError : lineage?.modelError;
  const semanticProjection = tab === "review" ? undefined : lineage?.distillation;
  const semanticJourney = semanticProjection ? {
    events: semanticProjection.nodes.map((node) => ({ id: node.id, type: node.kind, detail: { title: node.detail.after || node.detail.result || node.topicKey || node.kind, summary: node.detail.reason, result: node.detail.result, changes: node.detail.before || node.detail.after ? [{ field: node.topicKey || node.kind, before: node.detail.before, after: node.detail.after }] : undefined, status: node.status, currentStatus: node.detail.currentStatus, sources: [...(node.detail.links ?? []), ...semanticProjection.result.claims.filter(claim => node.claimIds.includes(claim.id)).flatMap(claim => claim.sources)] } })),
    relationships: semanticProjection.relationships.filter(relationship => relationship.active).map((relationship) => ({ from: relationship.from, to: relationship.to, kind: relationship.kind as import("./TaskJourneyGraph").TaskJourneyRelationship["kind"], provenance: "inferred" as const, rationale: relationship.reason, evidence: relationship.sources.map(source => ({ eventId: source.id, quote: source.quote || source.locator })) })),
    titles: semanticProjection.nodes.map((node) => ({ id: node.id, title: node.detail.after || node.detail.result || node.topicKey || node.kind })),
    topicStates: semanticProjection.topicStates,
    freshness: semanticProjection.freshness,
  } : undefined;
  const lineageContent = semanticJourney || visibleJourney ? <>
    <TaskJourneyGraph journey={semanticJourney ?? visibleJourney!} />
    {semanticJourney && lineage?.recordedJourney && <details className="task-journey-recorded" data-control="task-journey-recorded"><summary>{displayLocale.startsWith("ko") ? "원본 이벤트 흐름" : "Recorded event trace"}</summary><TaskJourneyGraph journey={lineage.recordedJourney} /></details>}
    {visibleModelStatus === "fallback" && <p className="task-journey-empty" role="status">{text.journeyFallback}{visibleModelError ? ` ${visibleModelError}` : ""}</p>}
  </> : lineage?.journeyStatus && ["queued", "running", "retryable"].includes(lineage.journeyStatus.status ?? "")
    ? <p className="task-journey-empty" aria-live="polite">{text.lineagePreparing}</p>
    : lineage?.journeyStatus
      ? <div className="task-journey-empty" role="alert"><p>{lineage.journeyStatus.error || text.journeyFailed}</p>{lineage.journeyStatus.jobId && <button type="button" data-control="task-lineage-retry" disabled={lineageRetrying} onClick={() => { setLineageRetrying(true); void taskClient.retryJob(lineage.journeyStatus!.jobId!).then(loadLineage).catch((cause) => setError(String(cause instanceof Error ? cause.message : cause))).finally(() => setLineageRetrying(false)); }}>{text.retry}</button>}</div>
      : <p className="task-journey-empty" aria-live="polite">{text.loading}</p>;
  return modal(
    <>
    <aside
      ref={panelRef}
      className="task-detail"
      role={wikiPanelOpen?"region":"dialog"}
      aria-modal={wikiPanelOpen?undefined:true}
      aria-label={task.title}
      data-task-state={task.state}
      data-task-revision={revision}
      aria-busy={mutationBusy}
      inert={mutationBusy || Boolean(imagePreview)}
      onScroll={(event) => { const current = detailSessions.get(taskId); if (current && restoredScroll.current) current.scrollTop = event.currentTarget.scrollTop; }}
    >
      <div className="task-detail-header"><header>
        <div>
          <small>
            {task.state === "on_hold" ? text.onHold : task.state === "completed"
              ? text.completed
              : task.state === "in_progress"
                ? text.inProgress
                : text.ready}
          </small>
          <h2 ref={headingRef} tabIndex={-1} title={task.title}><ContentRevisionTransition as="span" cause={application?.taskId === task.id && application.revision === revision ? application.cause : undefined} entityKey={`task-detail:${task.id}`} revision={revision} variant="title">{task.title}</ContentRevisionTransition></h2>
          {tab !== "work" && <p className="task-goal" title={task.outcome}>{task.outcome || text.goalMissing}</p>}
        </div>
        <div className="task-detail-chat-actions"><button type="button" className="task-wiki-chat-button" data-control="task-wiki-chat" aria-label="Wiki AI" aria-expanded={wikiPanelOpen} aria-controls={wikiPanelOpen?"wiki-ai-side-panel":undefined} onClick={()=>window.dispatchEvent(new CustomEvent("llm-wiki:popup-task-chat",{detail:{taskId:task.id,taskTitle:task.title}}))}>✦ Wiki AI</button>
        <button type="button" data-control="task-detail-close" aria-label={text.closeTaskDetail} onClick={() => requestLeave(onClose)}>
          <span aria-hidden="true">×</span><span className="task-detail-back">{text.back}</span>
        </button></div>
      </header>
      {task.refinedRevision && <p className="refined-status">{text.refined} {task.refinedRevision}</p>}
      {task.hierarchy && (task.hierarchy.parent || task.hierarchy.children.length > 0) && <details className="task-hierarchy-summary" data-control="task-hierarchy-details">
        <summary>{text.boundaryContext}</summary>
        {task.hierarchy.parent && <p>{text.parentTask}: <button type="button" data-control="task-parent-open" onClick={() => onOpenTask?.(task.hierarchy!.parent!.id)}>{task.hierarchy.parent.title}</button></p>}
        {[...task.hierarchy.siblings,...task.hierarchy.children].map(related => <p key={related.id}>
          {related.parentTaskId === task.id || task.hierarchy!.children.some(child => child.id === related.id) ? text.subtask : text.siblingTasks}: <button type="button" data-control="task-family-open" onClick={() => onOpenTask?.(related.id)}>{related.title}</button>
        </p>)}
        <p>{text.subtaskHint}</p>
      </details>}
      <nav className="task-detail-tabs" aria-label={text.taskDetails} role="tablist" onKeyDown={(event) => {
        const tabs: DetailTab[] = ["work", "sessions", "details", "review"];
        const current = tabs.indexOf(tab);
        const next = event.key === "Home" ? 0 : event.key === "End" ? tabs.length - 1 : event.key === "ArrowRight" ? (current + 1) % tabs.length : event.key === "ArrowLeft" ? (current + tabs.length - 1) % tabs.length : -1;
        if (next >= 0) { event.preventDefault(); if (tabs[next] === "work") void refreshSessionWorkLog(); focusInTab(tabs[next], `[data-control="task-detail-tab-${tabs[next]}"]`); }
      }}>
        <button id="task-detail-tab-work" type="button" role="tab" tabIndex={tab === "work" ? 0 : -1} data-control="task-detail-tab-work" aria-controls="task-tab-work" aria-selected={tab === "work"} onClick={() => { void refreshSessionWorkLog(); focusInTab("work", "[data-control=task-detail-tab-work]"); }}>{text.work}</button>
        <button id="task-detail-tab-sessions" type="button" role="tab" tabIndex={tab === "sessions" ? 0 : -1} data-control="task-detail-tab-sessions" aria-controls="task-tab-sessions" aria-selected={tab === "sessions"} onClick={() => focusInTab("sessions", "[data-control=task-detail-tab-sessions]")}>{text.workSessionsTab}</button>
        <button id="task-detail-tab-details" type="button" role="tab" tabIndex={tab === "details" ? 0 : -1} data-control="task-detail-tab-details" aria-controls="task-tab-details" aria-selected={tab === "details"} onClick={() => focusInTab("details", "[data-control=task-detail-tab-details]")}>{text.refine}</button>
        <button id="task-detail-tab-review" type="button" role="tab" tabIndex={tab === "review" ? 0 : -1} data-control="task-detail-tab-review" aria-controls="task-tab-review" aria-selected={tab === "review"} onClick={() => focusInTab("review", "[data-control=task-detail-tab-review]")}>{text.reviewTab}</button>
      </nav></div>
      {error && <p role="alert">{error}</p>}
      {detailState.conflicts.length > 0 && (
        <section className="task-draft-conflict" role="alert">
          <p>{text.draftConflict}</p>
          {detailState.conflicts.map((field) => (
            <div key={field}>
              <strong>{{ title: text.title, detail: text.detail, outcome: text.outcome, scope: text.scope, nonGoals: text.nonGoals, validationCriteria: text.criteria }[field]}</strong>
              <p>{text.latestValue}: <span>{definitionOf(detailState.persisted)[field]}</span></p>
              <p>{text.editedValue}: <span>{detailState.draft[field]}</span></p>
            </div>
          ))}
          <button type="button" data-control="task-draft-keep-mine" onClick={() => setDetailState((current) => current && keepEdits(current))}>{text.keepMyEdits}</button>
          <button type="button" data-control="task-draft-use-latest" onClick={() => setDetailState((current) => current && baseline(current.persisted))}>{text.useLatestVersion}</button>
        </section>
      )}
      {closePrompt && (
        <section className="task-draft-guard" role="alertdialog" aria-label={text.unsavedTaskChanges}>
          <p>{text.saveBeforeClosing}</p>
          <button type="button" data-control="task-draft-guard-save" disabled={mutationBusy || detailState.conflicts.length > 0} onClick={() => {
            void (async () => {
              const taskSaved = detailState.dirty.size ? await saveDraft() : true;
              const knowledgeSaved = knowledgeReviewDirty ? await knowledgeReviewRef.current?.save() ?? false : true;
              if (taskSaved && knowledgeSaved) finishLeave();
            })();
          }}>{text.guardSave}</button>
          <button type="button" data-control="task-draft-guard-discard" disabled={mutationBusy} onClick={() => { setDetailState((current) => { if (!current) return current; const reset = baseline(current.persisted); const cached = detailSessions.get(taskId); if (cached) detailSessions.set(taskId, { ...cached, detailState: reset, editing: false, knowledgeReviewDirty: false }); return reset; }); knowledgeReviewRef.current?.discard(); setKnowledgeReviewDirty(false); setEditing(false); finishLeave(); }}>{text.discard}</button>
          <button type="button" data-control="task-draft-guard-keep-editing" disabled={mutationBusy} onClick={() => { pendingLeave.current = undefined; setClosePrompt(false); if (knowledgeReviewDirty) knowledgeReviewRef.current?.focus(); else headingRef.current?.focus(); }}>{text.keepEditing}</button>
        </section>
      )}
      <section className="task-actions">
        {task.state === "task" && (
          <button
            type="button"
            data-control="task-transition-start"
            className="primary"
            onClick={() =>
              void update(() =>
                taskClient.transition(task.id, revision, "in_progress"),
              )
            }
          >
            {text.start}
          </button>
        )}
        {task.state === "in_progress" && (
          <button
            type="button"
            data-control="task-transition-complete-focus"
            className="primary"
            aria-label={text.addCompletionEvidence}
            onClick={() => focusInTab("review", "#task-completion-evidence")}
          >
          {text.reviewCompletion}
          </button>
        )}
        {task.state === "completed" && (
          <button
            type="button"
            data-control="task-transition-reopen"
            onClick={() =>
              void update(() =>
                taskClient.transition(task.id, revision, "reopen"),
              )
            }
          >
            {text.reopen}
          </button>
        )}
        <ItemActionsMenu title={task.title} state={task.state} activeExecution={task.hasActiveExecution} busy={mutationBusy} onMove={to => { void update(() => taskClient.transition(task.id, revision, to)).catch(() => undefined); }} onDelete={onRequestDelete ? () => onRequestDelete(task.title) : undefined} />
      </section>
      {!!task.stateTransitions?.length && <details className="task-state-history" data-control="task-state-history"><summary>{text.transitionHistory}</summary><ol>{task.stateTransitions.map((entry, index) => <li key={index}><time>{entry.createdAt}</time> · {entry.action === 'backlog' ? text.executionBacklog : entry.action === 'on_hold' ? text.hold : entry.action === 'resume' ? text.resumeTask : entry.action === 'reopen' ? text.reopen : entry.to === 'completed' ? text.completed : text.inProgress}{entry.reason && ` · ${entry.reason}`}</li>)}</ol></details>}
      <div id="task-tab-sessions" aria-labelledby="task-detail-tab-sessions" className="task-tab-panel" role="tabpanel" data-task-tab="sessions" hidden={tab !== "sessions"}>
        {tab === "sessions" && <TaskWorkSessions task={task} draftStore={workSessionDrafts} focusExecution={executionFocus} onWorkLogChanged={invalidateSessionWorkLog} onOpenWorkLog={(entryId) => void openSessionWorkLog(entryId)} />}
      </div>
      <div id="task-tab-details" aria-labelledby="task-detail-tab-details" className="task-tab-panel" role="tabpanel" data-task-tab="details" hidden={tab !== "details"}>
      {(tab === "details") && <RefinementPanel
        readOnly={task.state === "completed"} embedded ref={refinementRef} kind="task" subjectId={task.id}
        taskDefinition={taskDefinition} taskDefinitionEditing={editing || Boolean(detailState.dirty.size)}
        messageDrafts={messageDrafts ?? refinementMessages.current} imageDrafts={imageDrafts ?? refinementImages.current}
        onClose={() => requestLeave(onClose)}
        onApplied={(event) => {
          if (event?.task) {
            const applied = event.task;
            ++loadSequence.current;
            setDetailState(current => {
              if (!current || applied.id !== taskId || applied.taskRevision <= current.persisted.taskRevision) return current;
              return mergeSnapshot(current, { ...current.persisted, ...applied, contentVersions: undefined });
            });
          }
          if (event) onTaskApplication?.(event);
          setTab("work"); onChanged(); void load();
        }}
      />}

      </div>
      <div id="task-tab-work" aria-labelledby="task-detail-tab-work" className="task-tab-panel" role="tabpanel" data-task-tab="work" hidden={tab !== "work"}>
        <div className="task-work-layout">
          <aside className="task-work-context" ref={workContextRef} tabIndex={0} aria-label={text.currentTask}
            onScroll={event => {
              if (tab !== "work") return;
              workContextScrollTop.current = event.currentTarget.scrollTop;
              const current = detailSessions.get(taskId);
              if (current) current.workContextScrollTop = workContextScrollTop.current;
            }}>
            {tab === "work" && <details open className="task-panel task-work-definition" data-control="task-work-definition">
              <summary>{text.currentTask}</summary>
              {definitions.some(({ field, value }) => field !== "title" && value.trim()) ? (
                <dl className="task-definition-read" tabIndex={0} aria-label={text.currentTask}>
                  {definitions.filter(({ field, value }) => field !== "title" && value.trim()).map(({ field, label, value }) => (
                    <div key={field}><dt>{label}</dt><dd><KnowledgeMarkdown fragment>{value}</KnowledgeMarkdown></dd></div>
                  ))}
                </dl>
              ) : <p className="region-empty">{text.noTaskDefinition}</p>}
            </details>}
      <section className="task-panel task-work-checklist">
        <header><h3>{text.checklist}</h3><small>{task.checklist?.filter((item) => item.checked).length ?? 0} / {task.checklist?.length ?? 0}</small></header>
        {task.checklist?.filter((item) => showCompletedChecklist || !item.checked).slice(0, showCompletedChecklist ? undefined : 5).map((item) => (
          <label key={item.id}>
            <input
              type="checkbox"
              disabled={task.state === "completed"} data-control="task-checklist-toggle"
              data-record-id={item.id}
              checked={item.checked}
              onChange={(event) => {
                const checked = event.currentTarget.checked;
                void update(() =>
                  taskClient.updateChecklist(
                    task.id,
                    revision,
                    item.id,
                    checked,
                    item.body,
                  ),
                );
              }}
            />
            {item.body}
          </label>
        ))}
        {(task.checklist?.some((item) => item.checked) || (task.checklist?.length ?? 0) > 5) && <button type="button" data-control="task-checklist-completed-toggle" aria-expanded={showCompletedChecklist} onClick={() => setShowCompletedChecklist((shown) => !shown)}>{(task.checklist?.length ?? 0) > 5 ? showCompletedChecklist ? text.collapseChecklist : text.showAllChecklist : showCompletedChecklist ? text.hideCompleted : text.showCompleted}</button>}
        <div className="inline-form">
          <input
            disabled={task.state === "completed"} data-control="task-checklist-text"
            aria-label={text.checklistItem}
            value={check}
            onChange={(event) => setCheck(event.target.value)}
            onKeyDown={(event) => {
              if (event.key === "Enter" && !event.nativeEvent.isComposing && event.nativeEvent.keyCode !== 229) {
                event.preventDefault();
                (event.currentTarget.nextElementSibling as HTMLButtonElement | null)?.click();
              }
            }}
          />
          <button
            type="button"
            data-control="task-checklist-add"
            disabled={task.state === "completed" || !check.trim()}
            onClick={() =>
              void update(() =>
                taskClient.checklist(task.id, revision, check).then((next) => {
                  setCheck("");
                  return next;
                }),
              )
            }
          >
            {text.add}
          </button>
        </div>
      </section>
      <details className="task-panel" data-control="task-decisions-details">
        <summary>{text.decisions}</summary>
        <div className="inline-form">
          <input
            disabled={task.state === "completed"} data-control="task-decision-text"
            aria-label={text.decisionEntry}
            value={decision}
            onChange={(event) => setDecision(event.target.value)}
          />
          <button
            type="button"
            data-control="task-decision-add"
            disabled={task.state === "completed" || !decision.trim()}
            onClick={() =>
              void update(() =>
                taskClient
                  .decision(task.id, revision, decision)
                  .then((next) => {
                    setDecision("");
                    return next;
                  }),
              )
            }
          >
            {text.add}
          </button>
        </div>
        {task.decisions?.map((item) => (
          <p key={item.id}>{item.body ?? item.kind}</p>
        ))}
      </details>
          </aside>
          <div className="task-work-main">
      <section className="task-panel task-work-log">
        <h3>{text.worklog}</h3>
        <div className="task-work-log-composer">
        <textarea
          disabled={task.state === "completed"} data-control="task-worklog-text"
          aria-label={text.worklogEntry}
          value={entry}
          onChange={(event) => setEntry(event.target.value)}
          onPaste={(event) => {
            const imageItem = [...event.clipboardData.items].find((item) => item.type.startsWith("image/"));
            const pastedImage = imageItem?.getAsFile() ?? Array.from(event.clipboardData.files ?? []).find((file) => file.type.startsWith("image/"));
            if (pastedImage) {
              event.preventDefault();
              setAttachment(pastedImage);
            }
          }}
          onKeyDown={(event) => {
            if (event.key === "Enter" && !event.shiftKey && !event.nativeEvent.isComposing) {
              event.preventDefault();
              addWorkLog();
            }
          }}
        />
        <div className="task-work-log-composer-actions">
        <input
          disabled={task.state === "completed"} data-control="task-worklog-file"
          aria-label={text.attach}
          type="file"
          onChange={(event) => setAttachment(event.currentTarget.files?.[0])}
        />
        <button
          type="button"
          data-control="task-worklog-add"
          disabled={task.state === "completed" || !entry.trim() && !attachment}
          onClick={addWorkLog}
        >
          {text.add}
        </button>
        </div>
        {attachment && <p className="task-attachment-name">{text.attach}: {attachment.name}</p>}
        {imageQueueError && <p role="alert">{text.imageSummaryFailed} {imageQueueError}</p>}
        </div>
        <div className="task-work-log-list" ref={workLogListRef} tabIndex={0} role="region" aria-label={text.workLogEntries}
          onScroll={event => {
            if (tab !== "work") return;
            workLogScrollTop.current = event.currentTarget.scrollTop;
            const current = detailSessions.get(taskId);
            if (current) current.workLogScrollTop = workLogScrollTop.current;
          }}>
        {displayedWorkLogs.map(({ log, timestamp }) => (
          <article className="log-entry" id={`work-log-${log.id}`} key={log.id} data-work-log-entry={log.id} tabIndex={-1}>
            <WorkLogText kind="worklog" dateTime={log.createdAt} timestamp={timestamp} body={log.execution?.reportExcerpt||log.body||""} displayBody={log.bodyVersions?.[document.documentElement.lang.startsWith("ko") ? "ko" : "en"]?.body || log.body || ""} renderBody={!log.distillation&&!log.execution} editable={task.state!=="completed"&&!log.execution} allowEmpty={!!log.attachment} busy={mutationBusy} onChange={(expected,body)=>update(async()=>{await taskClient.editWorkLog(task.id,log.id,task.taskRevision,expected,body);return task;})}/>
            <WorkLogDistillation projection={log.distillation} execution={log.execution} busy={mutationBusy} onRetry={() => { void update(async () => { await taskClient.repairDistillation(task.id, "retry failed Distillation", log.execution?.runId); return task; }).catch(() => undefined); }} onRepair={() => { void update(async () => { await taskClient.repairDistillation(task.id, "repair requested by user", log.execution?.runId); return task; }).catch(() => undefined); }} onOpenOriginal={() => { if (log.execution) { setExecutionFocus({ sessionId: log.execution.sessionId, runId: log.execution.runId }); focusInTab("sessions", "[data-control=task-execution-heading]"); } }} />
            {log.execution && <WorkLogExecutionDetails
              summary={displayLocale.startsWith("ko") ? "원본 실행 기록과 증거" : "Original execution and evidence"}
              execution={log.execution}
              renderEvidence={execution => {
                const status = { queued: text.executionQueued, running: text.executionRunning, awaiting_response: text.executionAwaitingResponse, succeeded: text.executionSucceeded, failed: text.executionFailed, cancelled: text.executionCancelled, interrupted: text.executionInterrupted, needs_attention: text.executionNeedsAttention }[execution.status];
                return <>
              <section className="work-log-execution-summary">
              <p><strong>Codex · {status}</strong></p>
              <p><small>{text.executionModel}: {execution.model}</small></p>
              {execution.reportExcerpt ? <section><h4>{text.executionModelReport}</h4><KnowledgeMarkdown fragment>{execution.reportExcerpt}</KnowledgeMarkdown></section> : ["succeeded", "failed", "cancelled", "interrupted", "needs_attention"].includes(execution.status) && <p>{text.executionReportUnavailable}</p>}
              </section>
              <p className="work-log-execution-sync"><strong>{text.executionWorkLogSync}:</strong> {execution.syncState === "synced" ? text.executionWorkLogSynced : execution.syncState === "failed" ? text.executionWorkLogFailed : text.executionWorkLogPending}</p>
              {execution.evidence.length > 0 && <section><h4>{text.executionObservedEvidence}</h4><ul>{execution.evidence.map((evidence) => <li key={evidence.id}>{evidence.label}: {evidence.summary}</li>)}</ul></section>}
              {execution.artifacts.length > 0 && <section><h4>{text.executionArtifacts}</h4><ul>{execution.artifacts.map((artifact) => <li key={artifact}>{artifact}</li>)}</ul></section>}
              {execution.limitations.length > 0 && <section><h4>{text.executionLimitations}</h4><ul>{execution.limitations.map((limitation) => <li key={limitation}>{limitation}</li>)}</ul></section>}
              <button type="button" data-control="task-worklog-execution-open" onClick={() => { setExecutionFocus({ sessionId: execution.sessionId, runId: execution.runId }); focusInTab("sessions", "[data-control=task-execution-heading]"); }}>{text.openExecution}</button>
                </>;
              }}
            />}
            {log.attachment && (
              <small>{log.attachment.name ?? log.attachment.mediaType}</small>
            )}
            {log.attachment?.mediaType?.startsWith("image/") && log.attachment.data && (
              <button type="button" className="task-worklog-image-thumbnail" data-control="task-worklog-image-open"
                aria-label={`${text.openFullImage}: ${log.attachment.name || log.attachment.mediaType}`}
                onClick={event => setImagePreview({
                  src: `data:${log.attachment!.mediaType};base64,${log.attachment!.data}`,
                  name: log.attachment!.name || log.attachment!.mediaType!,
                  opener: event.currentTarget,
                })}>
                <img
                  className="work-log-image"
                  src={`data:${log.attachment.mediaType};base64,${log.attachment.data}`}
                  alt={log.attachment.name || log.attachment.mediaType}
                />
              </button>
            )}
            {(log.imageSummaryVersions?.[document.documentElement.lang.startsWith("ko") ? "ko" : "en"]?.image_summary || log.imageSummary) && (
              <section className="work-log-image-summary" aria-label={text.imageSummary}>
                <small>{text.imageSummary}</small>
                <KnowledgeMarkdown fragment>{log.imageSummaryVersions?.[document.documentElement.lang.startsWith("ko") ? "ko" : "en"]?.image_summary || log.imageSummary || ""}</KnowledgeMarkdown>
              </section>
            )}
            {log.attachment?.mediaType?.startsWith("image/") && log.attachment.data && (
              <div>
                {["queued", "running", "retryable"].includes(log.imageSummaryJob?.status ?? "") ? (
                  <p role="status">{text.imageSummaryPending}</p>
                ) : (!log.imageSummaryVersions?.ko?.image_summary || !log.imageSummaryVersions?.en?.image_summary) && (
                  <>
                    {log.imageSummaryJob && ["failed", "cancelled", "stale"].includes(log.imageSummaryJob.status) && <p>{text.imageSummaryFailed}</p>}
                    <button type="button" data-control="task-image-summary" data-record-id={log.id} disabled={task.state === "completed" || mutationBusy} onClick={() => {
                      void update(async () => {
                        await taskClient.summarizeImage(log.id);
                        return task;
                      }).catch(() => undefined);
                    }}>{text.summarizeImage}</button>
                  </>
                )}
              </div>
            )}
            {log.comments?.map((comment) => (
              <div className="comment" key={comment.id}>
                <WorkLogText kind="comment" dateTime={comment.createdAt} timestamp={workLogTimestamp(comment.createdAt,workLogTimeFormatter)} body={comment.body} editable={task.state!=="completed"} busy={mutationBusy} onChange={(expected,body)=>update(async()=>{await taskClient.editWorkLog(task.id,log.id,task.taskRevision,expected,body,comment.id);return task;})}/>
              </div>
            ))}
            <div className="inline-form">
              <textarea rows={2}
                disabled={task.state === "completed"} data-control="task-comment-text"
                data-record-id={log.id}
                aria-label={`${text.comment} ${log.id}`}
                value={comments[log.id] ?? ""}
                onChange={(event) =>
                  setComments({ ...comments, [log.id]: event.target.value })
                }
                onKeyDown={(event) => {
                  if (event.key === "Enter" && !event.shiftKey && !event.nativeEvent.isComposing && event.nativeEvent.keyCode !== 229) {
                    event.preventDefault();
                    (event.currentTarget.nextElementSibling as HTMLButtonElement | null)?.click();
                  }
                }}
              />
              <button
                type="button"
                data-control="task-comment-add"
                data-record-id={log.id}
                disabled={task.state === "completed" || !(comments[log.id] ?? "").trim()}
                onClick={() =>
                  void taskClient
                    .comment(log.id, comments[log.id])
                    .then(() => {
                      setComments({ ...comments, [log.id]: "" });
                      return load();
                    })
                    .catch((error) =>
                      setError(
                        String(error instanceof Error ? error.message : error),
                      ),
                    )
                }
              >
                {text.comment}
              </button>
            </div>
          </article>
        ))}
        {!task.workLog?.length && <p className="region-empty">{text.noWorkLog}</p>}
        </div>
      </section>

          </div>
        </div>
      </div>
      <div className="task-tab-panel" data-task-tab="details" hidden={tab !== "details"}>
      <section className="task-panel">
        <h3>{text.readiness}</h3>
        {task.readinessEntries?.map((item) => (
          <article key={item.key}>
            <strong>
              {{
                outcome: text.readinessOutcome,
                scope: text.readinessScope,
                validationCriteria: text.readinessCriteria,
                prerequisites: text.readinessPrerequisites,
              }[item.key] ?? item.key}
            </strong>
            <span>
              {{
                resolved: text.statusResolved,
                missing: text.statusMissing,
                not_applicable: text.statusNotApplicable,
              }[item.status]}
            </span>
            {item.reason && <p>{item.key === "prerequisites" && item.status === "resolved" && item.reason === "No explicit prerequisite" ? text.noExplicitPrerequisite : item.reason}</p>}
            {item.status === "missing" && (
              <div className="inline-form">
                <input
                  disabled={task.state === "completed"} data-control="task-readiness-reason"
                  data-record-id={item.key}
                  aria-label={`${{ outcome: text.readinessOutcome, scope: text.readinessScope, validationCriteria: text.readinessCriteria, prerequisites: text.readinessPrerequisites }[item.key] ?? item.key} ${text.readinessReason}`}
                  value={readinessReasons[item.key] ?? ""}
                  onChange={(event) =>
                    setReadinessReasons({
                      ...readinessReasons,
                      [item.key]: event.target.value,
                    })
                  }
                />
                <button
                  type="button"
                  data-control="task-readiness-not-applicable"
                  data-record-id={item.key}
                  disabled={task.state === "completed" || !(readinessReasons[item.key] ?? "").trim()}
                  onClick={() =>
                    void update(() =>
                      taskClient.readinessDecision(
                        task.id,
                        revision,
                        item.key,
                        readinessReasons[item.key],
                      ),
                    )
                  }
                >
                  {text.notApplicable}
                </button>
              </div>
            )}
          </article>
        ))}
      </section>
      </div>
      <div className="task-tab-panel" data-task-tab="details" hidden={tab !== "details"}>
      <section className="task-panel task-relationships-panel">
        <h3>{text.relationships}</h3>
        {task.relationships?.map((link) => (
          <p key={link.id}>
            <button type="button" className="task-connection-open" data-control="task-relationship-open" data-record-id={link.targetTaskId} onClick={() => onOpenTask?.(link.targetTaskId)}>
              {taskById.get(link.targetTaskId)?.title ?? text.connectedTaskUnavailable}
            </button>
            <span> · {{ related: text.related, prerequisite: text.prerequisite, split_from: text.splitFrom }[link.kind]}</span>
            <button
              type="button"
              disabled={task.state === "completed"} data-control="task-relationship-unlink"
              data-record-id={link.id}
              onClick={() =>
                void update(() =>
                  taskClient.unlinkRelationship(task.id, link.id, revision),
                )
              }
            >
              {text.unlink}
            </button>
          </p>
        ))}
        <details className="connection-details" data-control="task-connection-details">
          <summary>{text.connectionDetails}</summary>
          <p className="connection-hint">{text.connectionPickerHint}</p>
          <label className="task-connection-search">
            <span>{text.searchTasks}</span>
            <input
              disabled={task.state === "completed"} data-control="task-relationship-search"
              aria-label={text.searchTasks}
              placeholder={text.searchTasksPlaceholder}
              value={relatedTaskSearch}
              onChange={(event) => setRelatedTaskSearch(event.target.value)}
            />
          </label>
          {relatedTasksError && <p className="connection-picker-error" role="alert">{text.taskSearchFailed}: {relatedTasksError}</p>}
          {!relatedTasks && !relatedTasksError && <p className="connection-picker-status">{text.loadingTasks}</p>}
          {relatedTasks && <div className="task-connection-results" role="group" aria-label={text.recentTasks}>
            <p className="connection-picker-heading">{taskSearch ? text.searchResults : text.recentTasks}</p>
            {matchingRelatedTasks.map((candidate) => (
              <button
                key={candidate.id}
                type="button"
                aria-pressed={candidate.id === relatedTaskId}
                disabled={task.state === "completed" || candidate.state === "completed"} data-control="task-relationship-select"
                data-record-id={candidate.id}
                onClick={() => setRelatedTaskId(candidate.id)}
              >
                <strong>{candidate.title}</strong>
                <small>{candidate.state === "on_hold" ? text.onHold : candidate.state === "completed" ? text.completed : candidate.state === "in_progress" ? text.inProgress : text.ready}</small>
              </button>
            ))}
            {!matchingRelatedTasks.length && <p className="connection-picker-status">{text.noMatchingTasks}</p>}
          </div>}
          <div className="inline-form task-connection-actions">
            <select
              disabled={task.state === "completed"} data-control="task-relationship-kind"
              aria-label={text.relationshipKind}
              value={relationshipKind}
              onChange={(event) =>
                setRelationshipKind(event.target.value as typeof relationshipKind)
              }
            >
              <option value="related">{text.related}</option>
              <option value="prerequisite">{text.prerequisite}</option>
              <option value="split_from">{text.splitFrom}</option>
            </select>
            <button
              type="button"
              data-control="task-relationship-link"
              disabled={task.state === "completed" || !relatedTaskId.trim()}
              onClick={() =>
                void update(() =>
                  taskClient.relationship(
                    task.id,
                    revision,
                    relatedTaskId,
                    relationshipKind,
                  ),
                )
              }
            >
              {text.linkTask}
            </button>
          </div>
          {selectedRelatedTask && <p className="connection-selected">{text.selectedTask}: <strong>{selectedRelatedTask.title}</strong></p>}
        </details>
      </section>
      </div>
      {stopCompletion && <StopAndCompleteDialog taskId={task.id} revision={revision} title={task.title} evidence={completionEvidence} onClose={() => setStopCompletion(false)} onComplete={() => { setStopCompletion(false); void load(); onChanged(); }} />}
      <div id="task-tab-review" aria-labelledby="task-detail-tab-review" role="tabpanel" className="task-tab-panel" data-task-tab="review" hidden={tab !== "review"}>
      <section className="task-panel" hidden={Boolean(task.completion)}>
        <h3>{text.completion}</h3>
        {task.completion ? (
          <p>{task.completion.evidence ?? task.completion.report}</p>
        ) : (
          <>
            <p>{text.completionHint}</p>
            <textarea
              id="task-completion-evidence"
              data-control="task-completion-evidence"
              aria-label={text.completionEvidence}
              value={completionEvidence}
              onChange={(event) => setCompletionEvidence(event.target.value)}
              placeholder={text.completionPlaceholder}
            />
            <button
              type="button"
              data-control="task-completion-complete"
              disabled={
                task.state !== "in_progress" || !completionEvidence.trim()
              }
              onClick={() =>
                void update(() =>
                  taskClient.complete(task.id, revision, completionEvidence).catch(cause => {
                    if (String(cause).includes("active_task_execution") || String(cause).includes("completion_pending")) setStopCompletion(true);
                    else throw cause;
                    return task;
                  }),
                )
              }
            >
              {text.complete}
            </button>
          </>
        )}
      </section>
      {knowledgeReviewMounted && <KnowledgeReviewPanel
        ref={knowledgeReviewRef}
        taskId={task.id}
        completed={task.state === "completed"}
        refreshKey={`${refreshKey ?? 0}:${queueKnowledgeDraft?.draftRevision ?? 0}`}
        preferredRevision={queueAIOrigin?.revision ?? queueKnowledgeDraft?.draftRevision}
        preferredTurnId={queueAIOrigin?.turnId}
        onGenerate={createKnowledgeDraft}
        onDirtyChange={setKnowledgeReviewDirty}
        onPrepareArchive={onPrepareKnowledgeArchive}
        onOrganizeArchive={onOrganizeKnowledgeArchive}
        onPublishArchive={onPublishKnowledgeArchive}
        onArchiveStatus={onKnowledgeArchiveStatus}
        onRetryArchive={onRetryKnowledgeArchive}
        onRecoverArchive={onRecoverKnowledgeArchive}
      />}
      </div>
      <div className="task-tab-panel" data-task-tab="details" hidden={tab !== "details"}>
      {task.originCapture && <details className="task-panel" data-control="task-origin-capture">
        <summary>{text.originalCapture}</summary>
        <p style={{ whiteSpace: "pre-wrap", overflowWrap: "anywhere" }}>{task.originCapture.text}</p>
        <small>{formatSystemTime(task.originCapture.createdAt, document.documentElement.lang || navigator.language)}</small>
      </details>}
      <details className="task-panel" data-control="task-lineage-details" open={lineageExpanded} onToggle={(event) => setLineageExpanded(event.currentTarget.open)}><summary data-control="task-lineage-open">{text.flow}</summary>
        {tab === "details" && lineageContent}
      </details>
      </div>
    </aside>
    {imagePreview && <WorkLogImagePopup image={imagePreview} close={() => setImagePreview(undefined)} closeLabel={text.closeFullImage} />}
    </>,
  );
}
