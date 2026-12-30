import { advanceAutomaticRefinement, type RefinementProgress } from "./automaticRefinement";
import { taskMoveError } from "./taskMove";
import { ItemActionsMenu, type TaskMove } from "./ItemActionsMenu";
import { taskTitleLength, validTaskTitle } from "../../services/taskTitle";
import { localizedTask } from "./taskContent";
import { completedTasksNewestFirst } from "./completedTasks";
import { InputImageAttachment } from "./InputImageAttachment";
import { useInputImage } from "./useInputImage";
import type { InputImage } from "../../types/taskWorkbench";
import { useCallback, useEffect, useLayoutEffect, useMemo, useRef, useState } from "react";
import { workbenchSearchMatches } from "./workbenchSearch";
import { taskClient } from "../../services/taskClient";
import type {
  CaptureCard,
  TaskCard,
  TaskApplicationEvent,
  WorkbenchItem,
  WorkbenchSnapshot,
} from "../../types/taskWorkbench";
import { DeleteItemDialog } from "./DeleteItemDialog";
import { RefinementPanel, type RefinementPanelHandle } from "./RefinementPanel";
import { TaskDetail, type DetailSession, type TaskDetailHandle } from "./TaskDetail";
import type { KnowledgeArchiveOperation, KnowledgeArchiveOrganizeRequest, KnowledgeArchivePrepareRequest, KnowledgeArchivePublishRequest, KnowledgeArchiveRecoverRequest } from "./KnowledgeReviewPanel";
import { useTaskWorkbenchText } from "./taskWorkbenchText";
import { ContentRevisionTransition } from "../../components/ContentRevisionTransition";
import "./task-workbench.css";
const itemTitle = (item: WorkbenchItem) => item.kind === "capture"
  ? item.captureDistillation?.display.title || item.text
  : item.title;
export function WorkbenchView({ active, wikiPanelOpen=false, taskApplication, onTaskApplication, onPrepareKnowledgeArchive, onOrganizeKnowledgeArchive, onPublishKnowledgeArchive, onKnowledgeArchiveStatus, onRetryKnowledgeArchive, onRecoverKnowledgeArchive }: {
  active: boolean;
  wikiPanelOpen?:boolean;
  taskApplication?: TaskApplicationEvent;
  onTaskApplication?: (application: TaskApplicationEvent) => void;
  onPrepareKnowledgeArchive?: (request: KnowledgeArchivePrepareRequest) => Promise<import("../../types/taskWorkbench").KnowledgeArchiveProposal>;
  onOrganizeKnowledgeArchive?: (request: KnowledgeArchiveOrganizeRequest) => Promise<import("../../types/taskWorkbench").KnowledgeArchiveProposal>;
  onPublishKnowledgeArchive?: (request: KnowledgeArchivePublishRequest) => Promise<KnowledgeArchiveOperation>;
  onKnowledgeArchiveStatus?: (operationId: string) => Promise<KnowledgeArchiveOperation>;
  onRetryKnowledgeArchive?: (operationId: string) => Promise<KnowledgeArchiveOperation>;
  onRecoverKnowledgeArchive?: (request: KnowledgeArchiveRecoverRequest) => Promise<KnowledgeArchiveOperation>;
}) {
  const text = useTaskWorkbenchText(),
    [storedSnapshot, setSnapshot] = useState<WorkbenchSnapshot>(),
    [input, setInput] = useState(""),
    [cardQuery, setCardQuery] = useState(""),
    [mode, setMode] = useState<"capture" | "task">("capture"),
    [busy, setBusy] = useState(false),
    [error, setError] = useState(""),
    [detail, setDetail] = useState<string>(),
    [refining, setRefining] = useState<{
      kind: "capture" | "task";
      id: string;
    }>(),
    [deleteTarget, setDeleteTarget] = useState<{ entityType: "captures" | "problems" | "tasks"; id: string; title: string }>(),
    [deleteBusy, setDeleteBusy] = useState(false),
    [deleteError, setDeleteError] = useState("");
  const [localTaskApplication, setLocalTaskApplication] = useState<TaskApplicationEvent>();
  const appliedTask = taskApplication ?? localTaskApplication;
  const snapshot = storedSnapshot && { ...storedSnapshot, categories: storedSnapshot.categories.map(category => ({
    ...category, items: category.items.map(item => item.kind === "task" ? localizedTask(item) : item),
  })) };
  const searching = cardQuery.trim().length > 0;
  const searchInputRef = useRef<HTMLInputElement>(null);
  const searchKeys = useMemo(() => workbenchSearchMatches(storedSnapshot?.categories ?? [], cardQuery), [storedSnapshot, cardQuery]);
  const captureImage = useInputImage();
  const refinementImages = useRef(new Map<string, InputImage[]>());
  const [movingTask, setMovingTask] = useState<string>();
  const [focusActive, setFocusActive] = useState(false);
  const workbenchMainRef=useRef<HTMLDivElement>(null);
  const [compactLanes,setCompactLanes]=useState(false);
  // Measure the actual workspace, not the viewport: opening Wiki AI
  // reserves space without resizing the application window.
  useLayoutEffect(()=>{
    const node=workbenchMainRef.current;
    if(!active||!node)return;
    const apply=(width:number)=>{if(width>0)setCompactLanes(width<1200);};
    const measure=()=>apply(node.getBoundingClientRect().width);
    measure();
    const observer=typeof ResizeObserver==="undefined"?undefined:new ResizeObserver(entries=>{const entry=entries.find(item=>item.target===node);if(entry)apply(entry.contentRect.width);});
    observer?.observe(node);
    window.addEventListener("resize",measure);
    return()=>{observer?.disconnect();window.removeEventListener("resize",measure);};
  },[active,wikiPanelOpen]);
  const detailRef = useRef<TaskDetailHandle>(null);
  const refinementRef = useRef<RefinementPanelHandle>(null);
  const [detailRefresh, setDetailRefresh] = useState(0);
  const [queueImageSummary, setQueueImageSummary] = useState<{ taskId: string; entryId: string }>();
  const [queueAIOrigin,setQueueAIOrigin]=useState<{taskId:string;sessionId?:string;revision?:number;turnId?:string;view?:string}>();
  const [queueJourneyTaskId, setQueueJourneyTaskId] = useState<string>();
  const [queueKnowledgeDraft, setQueueKnowledgeDraft] = useState<({ taskId: string } & NonNullable<DetailSession["knowledgeDraft"]>)>();
  const detailSessions = useRef(new Map<string, DetailSession>());
  const refinementMessages = useRef(new Map<string, string>());
  const detailTrigger = useRef<HTMLElement | null>(null);
  const restoreDetailFocus = () => requestAnimationFrame(() => {
    const target = detailTrigger.current?.isConnected && !detailTrigger.current.closest(".view:not(.active), [hidden]") ? detailTrigger.current : document.querySelector<HTMLElement>("#workbench.active h1");
    target?.focus({ preventScroll: true });
  });
  const closeLegacyDock = () => {
    const dialog = document.querySelector<HTMLDialogElement>('#chat-modal[data-workspace-dock="true"][open]');
    dialog?.close();
  };
  const selectDetail = (id: string | undefined, trigger?: HTMLElement) => {
    if (id === detail && !refining) return;
    const proceed = () => {
      closeLegacyDock();
      setQueueAIOrigin(undefined);
      setRefining(undefined);
      setDetail(id);
      if (id) detailTrigger.current = trigger ?? null;
      else restoreDetailFocus();
    };
    const leaveTask = () => { if (detailRef.current) detailRef.current.requestLeave(proceed); else proceed(); };
    if (refinementRef.current) refinementRef.current.requestLeave(leaveTask); else leaveTask();
  };
  const openRefinement = (next: { kind: "capture" | "task"; id: string }, trigger?: HTMLElement) => {
    if (refining?.kind === next.kind && refining.id === next.id) return;
    const proceed = () => {
      closeLegacyDock();
      setDetail(next.kind === "task" ? next.id : undefined);
      if (trigger) detailTrigger.current = trigger;
      setRefining(next);
    };
    const leaveTask = () => {
      if (detailRef.current && detail !== (next.kind === "task" ? next.id : undefined)) detailRef.current.requestLeave(proceed);
      else proceed();
    };
    if (refinementRef.current) refinementRef.current.requestLeave(leaveTask); else leaveTask();
  };
  const openLegacyRefinement = (problemId: string, problemRevision?: number, sourceTitle?: string) => {
    const proceed = () => {
      setRefining(undefined); setDetail(undefined);
      window.openChat?.("problems", problemId, { problemRevision, sourceTitle, workspaceDock: true });
    };
    const leaveTask = () => { if (detailRef.current) detailRef.current.requestLeave(proceed); else proceed(); };
    if (refinementRef.current) refinementRef.current.requestLeave(leaveTask); else leaveTask();
  };
  const boardLoadSequence = useRef(0);
  const acceptedBoardSequence = useRef(0);
  const load = useCallback(async () => {
    const sequence = ++boardLoadSequence.current;
    try {
      setError("");
      const next = await taskClient.workbench();
      if (sequence < acceptedBoardSequence.current) return;
      acceptedBoardSequence.current = sequence;
      setSnapshot({
        ...next,
        activeShortcuts: next.activeShortcuts ?? [],
        refiningShortcuts: next.refiningShortcuts ?? [],
        categories: next.categories ?? [],
      });
    } catch (e) {
      if (sequence === boardLoadSequence.current) setError(String(e instanceof Error ? e.message : e));
    }
  }, []);
  const [refinementProgress, setRefinementProgress] = useState<Record<string, RefinementProgress>>({});
  const automaticAttempts = useRef(new Set<string>());
  const automaticBusy = useRef(false);
  const automaticallyOpened = useRef(new Set<string>());
  useEffect(() => {
    let stopped = false;
    const tick = async () => {
      if (stopped || automaticBusy.current) return;
      automaticBusy.current = true;
      const sequence = ++boardLoadSequence.current;
      const isCurrent = () => !stopped && sequence >= acceptedBoardSequence.current;
      try {
        const fetched = await taskClient.workbench();
        if (!isCurrent()) return;
        acceptedBoardSequence.current = sequence;
        const next = { ...fetched, categories: fetched.categories ?? [], refiningShortcuts: fetched.refiningShortcuts ?? [], activeShortcuts: fetched.activeShortcuts ?? [] };
        // Polling observes native/MCP arrivals, but identical data must not redraw cards.
        setSnapshot(current => JSON.stringify(current) === JSON.stringify(next) ? current : next);
        // A newer board may refresh while a Capture session is opening; that
        // must not abandon its one automatic attempt before preview generation.
        const changed = await advanceAutomaticRefinement(taskClient, next, automaticAttempts.current,
          () => !stopped,
          (key, progress) => { if (!stopped) setRefinementProgress(current =>
            current[key]?.round === progress.round && current[key]?.state === progress.state ? current : { ...current, [key]: progress }); }, automaticallyOpened.current);
        if (changed && !stopped) await load();
      } catch (cause) {
        if (isCurrent()) { await load(); if (!stopped) setError(String(cause instanceof Error ? cause.message : cause)); }
      } finally { automaticBusy.current = false; }
    };
    const refresh = () => void tick();
    const timer = window.setInterval(refresh, 5000);
    window.addEventListener("llm-wiki:task-workbench-refresh", refresh);
    window.addEventListener("llm-wiki:queue-changed", refresh);
    return () => {
      stopped = true; window.clearInterval(timer);
      window.removeEventListener("llm-wiki:task-workbench-refresh", refresh);
      window.removeEventListener("llm-wiki:queue-changed", refresh);
    };
  }, [load]);
  useEffect(()=>{
    const refresh=()=>{void load();setDetailRefresh(v=>v+1);};
    window.addEventListener("llm-wiki:worklog-saved",refresh);
    return()=>{window.removeEventListener("llm-wiki:worklog-saved",refresh);};
  },[load]);
  useEffect(() => {
    if (active) void load();
    else closeLegacyDock();
  }, [active, load]);
  useEffect(() => {
    const refresh = () => active && void load();
    window.addEventListener("llm-wiki:task-workbench-refresh", refresh);
    window.addEventListener("llm-wiki:queue-changed", refresh);
    return () => {
      window.removeEventListener("llm-wiki:task-workbench-refresh", refresh);
      window.removeEventListener("llm-wiki:queue-changed", refresh);
    };
  }, [active, load]);
  useEffect(() => {
    window.llmWikiOpenKnowledgeDraft = (draft) => {
      setQueueAIOrigin(undefined);
      const current = detailSessions.current.get(draft.taskId);
      if (current?.knowledgeReviewDirty || (current?.knowledgeDraft && current.knowledgeDraft.savedBodyMarkdown !== undefined
          && current.knowledgeDraft.bodyMarkdown !== current.knowledgeDraft.savedBodyMarkdown)) {
        setError(text.saveDraftBeforeQueueResult);
        return;
      }
      closeLegacyDock();
      setRefining(undefined);
      setQueueKnowledgeDraft({ ...draft });
      setDetail(draft.taskId);
      setDetailRefresh((value) => value + 1);
    };
    return () => { delete window.llmWikiOpenKnowledgeDraft; };
  }, [text.saveDraftBeforeQueueResult]);
  useEffect(() => {
    window.llmWikiOpenTaskImageSummary = (taskId, entryId) => {
      setQueueAIOrigin(undefined);
      closeLegacyDock();
      setRefining(undefined);
      setDetail(taskId);
      setDetailRefresh((value) => value + 1);
      setQueueImageSummary({ taskId, entryId });
    };
    return () => { delete window.llmWikiOpenTaskImageSummary; };
  }, []);
  useEffect(() => {
    window.llmWikiOpenTaskJourney = (taskId) => {
      setQueueAIOrigin(undefined);
      closeLegacyDock();
      setRefining(undefined);
      setDetail(taskId);
      setQueueJourneyTaskId(taskId);
      setDetailRefresh((value) => value + 1);
    };
    return () => { delete window.llmWikiOpenTaskJourney; };
  }, []);
  useEffect(() => {
    window.llmWikiOpenAIOrigin = origin => {
      const proceed=()=>{closeLegacyDock();setRefining(undefined);setQueueJourneyTaskId(undefined);setQueueKnowledgeDraft(undefined);setQueueImageSummary(undefined);setQueueAIOrigin({...origin});setDetail(origin.taskId);setDetailRefresh(v=>v+1);};
      const leaveTask=()=>{if(detailRef.current)detailRef.current.requestLeave(proceed);else proceed();};
      if(refinementRef.current)refinementRef.current.requestLeave(leaveTask);else leaveTask();
    };
    return ()=>{delete window.llmWikiOpenAIOrigin;};
  }, []);
  const save = async (event: React.FormEvent) => {
    event.preventDefault();
    if ((!input.trim() && !(mode === "capture" && captureImage.image)) || busy || captureImage.reading) return;
    if (mode === "task" && !validTaskTitle(input)) { setError(text.titleLengthError); return; }
    setBusy(true);
    setError("");
    try {
      await (mode === "capture"
        ? taskClient.createCapture(input.trim(), captureImage.images)
        : taskClient.createTask(input.trim()));
      setInput("");
      if (mode === "capture") captureImage.clear();
      await load();
    } catch (e) {
      setError(String(e instanceof Error ? e.message : e));
    } finally {
      setBusy(false);
    }
  };
  const captureFor = (id: string) =>
    snapshot?.categories
      .flatMap((group) => group.items)
      .find(
        (item): item is CaptureCard =>
          item.kind === "capture" && item.id === id,
      );
  const trackedTitle = (
    snapshot as
      (WorkbenchSnapshot & { activeSelection?: { title?: string } }) | undefined
  )?.activeSelection?.title;
  const stateLabel = (task: TaskCard) =>
    task.state === "on_hold" ? text.onHold : task.state === "completed"
      ? text.completed
      : task.state === "in_progress"
        ? text.inProgress
        : task.refinedRevision ? `${text.refined} ${task.refinedRevision}` : text.ready;
  const requestDelete = (entityType: "captures" | "problems" | "tasks", id: string, title: string) => {
    const proceed = () => {
      setDeleteError("");
      setDeleteTarget({ entityType, id, title });
    };
    if (entityType === "tasks" && detail === id && detailRef.current) detailRef.current.requestLeave(proceed);
    else proceed();
  };
  const confirmDelete = async () => {
    if (!deleteTarget || deleteBusy) return;
    setDeleteBusy(true);
    setDeleteError("");
    try {
      await taskClient.deleteItem(deleteTarget.entityType, deleteTarget.id);
      if (detail === deleteTarget.id) setDetail(undefined);
      await load();
      setDeleteTarget(undefined);
    } catch (e) {
      setDeleteError(String(e instanceof Error ? e.message : e) || text.deleteFailure);
    } finally {
      setDeleteBusy(false);
    }
  };
  const items = snapshot?.categories.flatMap((category) => category.items) ?? [];
  const searchResults = searching ? items.filter(item => searchKeys.has(`${item.kind}:${item.id}`)) : [];
  const categoryLabels = new Map(snapshot?.categories.flatMap((category) =>
    category.items.map((item) => [`${item.kind}:${item.id}`, category.label] as const)));
  const refiningIds = new Set(snapshot?.refiningShortcuts.map((item) => `${item.kind}:${item.id}`));
  const heldTasks = items.filter((item) => item.kind === "task" && item.state === "on_hold");
  const activeTasks = items.filter((item) => item.kind === "task" && item.state === "in_progress");
  const completedTasks = completedTasksNewestFirst(items).slice(0, 5);
  const allTasks = items.filter((item): item is TaskCard => item.kind === "task");
  const pendingItems = items.filter((item) => (item.kind !== "task" || item.state === "task") && (item.kind !== "task" || item.executionBacklog || !item.parentTaskId || !allTasks.some(parent => parent.id === item.parentTaskId)));
  const lanes = [
    { id: "inbox", title: text.inbox, hint: text.inboxHint, empty: text.noInbox,
      items: pendingItems.filter((item) => item.kind === "capture" && !refiningIds.has(`capture:${item.id}`)) },
    { id: "refining", title: text.refining, hint: text.refiningHint, empty: text.noRefining,
      items: pendingItems.filter((item) => item.kind === "refinement" || refiningIds.has(`${item.kind}:${item.id}`) && !(item.kind === "task" && item.executionBacklog)) },
    { id: "tasks", title: text.refinedTasks, hint: text.refinedTasksHint, empty: text.noReadyTasks,
      items: pendingItems.filter((item) => item.kind === "task" && (!refiningIds.has(`task:${item.id}`) || item.executionBacklog)) },
  ];
  const visibleIds = new Set(lanes.flatMap(lane => lane.items.map(item => `${item.kind}:${item.id}`)));
  const categories = (snapshot?.categories ?? []).filter(category => category.items.some(item => visibleIds.has(`${item.kind}:${item.id}`)));
  const generalIndex = categories.findIndex(category => category.id.toLowerCase() === "general" || category.label === "General");
  if (generalIndex >= 0) categories.unshift(...categories.splice(generalIndex, 1));
  const moveTask = async (item: TaskCard, to: TaskMove) => {
    if (movingTask) return;
    setMovingTask(item.id); setError("");
    try { await taskClient.transition(item.id, item.taskRevision, to); await load(); setDetailRefresh(value => value + 1); }
    catch (cause) { setError(taskMoveError(cause, text)); }
    finally { setMovingTask(undefined); requestAnimationFrame(() => {
      const card = [...document.querySelectorAll<HTMLElement>("article")].find(card => card.dataset.entityId === item.id);
      const disclosure = card?.closest<HTMLDetailsElement>('details:not([open])');
      if (disclosure) disclosure.open = true;
      card?.querySelector<HTMLButtonElement>(".canonical-card-title")?.focus({ preventScroll: true });
    }); }
  };
  const openItem = (item: WorkbenchItem, trigger?: HTMLElement) => {
    if (item.kind === "task") { if (refiningIds.has(`task:${item.id}`) && !item.executionBacklog) openRefinement({kind:"task",id:item.id}, trigger); else selectDetail(item.id, trigger); }
    else if (item.kind === "capture") openRefinement({ kind: "capture", id: item.id }, trigger);
    else openLegacyRefinement(item.problemId, item.problemRevision, item.title);
  };
  const renderCard = (item: WorkbenchItem): React.ReactNode => (
    <article
      className={`canonical-card${(item.kind === "task" && detail === item.id) || (refining?.kind === item.kind && refining.id === item.id) ? " selected" : ""}`}
      key={`${item.kind}-${item.id}`}
      data-entity-id={item.id}
      onClick={event => {
        const target = event.target as HTMLElement;
        if (target.closest('article') !== event.currentTarget || target.closest('button,a,input,textarea,select,summary,[role="menu"],[contenteditable]') || target.closest('details')?.closest('article') === event.currentTarget || window.getSelection()?.toString()) return;
        openItem(item, event.currentTarget.querySelector<HTMLElement>('.canonical-card-title') ?? undefined);
      }}
    >
      <div className="canonical-card-body">
      <small>
        {item.kind === "task"
          ? stateLabel(item)
          : item.kind === "capture"
            ? text.capture
            : text.refining}
      </small>
      <h3><button type="button" className="canonical-card-title active-task-title" data-control={item.kind === "task" ? "task-shortcut-open" : "item-title-open"} data-entity-id={item.id} onClick={event => openItem(item, event.currentTarget)}>
        <ContentRevisionTransition as="span" cause={item.kind === "task" && appliedTask?.taskId === item.id && appliedTask.revision === item.taskRevision ? appliedTask.cause : item.kind === "capture" && item.captureDistillation?.display.revision ? "automatic_apply" : undefined} entityKey={`${item.kind}:${item.id}`} revision={item.kind === "task" ? item.taskRevision : item.kind === "capture" ? item.captureDistillation?.display.revision ?? 0 : 0} variant="title">{itemTitle(item) || text.imageCapture}</ContentRevisionTransition>
      </button></h3>
      {item.kind === "capture" && item.captureDistillation?.display.content && item.captureDistillation.display.content !== item.captureDistillation.display.title &&
        <ContentRevisionTransition as="p" className="capture-distillation-body"
          cause={item.captureDistillation.display.revision ? "automatic_apply" : undefined}
          entityKey={`capture:${item.id}`} revision={item.captureDistillation.display.revision} variant="body"
        >{item.captureDistillation.display.content}</ContentRevisionTransition>}
      {item.kind === "capture" && item.captureDistillation?.distillation && <small className={`capture-distillation-status status-${item.captureDistillation.distillation.status}`} role="status">
        {item.captureDistillation.distillation.status === "queued" || item.captureDistillation.distillation.status === "running"
          ? text.captureOrganizing
          : item.captureDistillation.distillation.executionOutcome === "failed"
            ? text.captureOrganizationFailed
            : item.captureDistillation.distillation.applicationDisposition === "applied"
              ? text.captureOrganized : ""}
      </small>}
      {item.kind === "task" && item.originCaptureText && <p className="workbench-card-category workbench-card-preview">{text.originalCapture}: {item.originCaptureText}</p>}
      {refinementProgress[`${item.kind}:${item.id}`] && (
        <small className="refinement-card-progress" role="status">
          {text.inbox}<span aria-hidden="true"> › </span>
          {text.refinementRound.replace("{round}", String(refinementProgress[`${item.kind}:${item.id}`].round))}
          <span aria-hidden="true"> › </span>
          {text.refinementStates[refinementProgress[`${item.kind}:${item.id}`].state]}
        </small>
      )}
      {item.kind === "capture" && item.hasImage && <small>{text.attachedImage}</small>}
      {item.kind === "task" && item.parentTaskId && <small>{text.subtask}</small>}
      <p className="workbench-card-category">{categoryLabels.get(`${item.kind}:${item.id}`)}</p>
        {item.kind === "task" && (
        <p>
          {item.readiness
            ? `${item.readiness.missing} ${text.readinessItemsRemain}`
            : ""}
        </p>
      )}
      </div>
      {item.kind === "task" && allTasks.some(child => child.parentTaskId === item.id) && <button type="button" className="workbench-subtasks-open" data-control="task-subtasks-expand" aria-haspopup="dialog" onClick={event => selectDetail(item.id, event.currentTarget)}>{text.subtasks} · {allTasks.filter(child => child.parentTaskId === item.id).length}</button>}
      <footer>
        {item.kind === "task" ? (
          <>
            <button
              data-control="task-card-open"
              data-entity-id={item.id}
              type="button"
              onClick={(event) => refiningIds.has(`task:${item.id}`) && !item.executionBacklog ? openRefinement({kind:"task",id:item.id}, event.currentTarget) : selectDetail(item.id, event.currentTarget)}
            >
              {refiningIds.has(`task:${item.id}`) && !item.executionBacklog ? text.refine : text.open}
            </button>
            <ItemActionsMenu title={item.title} state={item.state} activeExecution={item.hasActiveExecution} busy={movingTask === item.id} onMove={to => void moveTask(item, to)} onDelete={() => requestDelete("tasks", item.id, item.title)} />
          </>
        ) : item.kind === "capture" ? (
          <>
          <button
            data-control={refiningIds.has(`${item.kind}:${item.id}`) ? "task-shortcut-refine" : "task-card-refine"}
            data-entity-id={item.id}
            type="button"
            onClick={(event) =>
              openRefinement({ kind: "capture", id: item.id }, event.currentTarget)
            }
          >
            {text.refine}
          </button>
          <ItemActionsMenu title={itemTitle(item)} onDelete={() => requestDelete("captures", item.id, item.text)} />
          </>
        ) : (
          <>
          <button
            type="button"
            data-control={refiningIds.has(`${item.kind}:${item.id}`) ? "task-shortcut-refine" : "task-card-refine"}
            data-entity-id={item.problemId}
            onClick={() =>
              openLegacyRefinement(item.problemId, item.problemRevision, item.title)
            }
          >
            {text.refine}
          </button>
          <ItemActionsMenu title={item.title} onDelete={() => requestDelete("problems", item.problemId, item.title)} />
          </>
        )}
      </footer>
    </article>
  );
  return (
    <section
      id="workbench"
      className={`view task-workbench${active ? " active" : ""}`}
      data-task-workbench="true"
      data-focus-active={focusActive}
      data-refining-kind={refining?.kind}
      aria-busy={!snapshot && !error}
    >
      <header className="top">
        <div>
          <div className="eyebrow">{text.workspace}</div>
          <h1 tabIndex={-1}>{text.heading}</h1>
        </div>
        <div className="workbench-search" role="search" aria-label={text.cardSearch}>
          <svg aria-hidden="true" width="18" height="18" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="1.8" strokeLinecap="round"><circle cx="10.5" cy="10.5" r="6.5" /><path d="m16 16 4 4" /></svg>
          <input ref={searchInputRef} type="search" data-control="workbench-card-search" aria-label={text.cardSearch}
            placeholder={text.cardSearchPlaceholder} value={cardQuery} onChange={event => setCardQuery(event.target.value)}
            onKeyDown={event => {
              if (event.key === "Escape" && cardQuery) { event.preventDefault(); event.stopPropagation(); setCardQuery(""); }
            }} />
          {cardQuery && <button type="button" className="workbench-search-clear" aria-label={text.clearCardSearch}
            onClick={() => { setCardQuery(""); searchInputRef.current?.focus(); }}>×</button>}
        </div>
        <div className="status">{text.vaultStatus}</div>
      </header>
      <div className="workbench-main" ref={workbenchMainRef} data-compact-lanes={compactLanes}>
      <section className="task-capture">
        <form onSubmit={save}>
          <fieldset disabled={busy}>
            <legend className="sr-only">{text.entryMode}</legend>
            <textarea
              data-control="task-entry-text"
              id="task-input-text"
              aria-label={text.entryLabel}
              value={input}
              onChange={(event) => setInput(event.target.value)}
              onPaste={mode === "capture" && !busy ? captureImage.paste : undefined}
              onKeyDown={(event) => {
                if (event.key === "Enter" && !event.shiftKey && !event.nativeEvent.isComposing) {
                  event.preventDefault();
                  event.currentTarget.form?.requestSubmit();
                }
              }}
              placeholder={text.placeholder}
              rows={2}
              required={mode !== "capture" || !captureImage.image}
            />
            {mode === "task" && <p role={!validTaskTitle(input) && input.length ? "alert" : undefined}>{text.titleLengthError} ({taskTitleLength(input)}/70)</p>}
            {mode === "capture" && <InputImageAttachment attachment={captureImage} disabled={busy} />}
            <div className="task-entry-actions">
              <div className="task-entry-modes">
                <label>
                  <input
                    data-control="task-entry-capture-mode"
                    type="radio"
                    name="entry-mode"
                    value="capture"
                    checked={mode === "capture"}
                    onChange={() => setMode("capture")}
                  />
                  {text.capture}
                </label>
                <label>
                  <input
                    data-control="task-entry-task-mode"
                    type="radio"
                    name="entry-mode"
                    value="task"
                    checked={mode === "task"}
                    onChange={() => setMode("task")}
                  />
                  {text.task}
                </label>
              </div>
              <button
                className="primary"
                type="submit"
                data-control="task-entry-save"
                disabled={busy || captureImage.reading || (!input.trim() && !(mode === "capture" && captureImage.image))}
              >
                {busy ? "…" : text.save}
              </button>
            </div>
          </fieldset>
        </form>
        {error && (
          <div className="workbench-error" role="alert">
            {error}
            <button type="button" data-control="task-workbench-retry" onClick={() => void load()}>
              {text.retry}
            </button>
          </div>
        )}
      </section>
      {snapshot && searching && (
        <section className="workbench-board workbench-search-results" aria-labelledby="workbench-search-results-title">
          <header className="workbench-search-results-header">
            <h2 id="workbench-search-results-title">{text.cardSearchResults}</h2>
            <span className="workbench-count" role="status">{text.cardSearchCount.replace("{count}", String(searchResults.length))}</span>
          </header>
          {searchResults.length ? <div className="workbench-lane-cards workbench-search-grid">{searchResults.map(renderCard)}</div>
            : <p className="region-empty">{text.noCardMatches}</p>}
        </section>
      )}
      {snapshot && !searching && (
        <div className="workbench-current">
        <section className="workbench-active shortcut-region" aria-labelledby="workbench-active-title">
          <header className="workbench-active-header">
            <div><small>{text.resume}</small><h2 id="workbench-active-title">{text.active}</h2></div>
            <button type="button" data-control="workbench-focus-active" aria-pressed={focusActive} onClick={() => setFocusActive(value => !value)}>{focusActive ? text.showAllWork : text.focus}</button>
            <span className="workbench-count">{activeTasks.length}</span>
          </header>
          {activeTasks.length ? <div className="workbench-active-cards">{activeTasks.map(renderCard)}</div> : <p className="region-empty">{text.noActive}</p>}
        </section>
        <details className="workbench-held" data-control="workbench-held">
          <summary id="workbench-held-title">{text.onHold} ({heldTasks.length})</summary>
          <div className="workbench-held-cards" role="region" aria-labelledby="workbench-held-title" tabIndex={heldTasks.length ? 0 : undefined}>{heldTasks.map(renderCard)}</div>
        </details>
        <aside className="workbench-recent" aria-labelledby="recent-completed-title">
          <h2 id="recent-completed-title">{text.recentCompleted}</h2>
          {completedTasks.length ? <ol className="completed-task-list" aria-label={text.recentCompleted}>{completedTasks.map(task => (
            <li key={task.id}><button type="button" data-control="workbench-completed-open" onClick={event => selectDetail(task.id, event.currentTarget)}>{task.title}</button></li>
          ))}</ol> : <p className="region-empty">{text.noCompleted}</p>}
        </aside>
        </div>
      )}
      {snapshot && !searching && (
        <section className="workbench-board" aria-label={text.categories}>
          {trackedTitle && <p className="region-empty">{trackedTitle}</p>}
          {categories.map((category, categoryIndex) => {
            const categoryItems = new Set(category.items.map(item => `${item.kind}:${item.id}`));
            const belongs = (item: WorkbenchItem) => categoryItems.has(`${item.kind}:${item.id}`);
            return (
            <section className="workbench-category" data-category={category.id} aria-labelledby={`category-${categoryIndex}`} key={category.id}>
              <header className="workbench-category-header">
                <h2 id={`category-${categoryIndex}`}>{category.label}</h2>
              </header>
              <div className="workbench-category-scroll">
              <div className="workbench-lanes">
            {(compactLanes?[...lanes].reverse():lanes).map(lane => ({ ...lane, items: lane.items.filter(belongs) })).map((lane) => (
              <section className={`workbench-lane workbench-lane-${lane.id}`} data-lane={lane.id} aria-labelledby={`lane-${categoryIndex}-${lane.id}`} key={lane.id}>
                <header className="workbench-lane-header">
                  <h3 id={`lane-${categoryIndex}-${lane.id}`}>{lane.title}</h3>
                  <span className="workbench-count">{lane.items.length}</span>
                </header>
                <p className="workbench-lane-hint">{lane.hint}</p>
                <div className="workbench-lane-cards" role="region" aria-labelledby={`lane-${categoryIndex}-${lane.id}`} tabIndex={0}>
                  {lane.items.length ? lane.items.map(renderCard) : <p className="region-empty">{lane.empty}</p>}
                </div>

              </section>
            ))}
              </div>
              </div>
            </section>
            );
          })}
        </section>
      )}
      </div>
      {detail && (
        <TaskDetail
          key={detail}
          ref={detailRef}
          taskId={detail}
          wikiPanelOpen={wikiPanelOpen}
          onClose={() => {
            const leave = () => { setRefining(undefined); setDetail(undefined); setQueueAIOrigin(undefined); restoreDetailFocus(); };
            if (refinementRef.current) refinementRef.current.requestLeave(leave); else leave();
          }}
          onOpenTask={(id) => selectDetail(id)}
          messageDrafts={refinementMessages.current}
          imageDrafts={refinementImages.current}
          initialRefinement={refining?.kind === "task" && refining.id === detail}
          onTaskApplication={(event) => { setLocalTaskApplication(event); onTaskApplication?.(event); setRefining(undefined); }}
          application={appliedTask?.taskId === detail ? appliedTask : undefined}
          refreshKey={detailRefresh}
          queueImageSummary={queueImageSummary?.taskId === detail ? queueImageSummary : undefined}
          openJourney={queueJourneyTaskId === detail}
          queueAIOrigin={queueAIOrigin?.taskId===detail?queueAIOrigin:undefined}
          queueKnowledgeDraft={queueKnowledgeDraft?.taskId === detail ? queueKnowledgeDraft : undefined}
          suppressInitialFocus={false}
          onChanged={() => void load()}
          sessions={detailSessions.current}
          onRequestDelete={(title) => requestDelete("tasks", detail, title)}
          onPrepareKnowledgeArchive={onPrepareKnowledgeArchive}
          onOrganizeKnowledgeArchive={onOrganizeKnowledgeArchive}
          onPublishKnowledgeArchive={onPublishKnowledgeArchive}
          onKnowledgeArchiveStatus={onKnowledgeArchiveStatus}
          onRetryKnowledgeArchive={onRetryKnowledgeArchive}
          onRecoverKnowledgeArchive={onRecoverKnowledgeArchive}
        />
      )}
      {deleteTarget && (
        <DeleteItemDialog
          title={deleteTarget.title}
          busy={deleteBusy}
          error={deleteError}
          onConfirm={() => void confirmDelete()}
          onCancel={() => setDeleteTarget(undefined)}
        />
      )}
      {refining?.kind === "capture" && (
        <RefinementPanel
          key={`${refining.kind}:${refining.id}`}
          ref={refinementRef}
          messageDrafts={refinementMessages.current}
          imageDrafts={refinementImages.current}
          subjectTitle={itemTitle(captureFor(refining.id) ?? { kind:"capture",id:refining.id,text:"" }) || text.imageCapture}
          onApplied={(application) => {
            if (application) {
              setLocalTaskApplication(application);
              onTaskApplication?.(application);
              setRefining(undefined);
              setDetail(application.taskId);
            }
            setDetailRefresh(value => value + 1);
            void load();
          }}
          kind={refining.kind}
          subjectId={refining.id}
          onClose={() => {
            setRefining(undefined);
            restoreDetailFocus();
            void load();
          }}
        />
      )}{" "}
    </section>
  );
}
