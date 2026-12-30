import { act, createEvent, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import {Profiler,useEffect,useState} from "react";
import {WikiView} from "../wiki/WikiView";
import { describe, expect, it, vi } from "vitest";
import { TaskDetail, type DetailSession } from "./TaskDetail";
import { formatSystemTime } from "../../services/systemTime";

const appliedEvent = vi.hoisted(() => ({ current: undefined as import("../../types/taskWorkbench").TaskApplicationEvent | undefined }));
vi.mock("./RefinementPanel", () => ({ RefinementPanel: ({taskDefinition, onApplied}: {taskDefinition?: import("react").ReactNode; onApplied?: (event: import("../../types/taskWorkbench").TaskApplicationEvent) => void}) => <section aria-label="Refinement fixture">{taskDefinition}{appliedEvent.current && <button onClick={() => onApplied?.(appliedEvent.current!)}>Apply saved preview</button>}</section> }));

const execution = vi.hoisted(() => ({
  subscribe: vi.fn().mockResolvedValue({ runs: [], activeRunId: null, selectedRun: null }),
}));
const completion = vi.hoisted(() => ({preview:vi.fn(),control:vi.fn()}));
vi.mock("../../services/taskExecutionClient", () => ({ taskExecutionClient: execution, taskCompletionClient: completion }));

const task = {
  id: "task-1",
  kind: "task" as const,
  taskRevision: 2,
  state: "in_progress" as const,
  title: "Independent work",
  workLog: [],
  checklist: [],
  decisions: [],
  readinessEntries: [
    { key: "scope", status: "missing" as const },
    { key: "validationCriteria", status: "resolved" as const },
  ],
};
const response = (body: unknown) => ({
  ok: true,
  status: 200,
  json: async () => body,
  text: async () => "",
  body: null,
});

describe("Task detail", () => {
  it("keeps the AI dock inside the Task workspace keyboard scope without blocking Work Log", async () => {
    window.llmWikiApplication={request:vi.fn(async({path})=>response(path==='/wiki/chats'?{sessions:[]}:path==='/vault/browse'?{notes:[],folders:[]}:path==='/wiki/selection'?{selectedTasks:[{id:task.id,title:task.title}]}:task))} as never;
    const onClose=vi.fn();
    function Harness(){const [open,setOpen]=useState(false);useEffect(()=>{const toggle=()=>setOpen(v=>!v);window.addEventListener('llm-wiki:popup-task-chat',toggle);return()=>window.removeEventListener('llm-wiki:popup-task-chat',toggle);},[]);return <div className="app"><main><TaskDetail taskId={task.id} wikiPanelOpen={open} onClose={onClose} onChanged={()=>{}}/><WikiView active={false} popup={open} screenContext={{view:'workbench',taskId:task.id,taskTitle:task.title}} onClosePopup={()=>setOpen(false)}/></main></div>;}
    render(<Harness/>);const toggle=await screen.findByRole('button',{name:'Wiki AI'});toggle.focus();fireEvent.click(toggle);
    const dock=screen.getByRole('complementary',{name:'Wiki AI'});expect(dock.parentElement).toBe(document.querySelector('.task-detail-modal-layer'));
    expect(toggle).toHaveAttribute('aria-expanded','true');const entry=screen.getByLabelText('Work Log entry');entry.focus();fireEvent.change(entry,{target:{value:'Still editing work log'}});expect(entry).toHaveValue('Still editing work log');expect(entry).toHaveFocus();
    const input=screen.getByRole('textbox',{name:'Ask your Wiki or add a thought…'});await waitFor(()=>expect(input).toBeEnabled());input.focus();fireEvent.change(input,{target:{value:'Unsent chat question'}});expect(input).toHaveFocus();fireEvent.keyDown(input,{key:'Escape'});
    expect(screen.queryByRole('complementary',{name:'Wiki AI'})).toBeNull();expect(onClose).not.toHaveBeenCalled();expect(entry).toHaveValue('Still editing work log');
    fireEvent.click(toggle);expect(screen.getByRole('textbox',{name:'Ask your Wiki or add a thought…'})).toBe(input);expect(input).toHaveValue('Unsent chat question');
  });

  it("keeps ordinary typing in the real Work Log AI dock off the React and modal focus paths", async () => {
    const markdown=Array.from({length:6},(_,i)=>`### Decision ${i}\n\n- Check **evidence**.\n`).join("\n");
    const current={...task,workLog:Array.from({length:20},(_,i)=>({id:`log-${i}`,body:markdown,comments:[]}))};
    const note={path:'source.md',title:'Source',readable:true,isMoc:false,managed:false,modifiedAt:1};
    const turns=Array.from({length:20},(_,i)=>({
      id:`turn-${i}`,user:`Past question ${i}`,createdAt:'2026-12-30T15:00:00Z',savedPath:null,
      result:{answer:markdown,citations:[{id:'S1',path:note.path,title:note.title,revision:'r1',quote:'Evidence reviewed.'}],queries:['evidence'],graph:{nodes:[note],edges:[]},draft:null},
    }));
    const request=vi.fn(async({path})=>response(path==='/wiki/chats'?{sessions:[{id:'session',title:'History',updatedAt:'2026-12-30'}]}:path.startsWith('/wiki/chats?')?{turns}:path==='/vault/browse'?{notes:[note],folders:[]}:path.startsWith('/knowledge?')?{path:note.path,markdown:'# Source\n\nEvidence reviewed.',source_hash:'r1'}:path==='/wiki/selection'?{selectedTasks:[{id:task.id,title:task.title}]}:current));
    window.llmWikiApplication={request} as never;
    const commits:number[]=[];
    function Harness(){const [open,setOpen]=useState(false);useEffect(()=>{const toggle=()=>setOpen(v=>!v);window.addEventListener('llm-wiki:popup-task-chat',toggle);return()=>window.removeEventListener('llm-wiki:popup-task-chat',toggle);},[]);return <div className="app"><main><TaskDetail taskId={task.id} wikiPanelOpen={open} onClose={()=>{}} onChanged={()=>{}}/><Profiler id="wiki-dock" onRender={(_id,_phase,duration)=>commits.push(duration)}><WikiView active={false} popup={open} screenContext={{view:'workbench',taskId:task.id,taskTitle:task.title}} onClosePopup={()=>setOpen(false)}/></Profiler></main></div>;}
    render(<Harness/>);
    fireEvent.click(await screen.findByRole('button',{name:'Wiki AI'}));
    const dock=screen.getByRole('complementary',{name:'Wiki AI'});
    await within(dock).findByText('Past question 19');
    await waitFor(()=>expect(dock.querySelector('.wiki-source .vault-markdown')).not.toBeNull());
    const png='iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAQAAAC1HAwCAAAAC0lEQVR42mP8/x8AAwMCAO+jpd0AAAAASUVORK5CYII=';
    const file=new File([Uint8Array.from(atob(png),c=>c.charCodeAt(0))],'evidence.png',{type:'image/png'});
    fireEvent.change(dock.querySelector('[data-control="wiki-attachment-input"]')!,{target:{files:[file]}});
    await within(dock).findByText('evidence.png');
    const input=within(dock).getByRole('textbox',{name:'Ask your Wiki or add a thought…'});
    await waitFor(()=>expect(input).toBeEnabled());
    input.focus();
    fireEvent.change(input,{target:{value:'Q'}});
    await act(async()=>{});
    const startCommits=commits.length;
    const selector=vi.spyOn(document,'querySelector');
    const style=vi.spyOn(window,'getComputedStyle');
    try{
      let value='Q';
      const timings:number[]=[];
      for(const c of '타이핑성능측정abcdefgh'){
        const start=performance.now();value+=c;
        await act(async()=>{fireEvent.keyDown(input,{key:c,isComposing:/[가-힣]/.test(c)});fireEvent.change(input,{target:{value}});});
        timings.push(performance.now()-start);
      }
      const sorted=[...timings].sort((a,b)=>a-b);
      const modalQueries=selector.mock.calls.filter(([s])=>s==='dialog:modal'||s==='dialog[open]').length;
      const styleReads=style.mock.calls.length;
      const reactCommits=commits.length-startCommits;
      console.log('WIKI_DOCK_TYPING_BENCH',JSON.stringify({turns:turns.length,workLogs:current.workLog.length,keys:timings.length,p95:+sorted[Math.ceil(sorted.length*.95)-1].toFixed(2),reactCommits,modalQueries,styleReads}));
      expect(input).toHaveValue(value);
      expect(input).toHaveFocus();
      expect(within(dock).getByRole('button',{name:'Remove Task: Independent work'})).toBeInTheDocument();
      expect(within(dock).getByText('evidence.png')).toBeInTheDocument();
      expect(reactCommits).toBe(0);
      expect(modalQueries).toBe(0);
      expect(styleReads).toBe(0);
    }finally{selector.mockRestore();style.mockRestore();}
  });

  it("renders Markdown, copies and edits raw text, and confirms log and comment deletion", async()=>{
    const original="**Evidence**\n\n- First item";
    let current={...task,workLog:[{id:"log-edit",body:original,comments:[{id:"comment-edit",body:"**Reply**"}]}]};
    const copy=vi.fn().mockResolvedValue(undefined);
    Object.defineProperty(navigator,"clipboard",{value:{writeText:copy},configurable:true});
    const request=vi.fn(async({path,method,body})=>{
      if(path.includes("/work-log/log-edit")&&["PUT","DELETE"].includes(method)){
        const input=JSON.parse(body!);
        if(path.endsWith("/comments/comment-edit")){
          current={...current,workLog:current.workLog.map(log=>({...log,comments:method==="DELETE"?[]:[{id:"comment-edit",body:input.body}]}))};
        }else{current={...current,workLog:method==="DELETE"?[]:current.workLog.map(log=>({...log,body:input.body}))};}
        return response({id:"log-edit"});
      }
      return response(current);
    });
    window.llmWikiApplication={request} as never;
    render(<TaskDetail taskId={task.id} onClose={vi.fn()} onChanged={vi.fn()}/>);
    expect(await screen.findByText("Evidence",{selector:"strong"})).toBeInTheDocument();
    expect(screen.getByText("Reply",{selector:"strong"})).toBeInTheDocument();
    fireEvent.click(screen.getByRole("button",{name:"Copy work log"}));
    await waitFor(()=>expect(copy).toHaveBeenCalledWith(original));
    fireEvent.click(screen.getByRole("button",{name:"Edit work log"}));
    const raw=screen.getByRole("textbox",{name:"Edit raw Markdown: work log"});
    expect(raw).toHaveValue(original);
    fireEvent.change(raw,{target:{value:"## New heading\n\n- New item"}});
    fireEvent.click(screen.getByRole("button",{name:"Save changes"}));
    expect(await screen.findByRole("heading",{name:"New heading"})).toBeInTheDocument();
    fireEvent.click(screen.getByRole("button",{name:"Edit comment"}));
    const reply=screen.getByRole("textbox",{name:"Edit raw Markdown: comment"});
    expect(reply).toHaveValue("**Reply**");
    fireEvent.change(reply,{target:{value:"**Updated reply**"}});
    fireEvent.click(screen.getByRole("button",{name:"Save changes"}));
    expect(await screen.findByText("Updated reply",{selector:"strong"})).toBeInTheDocument();
    fireEvent.click(screen.getByRole("button",{name:"Delete comment"}));
    expect(screen.getByText("Delete this comment?")).toBeInTheDocument();
    fireEvent.click(within(screen.getByRole("group",{name:"Confirm deletion"})).getByRole("button",{name:"Cancel"}));
    expect(screen.getByText("Updated reply")).toBeInTheDocument();
    fireEvent.click(screen.getByRole("button",{name:"Delete comment"}));
    fireEvent.click(within(screen.getByRole("group",{name:"Confirm deletion"})).getByRole("button",{name:"Delete"}));
    await waitFor(()=>expect(screen.queryByText("Updated reply")).toBeNull());
    fireEvent.click(screen.getByRole("button",{name:"Delete work log"}));
    fireEvent.click(within(screen.getByRole("group",{name:"Confirm deletion"})).getByRole("button",{name:"Delete"}));
    await waitFor(()=>expect(screen.queryByRole("heading",{name:"New heading"})).toBeNull());
    expect(request.mock.calls.some(([arg])=>arg.method==="DELETE"&&arg.path==="/tasks/task-1/work-log/log-edit")).toBe(true);
  });

  it("reads the current task definition beside the checklist and Work Log without opening Refine", async () => {
    let current = {
      ...task,
      detail: "Arrange the workshop lunch.",
      outcome: "Feed thirty guests.",
      scope: "Lunch only.",
      nonGoals: "No dinner order.",
      validationCriteria: "Confirm the dietary requirements.",
      checklist: [{ id: "check", body: "Call the kitchen", checked: false }],
      workLog: [{ id: "log", body: "Kitchen can serve two groups.", comments: [] }],
    };
    window.llmWikiApplication = { request: vi.fn(async () => response(current)) as never };
    const props = { taskId: "task-1", onClose: vi.fn(), onChanged: vi.fn() };
    const rendered = render(<TaskDetail {...props} />);
    await screen.findByRole("heading", { name: "Independent work" });

    const context = within(document.querySelector<HTMLElement>(".task-work-context")!);
    const log = within(document.querySelector<HTMLElement>(".task-work-log")!);
    expect(screen.getByRole("tab", { name: "Work" })).toHaveAttribute("aria-selected", "true");
    for (const value of [current.detail, current.outcome, current.scope, current.nonGoals, current.validationCriteria]) {
      expect(context.getByText(value)).toBeVisible();
    }
    expect(context.getByRole("checkbox", { name: "Call the kitchen" })).toBeEnabled();
    expect(log.getByText("Kitchen can serve two groups.")).toBeVisible();
    expect(log.getByLabelText("Work Log entry")).toBeEnabled();
    expect(screen.queryByLabelText("Refinement fixture")).not.toBeInTheDocument();

    current = { ...current, taskRevision: 3, scope: "Lunch and water." };
    rendered.rerender(<TaskDetail {...props} refreshKey={1} />);
    expect(await context.findByText("Lunch and water.")).toBeVisible();
    expect(context.queryByText("Lunch only.")).not.toBeInTheDocument();
    expect(screen.getByRole("tab", { name: "Work" })).toHaveAttribute("aria-selected", "true");
  });

  it("shows the acknowledged definition and checklist in Work even if the subsequent read is stale", async () => {
    const current = { ...task, detail: "Old detail", checklist: [{id:"old", body:"Old criterion", checked:false}], workLog:[{id:"log",body:"Preserved log",comments:[]}] };
    window.llmWikiApplication = { request: vi.fn(async () => response(current)) as never };
    const next = { id: task.id, taskRevision: 3, title:"Adopted title", detail:"Adopted detail", outcome:"Adopted goal", scope:"Adopted scope", nonGoals:"Adopted non-goals", validationCriteria:"Adopted criterion", checklist:[{id:"new",body:"Adopted criterion",checked:false}] };
    appliedEvent.current = {taskId:task.id, revision:3, cause:"preview_adopted", task:next};
    try {
      render(<TaskDetail taskId={task.id} onClose={vi.fn()} onChanged={vi.fn()} />);
      await screen.findByRole("heading", {name:"Independent work"});
      fireEvent.click(screen.getByRole("tab", {name:"Refine"}));
      fireEvent.click(await screen.findByRole("button",{name:"Apply saved preview"}));
      expect(await screen.findByRole("heading",{name:"Adopted title"})).toBeVisible();
      expect(screen.getByRole("tab",{name:"Work"})).toHaveAttribute("aria-selected","true");
      expect(screen.getByText("Adopted detail")).toBeVisible();
      expect(screen.getByRole("checkbox",{name:"Adopted criterion"})).toBeVisible();
      expect(screen.queryByRole("checkbox",{name:"Old criterion"})).not.toBeInTheDocument();
      expect(screen.getByText("Preserved log")).toBeVisible();
    } finally { appliedEvent.current = undefined; }
  });
  it("renders saved task definition Markdown in Work without opening Refine, and blocks unsafe markup", async () => {
    const current = {
      ...task,
      detail: "## Deployment plan\n\n**Review** the proposal and *keep evidence*.",
      outcome: "> A verified result",
      scope: "- API validation\n- Data check\n\n| Check | Status |\n| --- | --- |\n| Schema | Pending |",
      nonGoals: "Do not run `deploy --force`.\n\n[Unsafe](javascript:alert%281%29)\n\n![Remote image](https://example.test/pixel)\n\n<img src=\"https://example.test/pixel\" onerror=\"alert(1)\">",
      validationCriteria: "1. Confirm revision\n2. Verify logs\n\n```sh\ncheck --revision\n```",
      checklist: [{ id: "check", body: "Actual checklist", checked: false }],
      workLog: [{ id: "log", body: "Saved Work Log", comments: [] }],
    };
    window.llmWikiApplication = { request: vi.fn(async () => response(current)) as never };
    render(<TaskDetail taskId="task-1" onClose={vi.fn()} onChanged={vi.fn()} />);
    await screen.findByRole("heading", { name: "Independent work" });
    const definition = document.querySelector<HTMLElement>(".task-work-definition")!;
    const context = within(definition);
    expect(context.getByRole("heading", { name: "Deployment plan", level: 2 })).toBeVisible();
    expect(context.getByText("Review").tagName).toBe("STRONG");
    expect(context.getByText("keep evidence").tagName).toBe("EM");
    expect(context.getByText("API validation").closest("ul")).not.toBeNull();
    expect(context.getByText("Confirm revision").closest("ol")).not.toBeNull();
    expect(context.getByText("deploy --force").tagName).toBe("CODE");
    expect(context.getByText("check --revision").closest("pre")).not.toBeNull();
    expect(context.getByText("A verified result").closest("blockquote")).not.toBeNull();
    expect(context.getByRole("table")).toHaveTextContent("Schema");
    expect(context.queryByRole("link", { name: "Unsafe" })).not.toBeInTheDocument();
    expect(definition.querySelector('img[src*="example.test"], script, [onerror]')).toBeNull();
    expect(screen.getByRole("checkbox", { name: "Actual checklist" })).toBeEnabled();
    expect(screen.getByText("Saved Work Log")).toBeVisible();
    expect(screen.getByLabelText("Work Log entry")).toBeEnabled();
    expect(screen.getByRole("tab", { name: "Work" })).toHaveAttribute("aria-selected", "true");
  });

  it("keeps the composer separate and restores both Work pane scroll positions across tabs and remount", async () => {
    const current = { ...task, workLog: [{ id: "log", body: "Saved work", comments: [] }] };
    window.llmWikiApplication = { request: vi.fn(async () => response(current)) as never };
    const sessions = new Map<string, DetailSession>();
    const props = { taskId: "task-1", sessions, onClose: vi.fn(), onChanged: vi.fn() };
    const view = render(<TaskDetail {...props} />);
    await screen.findByText("Saved work");
    const list = screen.getByRole("region", { name: "Work Log entries" });
    const context = document.querySelector<HTMLElement>(".task-work-context")!;
    const composer = screen.getByLabelText("Work Log entry");
    expect(list).toContainElement(screen.getByText("Saved work"));
    expect(list).not.toContainElement(composer);
    fireEvent.change(composer, { target: { value: "Unsent work" } });
    list.scrollTop = 125;
    context.scrollTop = 42;
    fireEvent.scroll(list);
    fireEvent.scroll(context);
    fireEvent.click(screen.getByRole("tab", { name: "Refine" }));
    // A hidden panel may reset scroll in a browser; the explicit saved value is restored.
    list.scrollTop = 0;
    context.scrollTop = 0;
    fireEvent.click(screen.getByRole("tab", { name: "Work" }));
    expect(list.scrollTop).toBe(125);
    expect(context.scrollTop).toBe(42);
    expect(composer).toHaveValue("Unsent work");
    view.unmount();

    render(<TaskDetail {...props} />);
    expect(await screen.findByText("Saved work")).toBeVisible();
    expect(screen.getByRole("region", { name: "Work Log entries" }).scrollTop).toBe(125);
    expect(document.querySelector<HTMLElement>(".task-work-context")!.scrollTop).toBe(42);
    expect(screen.getByLabelText("Work Log entry")).toHaveValue("Unsent work");
  });

  it("shows a simple empty definition state without disrupting work entry", async () => {
    window.llmWikiApplication = { request: vi.fn(async () => response(task)) as never };
    render(<TaskDetail taskId="task-1" onClose={vi.fn()} onChanged={vi.fn()} />);
    expect(await screen.findByText("No additional Task details yet.")).toBeVisible();
    expect(screen.getByLabelText("Work Log entry")).toBeEnabled();
    expect(screen.getByLabelText("Checklist item")).toBeEnabled();
  });

  it("renders completed checklist, work evidence and definition as read-only", async () => {
    const completed = { ...task, state:"completed", checklist:[{id:"check",body:"Saved criterion",checked:true}], workLog:[{id:"log",body:"Saved evidence",comments:[]}] };
    window.llmWikiApplication = {request:vi.fn(async () => response(completed)) as never};
    render(<TaskDetail taskId="task-1" onClose={vi.fn()} onChanged={vi.fn()} />);
    await screen.findByRole("heading", {name:"Independent work"});
    fireEvent.click(screen.getByRole("tab", {name:"Work"}));
    fireEvent.click(screen.getByRole("button", {name:/Show completed|Show all/}));
    expect(document.querySelector('[data-control="task-checklist-toggle"]')).toBeDisabled();
    expect(document.querySelector('[data-control="task-worklog-text"]')).toBeDisabled();
    expect(document.querySelector('[data-control="task-comment-text"]')).toBeDisabled();
    fireEvent.click(screen.getByRole("tab", {name:"Refine"}));
    expect(document.querySelector('[data-control="task-definition-edit"]')).toBeDisabled();
    expect(document.querySelector('[data-control="task-transition-reopen"]')).toBeEnabled();
  });

  it("does not load saved sessions until the Sessions tab is opened", async () => {
    const request = vi.fn(({ path }: { path: string }) => path === "/tasks/task-1/work-sessions"
      ? Promise.resolve(response({ sessions: [] }))
      : Promise.resolve(response(task)));
    window.llmWikiApplication = { request: request as never };

    render(<TaskDetail taskId="task-1" onClose={vi.fn()} onChanged={vi.fn()} />);

    expect(await screen.findByRole("heading", { name: "Independent work" })).toBeVisible();
    expect(request).not.toHaveBeenCalledWith(expect.objectContaining({ path: "/tasks/task-1/work-sessions" }));

    fireEvent.click(screen.getByRole("tab", { name: "Sessions" }));

    await waitFor(() => expect(request).toHaveBeenCalledWith(expect.objectContaining({ path: "/tasks/task-1/work-sessions" })));
  });

  it("animates only an exact adopted title and keeps focus through later polling", async () => {
    let current = { ...task, title: "Draft task", taskRevision: 2 };
    window.llmWikiApplication = { request: vi.fn().mockImplementation(() => Promise.resolve(response(current))) };
    const rendered = render(<TaskDetail taskId="task-1" onClose={vi.fn()} onChanged={vi.fn()} />);
    const heading = await screen.findByRole("heading", { name: "Draft task" });
    heading.focus();

    current = { ...current, title: "Adopted task", taskRevision: 3 };
    rendered.rerender(<TaskDetail taskId="task-1" onClose={vi.fn()} onChanged={vi.fn()} refreshKey={1} application={{ taskId: "task-1", revision: 3, cause: "preview_adopted" }} />);
    await waitFor(() => expect(heading).toHaveTextContent("Adopted task"));
    const transition = heading.querySelector<HTMLElement>('[data-transitioning="title"]');
    expect(transition).toBeInTheDocument();
    expect(heading).toHaveFocus();
    const layer = transition?.querySelector("[data-content-layer='current']");
    if (layer) fireEvent.animationEnd(layer);

    current = { ...current, title: "Polled task", taskRevision: 4 };
    rendered.rerender(<TaskDetail taskId="task-1" onClose={vi.fn()} onChanged={vi.fn()} refreshKey={2} />);
    await waitFor(() => expect(heading).toHaveTextContent("Polled task"));
    expect(heading.querySelector('[data-transitioning="title"]')).not.toBeInTheDocument();
    expect(heading).toHaveFocus();
  });

  it("opens queued lineage automatically and polls again while its status is unchanged", async () => {
    const lineage = vi.fn()
      .mockResolvedValueOnce(response({ journeyStatus: { status: "running", jobId: "journey" } }))
      .mockResolvedValueOnce(response({ journeyStatus: { status: "running", jobId: "journey" } }))
      .mockResolvedValue(response({ journey: { events: [{ id: "work", type: "work_recorded", detail: { summary: "Saved source" } }], titles: [{ id: "work", title: "Work log" }] } }));
    window.llmWikiApplication = { request: vi.fn(({ path }: { path: string }) => path === "/tasks/task-1/lineage" ? lineage() : Promise.resolve(response(task))) };
    render(<TaskDetail taskId="task-1" onClose={vi.fn()} onChanged={vi.fn()} openJourney />);
    await screen.findByText("Loading…");
    await waitFor(() => expect(screen.getByRole("tab", { name: "Refine" })).toHaveAttribute("aria-selected", "true"));
    expect(document.querySelector('[data-control="task-lineage-details"]')).toHaveAttribute("open");
    await waitFor(() => expect(lineage).toHaveBeenCalledTimes(3), { timeout: 3000 });
    expect(await screen.findByRole("button", { name: "Work log" })).toBeVisible();
  });
  it("shows fallback provenance and lets a terminal journey job retry from the Queue", async () => {
    const request = vi.fn(({ path, method }: { path: string; method?: string }) => {
      if (path === "/tasks/task-1/lineage") return Promise.resolve(response({ journeyStatus: { status: "failed", jobId: "journey", error: "Provider unavailable" } }));
      if (path === "/jobs/journey/retry" && method === "POST") return Promise.resolve(response({ status: "queued" }));
      return Promise.resolve(response(task));
    });
    window.llmWikiApplication = { request: request as never };
    render(<TaskDetail taskId="task-1" onClose={vi.fn()} onChanged={vi.fn()} openJourney />);
    expect(await screen.findByText("Provider unavailable")).toBeVisible();
    fireEvent.click(screen.getByRole("button", { name: "Try again" }));
    await waitFor(() => expect(request).toHaveBeenCalledWith(expect.objectContaining({ path: "/jobs/journey/retry", method: "POST" })));
  });
  it("reloads an expanded journey after a locale change and ignores an older response", async () => {
    let resolveEnglish!: (value: ReturnType<typeof response>) => void;
    const english = new Promise<ReturnType<typeof response>>((resolve) => { resolveEnglish = resolve; });
    const current = { journey: { events: [{ id: "work", type: "work_recorded" }], titles: [{ id: "work", title: "현재 제목" }] } };
    const request = vi.fn(({ path, headers }: { path: string; headers?: Record<string, string> }) => path === "/tasks/task-1/lineage"
      ? headers?.["X-LLM-Wiki-Locale"] === "ko" ? Promise.resolve(response(current)) : english
      : Promise.resolve(response(task)));
    window.llmWikiApplication = { request: request as never };
    const originalLocale = document.documentElement.lang;
    document.documentElement.lang = "en";
    render(<TaskDetail taskId="task-1" onClose={vi.fn()} onChanged={vi.fn()} openJourney />);
    try {
      await waitFor(() => expect(request).toHaveBeenCalledWith(expect.objectContaining({path:"/tasks/task-1/lineage"})));
      await act(async () => { document.documentElement.lang = "ko"; });
      expect(await screen.findByRole("button", {name:"현재 제목"})).toBeVisible();
      await act(async () => { resolveEnglish(response({ journey: { events: [{ id: "work", type: "work_recorded" }], titles: [{ id: "work", title: "Old title" }] } })); });
      expect(screen.getByRole("button", {name:"현재 제목"})).toBeVisible();
      expect(screen.queryByRole("button", {name:"Old title"})).not.toBeInTheDocument();
    } finally { await act(async () => { document.documentElement.lang = originalLocale; }); }
  });
  it("shows lineage in Review and keeps the exact snapshot used by a Knowledge draft", async () => {
    const current = { journey: { events: [{ id: "current", type: "work_recorded" }], titles: [{ id: "current", title: "Newer current lineage" }] } };
    window.llmWikiApplication = { request: vi.fn(({ path }: { path: string }) => path === "/tasks/task-1/lineage"
      ? Promise.resolve(response(current))
      : Promise.resolve(response({ ...task, state: "completed", completion: { id: "done", evidence: "Verified" } }))) as never };
    render(<TaskDetail taskId="task-1" onClose={vi.fn()} onChanged={vi.fn()} queueKnowledgeDraft={{
      draftRevision: 1,
      bodyMarkdown: "# Draft",
      contentHash: "body-hash",
      sourceHash: "source-hash",
      state: "draft",
      lineage: { journey: { sourceHash: "journey-hash", modelStatus: "ai", journey: {
        events: [{ id: "exact", type: "decision_recorded" }],
        titles: [{ id: "exact", title: "Exact draft decision" }],
      } } },
    }} />);

    await screen.findByRole("tab", { name: "Review" });
    expect(screen.queryByText("This is the exact lineage snapshot used to create the current Knowledge draft.")).not.toBeInTheDocument();
    expect(screen.queryByRole("button", { name: "Exact draft decision" })).not.toBeInTheDocument();
    fireEvent.click(screen.getByRole("tab", { name: "Refine" }));
    fireEvent.click(screen.getByText("Lineage"));
    expect(await screen.findByRole("button", { name: "Newer current lineage" })).toBeVisible();
    expect(screen.queryByRole("button", { name: "Exact draft decision" })).not.toBeInTheDocument();
  });
  it("finds Tasks by title while keeping completed relationship targets read-only", async () => {
    const request = vi.fn().mockImplementation(({ path, method, body }: { path: string; method?: string; body?: string }) => {
      if (path === "/workbench") return Promise.resolve(response({ categories: [{ id: "General", label: "General", items: [
        { ...task, id: "recent-task", title: "Recent work", state: "in_progress" },
        { ...task, id: "completed-task", title: "Completed design notes", state: "completed" },
      ] }] }));
      if (path === "/tasks/task-1/relationships" && method === "POST") {
        expect(JSON.parse(body ?? "{}")).toMatchObject({ targetTaskId: "recent-task", kind: "related" });
      }
      return Promise.resolve(response(task));
    });
    window.llmWikiApplication = { request };
    render(<TaskDetail taskId="task-1" onClose={vi.fn()} onChanged={vi.fn()} />);

    fireEvent.click(await screen.findByRole("tab", { name: "Refine" }));
    fireEvent.click(screen.getByText("Connection details"));
    expect(await screen.findByRole("button", { name: /Recent work/ })).toBeVisible();
    expect(screen.getByRole("button", { name: /Completed design notes/ })).toBeVisible();
    expect(screen.queryByLabelText("Related Task ID")).not.toBeInTheDocument();
    fireEvent.change(screen.getByLabelText("Search Tasks"), { target: { value: "completed" } });
    expect(screen.queryByRole("button", { name: /Recent work/ })).not.toBeInTheDocument();
    expect(screen.getByRole("button", { name: /Completed design notes/ })).toBeDisabled();
    fireEvent.change(screen.getByLabelText("Search Tasks"), { target: { value: "recent" } });
    fireEvent.click(screen.getByRole("button", { name: /Recent work/ }));
    fireEvent.click(screen.getByRole("button", { name: "Link Task" }));
    await waitFor(() => expect(request).toHaveBeenCalledWith(expect.objectContaining({ path: "/tasks/task-1/relationships", method: "POST", body: expect.stringContaining("recent-task") })));
  });

  it("switches stored Task translations without fetching or overwriting canonical content", async () => {
    document.documentElement.lang = "ko";
    const request = vi.fn().mockResolvedValue(response({ ...task, title: "한국어 태스크",
      contentVersions: { ko: { title: "한국어 태스크" }, en: { title: "English Task" } } }));
    window.llmWikiApplication = { request };
    try {
      render(<TaskDetail taskId="task-1" onClose={vi.fn()} onChanged={vi.fn()} />);
      expect(await screen.findByRole("heading", { name: "한국어 태스크" })).toBeInTheDocument();
      const taskReads = () => request.mock.calls.filter(([req]) => req.path === "/tasks/task-1").length;
      const count = taskReads();
      await act(async () => { document.documentElement.lang = "en"; });
      expect(await screen.findByRole("heading", { name: "English Task" })).toBeInTheDocument();
      expect(taskReads()).toBe(count);
      fireEvent.click(screen.getByRole("tab", { name: "Refine" }));
      fireEvent.click(screen.getByRole("button", { name: "Edit" }));
      const titleInput = screen.getByLabelText("Title");
      expect(titleInput).toHaveValue("한국어 태스크");
      fireEvent.change(titleInput, { target: { value: "Unsaved title" } });
      await act(async () => { document.documentElement.lang = "ko"; });
      expect(titleInput).toHaveValue("Unsaved title");
      expect(document.querySelector('[data-control="task-draft-conflict"]')).toBeNull();
      expect(await screen.findByRole("heading", { name: "Unsaved title" })).toBeInTheDocument();
    } finally { document.documentElement.lang = "en"; }
  });

  it("renders saved and migrated image attachments while retaining file labels", async () => {
    const data = "iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAQAAAC1HAwCAAAAC0lEQVR42mP8/x8AAwMCAO+jRZkAAAAASUVORK5CYII=";
    const attachments = [
      { name: "screenshot.png", mediaType: "image/png", data },
      { name: "legacy-work-log-image", mediaType: "image/png", data },
      { name: "evidence.txt", mediaType: "text/plain", data: "aGVsbG8=" },
      { name: "missing.png", mediaType: "image/png", data: "" },
    ];
    window.llmWikiApplication = {
      request: vi.fn().mockResolvedValue(response({
        ...task,
        workLog: attachments.map((attachment, index) => ({ id: `entry-${index}`, body: "", attachment })),
      })),
    };
    render(<TaskDetail taskId="task-1" onClose={vi.fn()} onChanged={vi.fn()} />);

    for (const name of ["screenshot.png", "legacy-work-log-image"]) {
      expect(await screen.findByRole("img", { name })).toHaveAttribute("src", `data:image/png;base64,${data}`);
    }
    expect(screen.getAllByRole("img")).toHaveLength(2);
    expect(screen.getByText("evidence.txt")).toBeVisible();
    expect(screen.getByText("missing.png")).toBeVisible();
  });

  it("opens a screenshot thumbnail above the Task and dismisses on image click, Escape, and backdrop", async () => {
    const attachment = { name: "screenshot.png", mediaType: "image/png", data: "aGVsbG8=" };
    window.llmWikiApplication = { request: vi.fn(async () => response({ ...task, workLog: [{ id: "image-entry", body: "Screenshot evidence", attachment }] })) as never };
    const onClose = vi.fn();
    render(<TaskDetail taskId="task-1" onClose={onClose} onChanged={vi.fn()} />);
    const opener = await screen.findByRole("button", { name: "Open full-size image: screenshot.png" });
    const mainDialog = screen.getByRole("dialog", { name: "Independent work" });
    const show = async () => {
      opener.focus();
      fireEvent.click(opener);
      const popup = await screen.findByRole("dialog", { name: "screenshot.png" });
      expect(mainDialog).toHaveAttribute("inert");
      expect(within(popup).getByRole("img", { name: "screenshot.png" })).toHaveAttribute("src", "data:image/png;base64,aGVsbG8=");
      expect(within(popup).getByRole("button", { name: "Close image" })).toHaveFocus();
      return popup;
    };
    const verifyClose = async () => {
      await waitFor(() => expect(screen.queryByRole("dialog", { name: "screenshot.png" })).toBeNull());
      expect(mainDialog).not.toHaveAttribute("inert");
      await waitFor(() => expect(opener).toHaveFocus());
      expect(onClose).not.toHaveBeenCalled();
    };
    const popup = await show();
    fireEvent.click(within(popup).getByRole("button", { name: "Close image: screenshot.png" }));
    await verifyClose();
    await show();
    fireEvent.keyDown(document.activeElement!, { key: "Escape" });
    await verifyClose();
    await show();
    fireEvent.click(document.querySelector('[data-control="task-worklog-image-overlay"]')!);
    await verifyClose();
  });

  it("queues an existing image and refreshes both summaries without losing unsaved input", async () => {
    const image = { id: "image-entry", attachment: { name: "legacy-work-log-image", mediaType: "image/png", data: "aGVsbG8=" } };
    let queued = false;
    let completed = false;
    const request = vi.fn().mockImplementation(({ path, method }: { path: string; method?: string }) => {
      if (path === "/work-log/image-entry/image-summary" && method === "POST") {
        queued = true;
        return Promise.resolve(response({ id: "image-job", status: "queued" }));
      }
      return Promise.resolve(response({ ...task, workLog: [{ ...image,
        ...(queued ? { imageSummaryJob: { id: "image-job", status: completed ? "completed" : "running" } } : {}),
        ...(completed ? { imageSummary: "Screenshot evidence", imageSummaryVersions: { en: { image_summary: "Screenshot evidence" }, ko: { image_summary: "스크린샷 작업 근거" } } } : {}),
      }] }));
    });
    window.llmWikiApplication = { request };
    render(<TaskDetail taskId="task-1" onClose={vi.fn()} onChanged={vi.fn()} />);
    fireEvent.change(await screen.findByLabelText("Work Log entry"), { target: { value: "Unsent evidence" } });
    fireEvent.click(screen.getByRole("button", { name: "Summarize image · Korean + English" }));
    await screen.findByText("Generating Korean and English summaries in the AI queue…");
    completed = true;
    await screen.findByText("Screenshot evidence", {}, { timeout: 3000 });
    expect(screen.getByLabelText("Work Log entry")).toHaveValue("Unsent evidence");
    expect(request.mock.calls.filter(([input]) => input.path === "/work-log/image-entry/image-summary")).toHaveLength(1);
    try {
      await act(async () => { document.documentElement.lang = "ko"; });
      expect(await screen.findByText("스크린샷 작업 근거")).toBeVisible();
      expect(screen.queryByText("Screenshot evidence")).not.toBeInTheDocument();
    } finally {
      await act(async () => { document.documentElement.lang = "en"; });
    }
  });

  it("keeps the saved image available after a failed summary and allows retry", async () => {
    window.llmWikiApplication = { request: vi.fn().mockResolvedValue(response({ ...task, workLog: [{
      id: "failed-image", attachment: { name: "screen.png", mediaType: "image/png", data: "aGVsbG8=" },
      imageSummaryJob: { id: "failed-job", status: "failed", error: "Provider unavailable" },
    }] })) };
    render(<TaskDetail taskId="task-1" onClose={vi.fn()} onChanged={vi.fn()} />);
    expect(await screen.findByRole("img", { name: "screen.png" })).toBeVisible();
    expect(screen.getByText("Image summary was not completed. Retry here or in the AI queue.")).toBeVisible();
    expect(screen.getByRole("button", { name: "Summarize image · Korean + English" })).toBeEnabled();
  });

  it("opens the exact image entry from Queue even when the Task is already on Review", async () => {
    window.llmWikiApplication = { request: vi.fn().mockResolvedValue(response({ ...task, workLog: [{ id: "image-entry", body: "Image evidence", imageSummary: "A saved summary" }] })) };
    const props = { taskId: "task-1", onClose: vi.fn(), onChanged: vi.fn() };
    const view = render(<TaskDetail {...props} />);
    await screen.findByText("Image evidence");
    fireEvent.click(screen.getByRole("tab", { name: "Review" }));
    view.rerender(<TaskDetail {...props} queueImageSummary={{ entryId: "image-entry" }} />);
    expect(await screen.findByText("A saved summary")).toBeVisible();
    expect(screen.getByRole("tab", { name: "Work" })).toHaveAttribute("aria-selected", "true");
    expect(document.querySelector('[data-work-log-entry="image-entry"]')).toHaveFocus();
  });

  it("opens the exact saved session and Run from its Work Log execution link", async () => {
    const workSession = { id: "session-a", taskId: "task-1", title: "Investigation", provider: "codex" as const, model: "gpt-5.6-sol", approvalMode: "ask" as const, workspacePath: "/project", createdAt: "2026-09-22T00:00:00Z", updatedAt: "2026-09-22T00:00:00Z" };
    const run = { id: "run-a", taskId: "task-1", sessionId: "session-a", instruction: "Inspect evidence", status: "succeeded" as const, stopRequested: false, provider: "codex" as const, model: "gpt-5.6-sol", workspacePath: "/project", evidence: [], formalRequests: [], workLogEntryId: "linked-log", workLogSyncState: "synced" as const, revision: 1, finalReport: "Evidence checked" };
    execution.subscribe.mockResolvedValue({ runs: [run], activeRunId: null, selectedRun: run });
    window.llmWikiApplication = { request: vi.fn().mockImplementation(({ path }: { path: string }) => {
      if (path === "/tasks/task-1/work-sessions") return Promise.resolve(response({ sessions: [workSession] }));
      if (path === "/tasks/task-1/work-sessions/session-a") return Promise.resolve(response({ session: workSession, entries: [] }));
      return Promise.resolve(response({ ...task, workLog: [{ id: "linked-log", body: "Codex evidence", execution: { runId: "run-a", sessionId: "session-a", status: "succeeded", provider: "codex", model: "gpt-5.6-sol", evidence: [], artifacts: [], limitations: [], syncState: "synced" } }] }));
    }) };
    render(<TaskDetail taskId="task-1" onClose={vi.fn()} onChanged={vi.fn()} />);
    fireEvent.click(await screen.findByText("Original execution and evidence"));
    fireEvent.click(await screen.findByRole("button", { name: "Open execution" }));
    expect(await screen.findByRole("tab", { name: "Sessions" })).toHaveAttribute("aria-selected", "true");
    await waitFor(() => expect(execution.subscribe).toHaveBeenCalledWith({ taskId: "task-1", sessionId: "session-a", runId: "run-a" }, expect.any(Function)));
    const executionHeading = await screen.findByRole("heading", { name: "Run status: Finished" });
    await waitFor(() => expect(executionHeading).toHaveFocus());
    fireEvent.click(screen.getByRole("button", { name: "Open Work Log entry" }));
    await waitFor(() => expect(screen.getByRole("tab", { name: "Work" })).toHaveAttribute("aria-selected", "true"));
    expect(document.querySelector('[data-work-log-entry="linked-log"]')).toHaveFocus();
  });

  it("attributes model reports separately from observed execution evidence and retains terminal recovery context", async () => {
    const execution = { runId: "run-unverified", sessionId: "session-unverified", status: "needs_attention" as const, provider: "codex" as const, model: "gpt-5.6-sol", evidence: [{ id: "event-1", kind: "command", status: "completed", label: "Focused check", summary: "Exited with code 0" }], artifacts: ["reports/result.txt"], limitations: ["Final provider state was not recovered"], syncState: "synced" as const };
    window.llmWikiApplication = { request: vi.fn().mockResolvedValue(response({ ...task, workLog: [{ id: "execution-log", body: "Run requested", execution }] })) };
    render(<TaskDetail taskId="task-1" onClose={vi.fn()} onChanged={vi.fn()} />);
    fireEvent.click(await screen.findByText("Original execution and evidence"));
    expect(await screen.findByText(/Needs attention/)).toBeVisible();
    expect(screen.getByText("Codex final report is unavailable for this terminal Run.")).toBeVisible();
    expect(screen.getByRole("heading", { name: "Observed provider evidence" })).toBeVisible();
    expect(screen.getByText("Focused check: Exited with code 0")).toBeVisible();
    expect(screen.getByRole("heading", { name: "Artifacts" })).toBeVisible();
    expect(screen.getByText("reports/result.txt")).toBeVisible();
    expect(screen.getByRole("heading", { name: "Unresolved limitations" })).toBeVisible();
    expect(screen.getAllByText("Final provider state was not recovered")).toHaveLength(2);
  });

  it("labels the Work Log execution status and report attribution in Korean", async () => {
    document.documentElement.lang = "ko";
    window.llmWikiApplication = { request: vi.fn().mockResolvedValue(response({ ...task, workLog: [{ id: "reported-log", body: "작업 요청", execution: { runId: "run-reported", sessionId: "session-reported", status: "succeeded", provider: "codex", model: "gpt-5.6-sol", reportExcerpt: "모델 보고", evidence: [], artifacts: [], limitations: [], syncState: "synced" } }] })) };
    try {
      render(<TaskDetail taskId="task-1" onClose={vi.fn()} onChanged={vi.fn()} />);
      fireEvent.click(await screen.findByText("원본 실행 기록과 증거"));
      expect(await screen.findByText(/완료됨/)).toBeVisible();
      expect(screen.getByRole("heading", { name: "모델이 작성한 최종 보고서" })).toBeVisible();
      expect(screen.getByText("모델 보고")).toBeVisible();
    } finally {
      document.documentElement.lang = "en";
    }
  });

  it("mounts original evidence on native disclosure and keeps drafts and focus on retoggle", async () => {
    const loggedTask = { ...task, workLog: [{
      id: "folded-log", createdAt: "2026-01-16T18:45:00Z", body: "Original request",
      execution: { runId: "folded-run", sessionId: "folded-session", status: "succeeded", provider: "codex",
        model: "synthetic", reportExcerpt: "Deferred original report", evidence: [], artifacts: [], limitations: [], syncState: "synced" },
    }] };
    window.llmWikiApplication = { request: vi.fn(({path}: {path:string}) => Promise.resolve(
      response(path === "/workbench" ? {categories:[]} : loggedTask))) as never };
    render(<TaskDetail taskId="task-1" onClose={vi.fn()} onChanged={vi.fn()} />);
    const summary = await screen.findByText("Original execution and evidence");
    const details = summary.closest("details")!;
    const entry = screen.getByRole("textbox", {name:"Work Log entry"});
    const comment = screen.getByRole("textbox", {name:"Comment folded-log"});
    fireEvent.change(entry, {target:{value:"unsaved note"}});
    fireEvent.change(comment, {target:{value:"unsaved comment"}});
    expect(details.open).toBe(false);
    expect(details.querySelector(".work-log-execution-summary")).toBeNull();

    // jsdom does not perform native keyboard activation; preserve the summary
    // element and dispatch the native toggle by changing the open property.
    summary.focus();
    details.open = true;
    expect(await screen.findByText("Deferred original report")).toBeVisible();
    expect(summary).toHaveFocus();
    details.open = false;
    await waitFor(() => expect(details.querySelector(".work-log-execution-summary")).toBeNull());
    expect(summary).toHaveFocus();
    expect(entry).toHaveValue("unsaved note");
    expect(comment).toHaveValue("unsaved comment");
    details.open = true;
    expect(await screen.findByText("Deferred original report")).toBeVisible();
  });

  it("shows Work Log entries newest first with exact locale date/time, stable ties and invalid fallback", async () => {
    const loggedTask = {
      ...task,
      workLog: [
        { id: "older", body: "Older evidence", createdAt: "2026-01-15T10:30:00Z" },
        { id: "newer", body: "Newer evidence", createdAt: "2026-01-16T18:45:00Z" },
        { id: "same", body: "Same instant", createdAt: "2026-01-16T12:45:00-06:00" },
        { id: "invalid", body: "Invalid timestamp", createdAt: "not-a-date" },
      ],
    };
    window.llmWikiApplication = { request: vi.fn().mockResolvedValue(response(loggedTask)) };
    const previous = document.documentElement.lang;
    const props = {taskId:"task-1", onClose:vi.fn(), onChanged:vi.fn()};
    const dates = ["2026-01-16T18:45:00Z", "2026-01-16T12:45:00-06:00", "2026-01-15T10:30:00Z", "not-a-date"];
    const entries = () => [...document.querySelectorAll<HTMLElement>(".log-entry")];
    try {
      document.documentElement.lang = "en";
      const view = render(<TaskDetail {...props}/>);
      await screen.findByText("Newer evidence");
      expect(entries().map(entry => entry.querySelector("p")?.textContent)).toEqual([
        "Newer evidence", "Same instant", "Older evidence", "Invalid timestamp",
      ]);
      expect(entries().map(entry => entry.querySelector("time")?.getAttribute("dateTime"))).toEqual(dates);
      expect(entries().map(entry => entry.querySelector("time")?.textContent)).toEqual(dates.map(date => formatSystemTime(date,"en")));
      document.documentElement.lang = "ko";
      view.rerender(<TaskDetail {...props}/>);
      expect(entries().map(entry => entry.querySelector("time")?.textContent)).toEqual(dates.map(date => formatSystemTime(date,"ko")));
    } finally {
      document.documentElement.lang = previous;
    }
  });

  it("presents Task detail as a focused modal", async () => {
    window.llmWikiApplication = { request: vi.fn().mockResolvedValue(response(task)) };
    render(<TaskDetail taskId="task-1" onClose={vi.fn()} onChanged={vi.fn()} />);

    const detail = await screen.findByRole("dialog", { name: "Independent work" });
    expect(detail).toHaveAttribute("aria-modal", "true");
    expect(document.querySelector("[data-task-detail-modal='true']")).toBeInTheDocument();
  });

  it("keeps dependent mutations inert until the current revision is rendered", async () => {
    let finishWorkLog!: (value: ReturnType<typeof response>) => void;
    const workLog = new Promise<ReturnType<typeof response>>((resolve) => {
      finishWorkLog = resolve;
    });
    const request = vi.fn().mockImplementation(({ path, method }: { path: string; method?: string }) =>
      path === "/tasks/task-1/work-log" && method === "POST"
        ? workLog
        : Promise.resolve(response(task)),
    );
    window.llmWikiApplication = { request };
    render(
      <TaskDetail taskId="task-1" onClose={vi.fn()} onChanged={vi.fn()} />,
    );
    const workLogField = await screen.findByLabelText("Work Log entry");
    fireEvent.change(workLogField, { target: { value: "Revision-bound evidence" } });
    fireEvent.click(workLogField.parentElement!.querySelector("button")!);
    const detail = screen.getByLabelText("Independent work");
    await waitFor(() => expect(detail).toHaveAttribute("aria-busy", "true"));

    const decisionField = screen.getByLabelText("Decision");
    fireEvent.change(decisionField, { target: { value: "Must wait" } });
    fireEvent.click(decisionField.parentElement!.querySelector("button")!);
    expect(request.mock.calls.some(([input]) => input.path === "/tasks/task-1/decisions")).toBe(false);

    finishWorkLog(response(task));
    await waitFor(() => expect(detail).toHaveAttribute("aria-busy", "false"));
  });

  it("requires authored completion evidence and permits work before readiness is resolved", async () => {
    const request = vi.fn().mockResolvedValue(response(task));
    window.llmWikiApplication = { request };
    render(
      <TaskDetail taskId="task-1" onClose={vi.fn()} onChanged={vi.fn()} />,
    );
    await screen.findByText("Independent work");
    fireEvent.click(screen.getByRole("tab", { name: "Review" }));
    fireEvent.click(screen.getByRole("tab", { name: "Refine" }));
    expect(screen.getAllByText("Scope")).toHaveLength(1);
    expect(screen.getAllByText("Validation criteria")).toHaveLength(1);
    expect(screen.getByText("Missing")).toBeVisible();
    expect(screen.queryByText("validationCriteria")).not.toBeInTheDocument();
    fireEvent.click(screen.getByRole("tab", { name: "Review" }));
    expect(
      screen.getByRole("button", { name: "Complete Task" }),
    ).toBeDisabled();
    fireEvent.change(screen.getByLabelText("Completion evidence"), {
      target: { value: "Validated in a real workflow" },
    });
    expect(screen.getByRole("button", { name: "Complete Task" })).toBeEnabled();
    fireEvent.click(screen.getByRole("tab", { name: "Work" }));
    fireEvent.change(screen.getByLabelText("Work Log entry"), {
      target: { value: "Started gathering evidence" },
    });
    fireEvent.click(document.querySelector('[data-control="task-worklog-add"]')!);
    await waitFor(() =>
      expect(request).toHaveBeenCalledWith(
        expect.objectContaining({
          path: "/tasks/task-1/work-log",
          method: "POST",
        }),
      ),
    );
  });

  it("adds Work Log entries on Enter and leaves IME Enter for composition", async () => {
    const request = vi.fn().mockResolvedValue(response(task));
    window.llmWikiApplication = { request };
    render(<TaskDetail taskId="task-1" onClose={vi.fn()} onChanged={vi.fn()} />);
    const field = await screen.findByLabelText("Work Log entry");
    fireEvent.change(field, { target: { value: "Keyboard evidence" } });
    fireEvent.keyDown(field, { key: "Enter" });
    await waitFor(() => expect(request).toHaveBeenCalledWith(expect.objectContaining({ path: "/tasks/task-1/work-log", method: "POST" })));
    const workLogsBeforeIme = request.mock.calls.filter(([arg]) => arg.path === "/tasks/task-1/work-log").length;
    fireEvent.change(field, { target: { value: "Composing text" } });
    fireEvent.keyDown(field, { key: "Enter", isComposing: true });
    expect(field).toHaveValue("Composing text");
    expect(request.mock.calls.filter(([arg]) => arg.path === "/tasks/task-1/work-log")).toHaveLength(workLogsBeforeIme);
  });

  it.each([
    ["Checklist item", "/tasks/task-1/checklist"],
    ["Comment log-1", "/work-log/log-1/comments"],
  ])("submits %s on Enter, guarding empty input and IME composition", async (label, path) => {
    const request = vi.fn().mockResolvedValue(response({
      ...task, workLog: [{ id: "log-1", body: "Existing work" }],
    }));
    window.llmWikiApplication = { request };
    render(<TaskDetail taskId="task-1" onClose={vi.fn()} onChanged={vi.fn()} />);
    const field = await screen.findByLabelText(label);
    fireEvent.change(field, { target: { value: "   " } });
    fireEvent.keyDown(field, { key: "Enter" });
    fireEvent.change(field, { target: { value: "추가할 내용" } });
    fireEvent.keyDown(field, { key: "Enter", isComposing: true });
    fireEvent.keyDown(field, { key: "Enter", keyCode: 229 });
    expect(request.mock.calls.filter(([arg]) => arg.method === "POST")).toHaveLength(0);
    expect(field).toHaveValue("추가할 내용");
    fireEvent.keyDown(field, { key: "Enter" });
    await waitFor(() => expect(request).toHaveBeenCalledWith(expect.objectContaining({ path, method: "POST" })));
    await waitFor(() => expect(field).toHaveValue(""));
    expect(request.mock.calls.filter(([arg]) => arg.method === "POST")).toHaveLength(1);
  });

  it("attaches an image pasted from the clipboard and submits an image-only Work Log", async () => {
    const request = vi.fn().mockResolvedValue(response(task));
    window.llmWikiApplication = { request };
    render(<TaskDetail taskId="task-1" onClose={vi.fn()} onChanged={vi.fn()} />);
    const field = await screen.findByLabelText("Work Log entry");
    const image = new File(["screenshot"], "Screenshot.png", { type: "image/png" });
    Object.defineProperty(image, "arrayBuffer", { value: async () => new TextEncoder().encode("screenshot").buffer });
    fireEvent.paste(field, {
      clipboardData: {
        items: [{ type: "image/png", getAsFile: () => image }],
      },
    });

    expect(await screen.findByText("Attach image or file: Screenshot.png")).toBeVisible();
    const workLogAdd = document.querySelector<HTMLButtonElement>('[data-control="task-worklog-add"]')!;
    expect(workLogAdd).toBeEnabled();
    fireEvent.click(workLogAdd);

    await waitFor(() => {
      const workLog = request.mock.calls
        .map(([input]) => input)
        .find((input) => input.path === "/tasks/task-1/work-log" && input.method === "POST");
      expect(JSON.parse(workLog.body)).toMatchObject({
        expectedTaskRevision: 2,
        body: "",
        attachment: { name: "Screenshot.png", mediaType: "image/png" },
      });
    });
  });

  it("leaves plain text paste available and preserves an existing file attachment", async () => {
    window.llmWikiApplication = { request: vi.fn().mockResolvedValue(response(task)) };
    render(<TaskDetail taskId="task-1" onClose={vi.fn()} onChanged={vi.fn()} />);
    const field = await screen.findByLabelText("Work Log entry");
    const existing = new File(["evidence"], "evidence.txt", { type: "text/plain" });
    fireEvent.change(screen.getByLabelText("Attach image or file"), { target: { files: [existing] } });
    const paste = createEvent.paste(field, {
      clipboardData: { items: [{ type: "text/plain", getAsFile: () => null }] },
    });
    fireEvent(field, paste);

    expect(paste.defaultPrevented).toBe(false);
    expect(screen.getByText("Attach image or file: evidence.txt")).toBeVisible();
  });

  it("sends the current Task revision and the checkbox event value", async () => {
    const checklistTask = {
      ...task,
      checklist: [{ id: "check-1", body: "Verify result", checked: false }],
    };
    const request = vi.fn().mockResolvedValue(response(checklistTask));
    window.llmWikiApplication = { request };
    render(
      <TaskDetail taskId="task-1" onClose={vi.fn()} onChanged={vi.fn()} />,
    );

    fireEvent.click(await screen.findByRole("checkbox", { name: "Verify result" }));

    await waitFor(() => {
      const checklistUpdate = request.mock.calls
        .map(([input]) => input)
        .find(
          (input) =>
            input.path === "/tasks/task-1/checklist/check-1" &&
            input.method === "PUT",
        );
      expect(JSON.parse(checklistUpdate.body)).toMatchObject({
        expectedTaskRevision: 2,
        checked: true,
        body: "Verify result",
      });
    });
  });

  it("maps an authored decision to the append-only decision contract", async () => {
    const request = vi.fn().mockResolvedValue(response(task));
    window.llmWikiApplication = { request };
    render(
      <TaskDetail taskId="task-1" onClose={vi.fn()} onChanged={vi.fn()} />,
    );
    const decisionField = await screen.findByLabelText("Decision");
    fireEvent.change(decisionField, {
      target: { value: "Ship deliberately" },
    });
    fireEvent.click(decisionField.parentElement!.querySelector("button")!);

    await waitFor(() => {
      const decision = request.mock.calls
        .map(([input]) => input)
        .find((input) => input.path === "/tasks/task-1/decisions");
      expect(JSON.parse(decision.body)).toMatchObject({
        expectedTaskRevision: 2,
        kind: "user",
        payload: { body: "Ship deliberately" },
      });
    });
  });

  it("retains a dirty Task definition while a Work Log refreshes the persisted snapshot", async () => {
    const refreshed = { ...task, taskRevision: 3, workLog: [{ id: "log-1", body: "Independent evidence" }] };
    const request = vi.fn().mockImplementation(({ path, method }: { path: string; method?: string }) =>
      path === "/tasks/task-1/work-log" && method === "POST"
        ? Promise.resolve(response({ id: "task-1", taskRevision: 3 }))
        : Promise.resolve(response(refreshed)),
    );
    window.llmWikiApplication = { request };
    render(<TaskDetail taskId="task-1" onClose={vi.fn()} onChanged={vi.fn()} />);
    fireEvent.click(await screen.findByRole("tab", { name: "Refine" }));
    fireEvent.click(screen.getByRole("button", { name: "Edit" }));
    const title = await screen.findByLabelText("Title");
    fireEvent.change(title, { target: { value: "Keep this edited title" } });
    fireEvent.change(screen.getByLabelText("Work Log entry"), { target: { value: "Independent evidence" } });
    fireEvent.click(document.querySelector('[data-control="task-worklog-add"]')!);
    await waitFor(() => expect(screen.getByLabelText("Title")).toHaveValue("Keep this edited title"));
    expect(screen.getByText("Independent evidence")).toBeInTheDocument();
    fireEvent.click(screen.getByRole("button", { name: "Save changes" }));
    await waitFor(() => {
      const revise = request.mock.calls.map(([input]) => input).find((input) => input.path === "/tasks/task-1/revisions");
      expect(JSON.parse(revise.body)).toMatchObject({ expectedTaskRevision: 3, patch: { title: "Keep this edited title" } });
    });
  });

  it("keeps the panel open when a dirty close is cancelled", async () => {
    const onClose = vi.fn();
    window.llmWikiApplication = { request: vi.fn().mockResolvedValue(response(task)) };
    render(<TaskDetail taskId="task-1" onClose={onClose} onChanged={vi.fn()} />);
    fireEvent.click(await screen.findByRole("tab", { name: "Refine" }));
    fireEvent.click(screen.getByRole("button", { name: "Edit" }));
    fireEvent.change(await screen.findByLabelText("Title"), { target: { value: "Unsaved title" } });
    fireEvent.click(screen.getByRole("button", { name: "Close Task detail" }));
    expect(screen.getByRole("alertdialog")).toBeInTheDocument();
    fireEvent.click(screen.getByRole("button", { name: "Keep editing" }));
    expect(onClose).not.toHaveBeenCalled();
    expect(screen.getByLabelText("Title")).toHaveValue("Unsaved title");
  });
});

const control = (id: string) => {
  if (id.startsWith("task-revision-")) {
    const details = document.querySelector('[data-control="task-detail-tab-details"]') as HTMLElement | null;
    if (details) fireEvent.click(details);
    const edit = document.querySelector('[data-control="task-definition-edit"]') as HTMLElement | null;
    if (edit) fireEvent.click(edit);
  }
  return document.querySelector<HTMLElement>(`[data-control="${id}"]`)!;
};
describe("Task draft protection", () => {
  it("keeps all definition inputs through independent Work Log and comment refresh", async () => {
    let current = { ...task, detail: "Original", workLog: [{ id: "log", body: "Existing", comments: [] }] };
    const request = vi.fn().mockImplementation(({ method }: { method?: string }) => {
      if (method === "POST") {
        current = { ...current, workLog: [...current.workLog, { id: `added-${current.workLog.length}`, body: "Added", comments: [] }] };
        return Promise.resolve(response({ id: "new-entry" }));
      }
      return Promise.resolve(response(current));
    });
    window.llmWikiApplication = { request };
    render(<TaskDetail taskId={task.id} onClose={vi.fn()} onChanged={vi.fn()} />);
    await screen.findByText(task.title);
    for (const name of ["title", "detail", "outcome", "scope", "non-goals", "criteria"]) {
      fireEvent.change(control(`task-revision-${name}`), { target: { value: `Edited ${name}` } });
    }
    fireEvent.change(control("task-worklog-text"), { target: { value: "Add work" } });
    fireEvent.click(control("task-worklog-add"));
    await waitFor(() => expect(document.querySelector(".task-detail")).toHaveAttribute("aria-busy", "false"));
    fireEvent.change(control("task-comment-text"), { target: { value: "Comment" } });
    fireEvent.click(control("task-comment-add"));
    await waitFor(() => expect(request.mock.calls.some(([arg]) => arg.path === "/work-log/log/comments")).toBe(true));
    for (const name of ["title", "detail", "outcome", "scope", "non-goals", "criteria"]) expect(control(`task-revision-${name}`)).toHaveValue(`Edited ${name}`);
    expect(document.querySelector(".task-draft-conflict")).not.toBeInTheDocument();
  });

  it("uses the original revision, retains failed input, then requires explicit overlapping rebase", async () => {
    let current = { ...task, detail: "Original" };
    let conflict = true;
    const request = vi.fn().mockImplementation(({ path, method, body }: { path: string; method?: string; body?: string }) => {
      if (path.endsWith("/revisions") && method === "POST") {
        if (conflict) {
          current = { ...current, taskRevision: 3, detail: "External" };
          return Promise.resolve({ ...response({ detail: "head_conflict: currentRevision=3" }), ok: false, status: 409 });
        }
        const patch = JSON.parse(body!).patch;
        current = { ...current, ...patch, taskRevision: 4 };
        return Promise.resolve(response({ id: task.id, taskRevision: 4, title: current.title, detail: current.detail, outcome: "", scope: "", nonGoals: "", validationCriteria: "" }));
      }
      return Promise.resolve(response(current));
    });
    const close = vi.fn();
    window.llmWikiApplication = { request };
    render(<TaskDetail taskId={task.id} onClose={close} onChanged={vi.fn()} />);
    await screen.findByText(task.title);
    fireEvent.change(control("task-revision-detail"), { target: { value: "Local" } });
    fireEvent.click(control("task-detail-close"));
    fireEvent.click(control("task-draft-guard-save"));
    await screen.findByText("External");
    expect(close).not.toHaveBeenCalled();
    expect(control("task-revision-detail")).toHaveValue("Local");
    expect(JSON.parse(request.mock.calls.find(([arg]) => arg.path.endsWith("/revisions"))![0].body).expectedTaskRevision).toBe(2);
    expect(control("task-draft-guard-save")).toBeDisabled();
    fireEvent.click(control("task-draft-keep-mine"));
    conflict = false;
    fireEvent.click(control("task-draft-guard-save"));
    await waitFor(() => expect(close).toHaveBeenCalledOnce());
    const writes = request.mock.calls.filter(([arg]) => arg.path.endsWith("/revisions"));
    expect(JSON.parse(writes[1][0].body).expectedTaskRevision).toBe(3);
  });

  it("saves normalized response fields and retains aggregate state when the follow-up GET fails", async () => {
    let saved = false;
    window.llmWikiApplication = { request: vi.fn().mockImplementation(({ path }: { path: string }) => {
      if (path.endsWith("/revisions")) {
        saved = true;
        return Promise.resolve(response({ id: task.id, taskRevision: 3, title: task.title, detail: "Normalized", outcome: "", scope: "", nonGoals: "", validationCriteria: "" }));
      }
      if (saved) return Promise.reject(new Error("Offline"));
      return Promise.resolve(response(task));
    }) };
    render(<TaskDetail taskId={task.id} onClose={vi.fn()} onChanged={vi.fn()} />);
    await screen.findByText(task.title);
    fireEvent.change(control("task-revision-detail"), { target: { value: "  Normalized  " } });
    fireEvent.click(control("task-revision-save"));
    await screen.findByText(/Changes saved, but/);
    expect(control("task-revision-detail")).toHaveValue("Normalized");
    expect(document.querySelector(".task-detail")).toHaveAttribute("data-task-state", "in_progress");
    expect(control("task-revision-save")).toBeDisabled();
  });

  it("keeps editing on Escape prompt cancellation and closes only after discard", async () => {
    window.llmWikiApplication = { request: vi.fn().mockResolvedValue(response(task)) };
    const close = vi.fn();
    render(<TaskDetail taskId={task.id} onClose={close} onChanged={vi.fn()} />);
    await screen.findByText(task.title);
    fireEvent.change(control("task-revision-detail"), { target: { value: "Uncommitted" } });
    fireEvent.keyDown(control("task-revision-detail"), { key: "Escape" });
    fireEvent.click(control("task-draft-guard-keep-editing"));
    expect(close).not.toHaveBeenCalled();
    expect(control("task-revision-detail")).toHaveValue("Uncommitted");
    fireEvent.click(control("task-detail-close"));
    fireEvent.click(control("task-draft-guard-discard"));
    expect(close).toHaveBeenCalledOnce();
  });
});

it("localizes calculated readiness text but preserves authored reasons", async () => {
  document.documentElement.lang = "ko";
  try {
    window.llmWikiApplication = { request: vi.fn().mockResolvedValue(response({ ...task, readinessEntries: [
      { key: "prerequisites", status: "resolved", reason: "No explicit prerequisite", provenance: "calculated" },
      { key: "scope", status: "missing", reason: "User-authored rationale" },
    ] })) };
    render(<TaskDetail taskId={task.id} onClose={vi.fn()} onChanged={vi.fn()} />);
    fireEvent.click(await screen.findByRole("tab", { name: "다듬기" }));
    await screen.findByText("명시된 선행 조건 없음");
    expect(screen.getByText("User-authored rationale")).toBeVisible();
    expect(screen.queryByText("No explicit prerequisite")).not.toBeInTheDocument();
    expect(screen.getByLabelText("범위 사유")).toBeInTheDocument();
  } finally { document.documentElement.lang = "en"; }
});

it("rebases a disjoint refresh before save and lets the user discard overlapping values", async () => {
  let current = { ...task, detail: "Original" };
  let overlap = false;
  const request = vi.fn().mockImplementation(({ path, method, body }: { path: string; method?: string; body?: string }) => {
    if (path.endsWith("/work-log") && method === "POST") {
      current = { ...current, taskRevision: current.taskRevision + 1, title: "External title", detail: overlap ? "External detail" : current.detail };
      return Promise.resolve(response({ id: "entry" }));
    }
    if (path.endsWith("/revisions")) {
      current = { ...current, ...JSON.parse(body!).patch, taskRevision: current.taskRevision + 1 };
      return Promise.resolve(response({ ...current, outcome: "", scope: "", nonGoals: "", validationCriteria: "" }));
    }
    return Promise.resolve(response(current));
  });
  window.llmWikiApplication = { request };
  render(<TaskDetail taskId={task.id} onClose={vi.fn()} onChanged={vi.fn()} />);
  await screen.findByText(task.title);
  fireEvent.change(control("task-revision-detail"), { target: { value: "Local" } });
  fireEvent.change(control("task-worklog-text"), { target: { value: "Evidence" } });
  fireEvent.click(control("task-worklog-add"));
  await screen.findAllByText("External title");
  await waitFor(() => expect(document.querySelector(".task-detail")).toHaveAttribute("aria-busy", "false"));
  fireEvent.click(control("task-revision-save"));
  await waitFor(() => expect(control("task-revision-save")).toBeDisabled());
  expect(JSON.parse(request.mock.calls.find(([arg]) => arg.path.endsWith("/revisions"))![0].body)).toMatchObject({ expectedTaskRevision: 3, patch: { detail: "Local" } });
  await waitFor(() => expect(document.querySelector(".task-detail")).toHaveAttribute("aria-busy", "false"));
  overlap = true;
  fireEvent.change(control("task-revision-detail"), { target: { value: "Another local" } });
  fireEvent.change(control("task-worklog-text"), { target: { value: "More evidence" } });
  fireEvent.click(control("task-worklog-add"));
  await screen.findByText("External detail");
  await waitFor(() => expect(document.querySelector(".task-detail")).toHaveAttribute("aria-busy", "false"));
  fireEvent.click(control("task-draft-use-latest"));
  expect(control("task-revision-detail")).toHaveValue("External detail");
  expect(control("task-revision-save")).toBeDisabled();
});

it("mounts the stored Knowledge review without generating while inspecting it", async () => {
  const completedTask = { ...task, state: "completed" as const };
  const projection = {
    taskId: task.id,
    pointers: { currentPrivateRevision: 1 },
    versions: [{
      revision: 1, derivationKind: "generated", articleType: "guide", title: "Mounted Knowledge",
      bodyMarkdown: "# Mounted Knowledge\n\nStored article.", contentHash: "content-1",
      generationSnapshotHash: "snapshot-1", freshness: "current", qualityState: "valid",
      modelStatus: "enhanced", createdAt: "2026-09-26T12:00:00Z",
      applicability: { summary: "Use for mounted review.", representativeQuestions: [], helpsWith: [], conditions: [], exclusions: [] },
      result: { article: { type: "guide", title: "Mounted Knowledge", finalOutcomes: [], bodyMarkdown: "# Mounted Knowledge\n\nStored article.", applicability: { summary: "Use for mounted review.", representativeQuestions: [], helpsWith: [], conditions: [], exclusions: [] }, claimBindings: [], assumptionBindings: [] }, ideas: [], qualityFindings: [] },
    }],
    ideas: [],
  };
  const request = vi.fn(({ path }: { path: string }) => Promise.resolve(response(path.endsWith("/knowledge") ? projection : completedTask)));
  window.llmWikiApplication = { request: request as never };

  render(<TaskDetail taskId={task.id} onClose={vi.fn()} onChanged={vi.fn()} />);

  expect(await screen.findByRole("heading", { name: "Mounted Knowledge", level: 3 })).toBeVisible();
  expect(screen.getByText("Stored article.")).toBeVisible();
  expect(document.querySelector('[data-control="conflict-review-run"]')).not.toBeInTheDocument();
  expect(request.mock.calls.some(([input]) => input.path.includes("conflict"))).toBe(false);
  expect(request).toHaveBeenCalledWith(expect.objectContaining({ path: "/tasks/task-1/knowledge", method: "GET" }));
  expect(request.mock.calls.some(([input]) => input.path.endsWith("/knowledge/drafts"))).toBe(false);
});

it("saves an unsaved Knowledge edit as a new version before closing", async () => {
  const completedTask = { ...task, state: "completed" as const };
  const makeVersion = (revision: number, bodyMarkdown: string) => ({
    revision, parentRevision: revision > 1 ? revision - 1 : undefined, derivationKind: revision > 1 ? "edited" : "generated",
    articleType: "guide", title: "Guarded Knowledge", bodyMarkdown, contentHash: `content-${revision}`,
    generationSnapshotHash: "snapshot-1", freshness: "current", qualityState: "valid", modelStatus: "enhanced",
    createdAt: `2026-09-2${revision}T12:00:00Z`,
    applicability: { summary: "Use for guarded review.", representativeQuestions: [], helpsWith: [], conditions: [], exclusions: [] },
    result: { article: { type: "guide", title: "Guarded Knowledge", finalOutcomes: [], bodyMarkdown, applicability: { summary: "Use for guarded review.", representativeQuestions: [], helpsWith: [], conditions: [], exclusions: [] }, claimBindings: [], assumptionBindings: [] }, ideas: [], qualityFindings: [] },
  });
  let versions = [makeVersion(1, "# Original")];
  const request = vi.fn(({ path, method, body }: { path: string; method?: string; body?: string }) => {
    if (path.endsWith("/correction") && method === "POST") {
      expect(JSON.parse(body ?? "{}")).toMatchObject({ expectedContentHash: "content-1", expectedSourceHash: "snapshot-1", bodyMarkdown: "# Retained edit" });
      versions = [...versions, makeVersion(2, "# Retained edit")];
      return Promise.resolve(response({ draftRevision: 2, contentHash: "content-2", bodyMarkdown: "# Retained edit", state: "draft" }));
    }
    if (path.endsWith("/knowledge")) return Promise.resolve(response({ taskId: task.id, pointers: { currentPrivateRevision: versions.length }, versions, ideas: [] }));
    return Promise.resolve(response(completedTask));
  });
  const close = vi.fn();
  window.llmWikiApplication = { request: request as never };
  render(<TaskDetail taskId={task.id} onClose={close} onChanged={vi.fn()} />);

  await screen.findByRole("heading", { name: "Guarded Knowledge", level: 3 });
  fireEvent.click(screen.getByRole("button", { name: "Edit current draft" }));
  fireEvent.change(screen.getByRole("textbox", { name: "Edit current draft" }), { target: { value: "# Retained edit" } });
  fireEvent.click(screen.getByRole("button", { name: "Close Task detail" }));
  expect(screen.getByRole("alertdialog", { name: "Unsaved Task changes" })).toBeVisible();
  fireEvent.click(screen.getByRole("button", { name: "Keep editing" }));
  await waitFor(() => expect(document.querySelector(".knowledge-review")).toHaveFocus());
  expect(screen.getByRole("textbox", { name: "Edit current draft" })).toHaveValue("# Retained edit");
  fireEvent.click(screen.getByRole("button", { name: "Close Task detail" }));
  fireEvent.click(screen.getByRole("button", { name: "Save" }));

  await waitFor(() => expect(close).toHaveBeenCalledOnce());
  expect(request.mock.calls.filter(([input]) => input.path.endsWith("/correction"))).toHaveLength(1);
});

describe("Task detail tabs and workbench sessions", () => {
  it.each([
    ["task", "Work"],
    ["completed", "Review"],
  ] as const)("opens %s Tasks on the %s tab", async (state, tabName) => {
    window.llmWikiApplication = {
      request: vi.fn().mockResolvedValue(response({ ...task, state })),
    };

    render(<TaskDetail taskId={task.id} onClose={vi.fn()} onChanged={vi.fn()} />);

    await waitFor(() =>
      expect(screen.getByRole("tab", { name: tabName })).toHaveAttribute("aria-selected", "true"),
    );
  });

  it("shows definition prose first and only exposes fields while editing", async () => {
    window.llmWikiApplication = {
      request: vi.fn().mockResolvedValue(response({
        ...task,
        state: "task",
        detail: "A concise definition for the work.",
        outcome: "A usable result.",
      })),
    };

    render(<TaskDetail taskId={task.id} onClose={vi.fn()} onChanged={vi.fn()} />);

    fireEvent.click(await screen.findByRole("tab", { name: "Refine" }));
    await screen.findByText("A concise definition for the work.");
    expect(screen.queryByLabelText("Title")).not.toBeInTheDocument();
    expect(screen.queryByLabelText("Detail")).not.toBeInTheDocument();
    fireEvent.click(screen.getByRole("button", { name: "Edit" }));
    expect(screen.getByLabelText("Title")).toHaveValue(task.title);
    expect(screen.getByLabelText("Detail")).toHaveValue("A concise definition for the work.");
  });

  it("retains the chosen tab after a readiness mutation refreshes the Task", async () => {
    const request = vi.fn().mockResolvedValue(response(task));
    window.llmWikiApplication = { request };
    render(<TaskDetail taskId={task.id} onClose={vi.fn()} onChanged={vi.fn()} />);

    fireEvent.click(await screen.findByRole("tab", { name: "Refine" }));
    const reason = await screen.findByLabelText("Scope Reason");
    fireEvent.change(reason, { target: { value: "Not relevant to this discovery task" } });
    fireEvent.click(screen.getAllByRole("button", { name: "Not applicable" })[0]);

    await waitFor(() =>
      expect(request).toHaveBeenCalledWith(expect.objectContaining({ method: "POST" })),
    );
    await waitFor(() =>
      expect(screen.getByRole("tab", { name: "Refine" })).toHaveAttribute("aria-selected", "true"),
    );
  });

  it("restores an unsent work entry and attachment when the same Task remounts", async () => {
    const sessions = new Map<string, DetailSession>();
    window.llmWikiApplication = { request: vi.fn().mockResolvedValue(response(task)) };
    const first = render(<TaskDetail taskId={task.id} onClose={vi.fn()} onChanged={vi.fn()} sessions={sessions} />);
    const entry = await screen.findByLabelText("Work Log entry");
    const attachment = new File(["evidence"], "evidence.txt", { type: "text/plain" });
    fireEvent.change(entry, { target: { value: "Unsent evidence" } });
    fireEvent.change(screen.getByLabelText("Attach image or file"), { target: { files: [attachment] } });
    await screen.findByText("Attach image or file: evidence.txt");
    await waitFor(() => expect(sessions.get(task.id)?.entry).toBe("Unsent evidence"));
    first.unmount();

    render(<TaskDetail taskId={task.id} onClose={vi.fn()} onChanged={vi.fn()} sessions={sessions} />);
    expect(await screen.findByLabelText("Work Log entry")).toHaveValue("Unsent evidence");
    expect(screen.getByText("Attach image or file: evidence.txt")).toBeVisible();
  });

  it("keeps workbench session drafts isolated by Task", async () => {
    const sessions = new Map<string, DetailSession>();
    const secondTask = { ...task, id: "task-2", title: "Separate work" };
    window.llmWikiApplication = {
      request: vi.fn().mockImplementation(({ path }: { path: string }) =>
        Promise.resolve(response(path.endsWith("task-2") ? secondTask : task)),
      ),
    };
    const first = render(<TaskDetail taskId={task.id} onClose={vi.fn()} onChanged={vi.fn()} sessions={sessions} />);
    fireEvent.change(await screen.findByLabelText("Work Log entry"), { target: { value: "Task one draft" } });
    await waitFor(() => expect(sessions.get(task.id)?.entry).toBe("Task one draft"));
    first.unmount();

    render(<TaskDetail taskId={secondTask.id} onClose={vi.fn()} onChanged={vi.fn()} sessions={sessions} />);
    expect(await screen.findByLabelText("Work Log entry")).toHaveValue("");
    expect(screen.queryByText("Task one draft")).not.toBeInTheDocument();
  });

  it("discards a definition draft before closing so reopening starts clean", async () => {
    const sessions = new Map<string, DetailSession>();
    const close = vi.fn();
    window.llmWikiApplication = { request: vi.fn().mockResolvedValue(response({ ...task, detail: "Original detail" })) };
    const first = render(<TaskDetail taskId={task.id} onClose={close} onChanged={vi.fn()} sessions={sessions} />);
    fireEvent.click(await screen.findByRole("tab", { name: "Refine" }));
    fireEvent.click(screen.getByRole("button", { name: "Edit" }));
    fireEvent.change(screen.getByLabelText("Detail"), { target: { value: "Discard this edit" } });
    fireEvent.click(screen.getByRole("button", { name: "Close Task detail" }));
    fireEvent.click(screen.getByRole("button", { name: "Discard" }));
    expect(close).toHaveBeenCalledOnce();
    first.unmount();

    render(<TaskDetail taskId={task.id} onClose={vi.fn()} onChanged={vi.fn()} sessions={sessions} />);
    await screen.findByText("Original detail");
    expect(screen.queryByLabelText("Detail")).not.toBeInTheDocument();
    fireEvent.click(screen.getByRole("button", { name: "Edit" }));
    expect(screen.getByLabelText("Detail")).toHaveValue("Original detail");
  });

  it("moves the tab selection with arrow, Home, and End keys", async () => {
    window.llmWikiApplication = { request: vi.fn().mockResolvedValue(response(task)) };
    render(<TaskDetail taskId={task.id} onClose={vi.fn()} onChanged={vi.fn()} />);

    const work = await screen.findByRole("tab", { name: "Work" });
    fireEvent.keyDown(work, { key: "ArrowRight" });
    await waitFor(() => expect(screen.getByRole("tab", { name: "Sessions" })).toHaveAttribute("aria-selected", "true"));
    fireEvent.keyDown(screen.getByRole("tab", { name: "Sessions" }), { key: "ArrowRight" });
    await waitFor(() => expect(screen.getByRole("tab", { name: "Refine" })).toHaveAttribute("aria-selected", "true"));
    fireEvent.keyDown(screen.getByRole("tab", { name: "Refine" }), { key: "End" });
    await waitFor(() => expect(screen.getByRole("tab", { name: "Review" })).toHaveAttribute("aria-selected", "true"));
    fireEvent.keyDown(screen.getByRole("tab", { name: "Review" }), { key: "Home" });
    await waitFor(() => expect(screen.getByRole("tab", { name: "Work" })).toHaveAttribute("aria-selected", "true"));
    fireEvent.keyDown(screen.getByRole("tab", { name: "Work" }), { key: "ArrowLeft" });
    await waitFor(() => expect(screen.getByRole("tab", { name: "Review" })).toHaveAttribute("aria-selected", "true"));
  });
});

it("refreshes persisted Task Work Log when a session Run completes before opening its log", async () => {
  const workSession = { id:"recording-session",taskId:task.id,title:"Recording",provider:"codex" as const,model:"gpt-5.6-sol",approvalMode:"ask" as const,workspacePath:"/project",createdAt:"2026-10-23T10:00:00Z",updatedAt:"2026-10-23T10:00:00Z" };
  const running = { id:"recording-run",taskId:task.id,sessionId:workSession.id,instruction:"Synthetic saved work",status:"running" as const,stopRequested:false,provider:"codex" as const,model:workSession.model,workspacePath:"/project",evidence:[],formalRequests:[],workLogEntryId:"new-session-log",workLogSyncState:"pending" as const,revision:1 };
  const finished = {...running,status:"succeeded" as const,workLogSyncState:"synced" as const,revision:2,finalReport:"Synthetic saved result"};
  type Snapshot=import("../../types/taskWorkbench").TaskExecutionSnapshot;
  let notify!:(snapshot:Snapshot)=>void;
  execution.subscribe.mockImplementation(async (_input:unknown,onSnapshot:(snapshot:Snapshot)=>void)=>{notify=onSnapshot;return {runs:[running],activeRunId:running.id,selectedRun:running};});
  let persisted:import("../../types/taskWorkbench").TaskAggregate={...task,workLog:[]};
  const request=vi.fn(async({path}:{path:string})=>{
    if(path.endsWith("work-sessions"))return response({sessions:[workSession]});
    if(path.endsWith(workSession.id))return response({session:workSession,entries:[]});
    return response(JSON.parse(JSON.stringify(persisted)));
  });
  window.llmWikiApplication={request:request as never};
  render(<TaskDetail taskId={task.id} onClose={vi.fn()} onChanged={vi.fn()}/>);
  fireEvent.change(await screen.findByLabelText("Work Log entry"),{target:{value:"Unsaved work note"}});
  fireEvent.click(await screen.findByRole("tab",{name:"Sessions"}));
  await screen.findByRole("heading",{name:"Run status: Running"});
  // Native persistence has succeeded, independently of the mounted Task snapshot.
  persisted={...task,workLog:[{id:"new-session-log",body:"Synthetic saved result",comments:[],execution:{runId:finished.id,sessionId:workSession.id,status:"succeeded",provider:"codex",model:workSession.model,evidence:[],artifacts:[],limitations:[],syncState:"synced"}}]};
  await act(async()=>notify({revision:2,runs:[finished],activeRunId:null,selectedRun:finished}));
  fireEvent.click(screen.getByRole("button",{name:"Open Work Log entry"}));
  await waitFor(()=>expect(document.querySelector('[data-work-log-entry="new-session-log"]')).toHaveFocus());
  expect(screen.getByLabelText("Work Log entry")).toHaveValue("Unsaved work note");
});

it("refreshes a pending Work Log summary in the open Work tab and stops when its job finishes",async()=>{
  vi.useFakeTimers();
  let persisted={...task,workLog:[{id:"summary-log",body:"Summary pending",distillationJob:{id:"summary-job",status:"running"}}]};
  const request=vi.fn(async()=>response(JSON.parse(JSON.stringify(persisted))));
  window.llmWikiApplication={request:request as never};
  const view=render(<TaskDetail taskId={task.id} onClose={vi.fn()} onChanged={vi.fn()}/>);
  try{
    await act(async()=>{});
    expect(screen.getByText("Summary pending")).toBeVisible();
    persisted={...task,workLog:[{id:"summary-log",body:"Summary available",distillationJob:{id:"summary-job",status:"succeeded"}}]};
    await act(async()=>vi.advanceTimersByTimeAsync(1000));
    expect(screen.getByText("Summary available")).toBeVisible();
    const count=request.mock.calls.length;
    await act(async()=>vi.advanceTimersByTimeAsync(5000));
    expect(request).toHaveBeenCalledTimes(count);
  }finally{view.unmount();vi.useRealTimers();}
});

it("coalesces simultaneous session invalidation and repeated log-open reads",async()=>{
  const saved={id:"coalesced-session",taskId:task.id,title:"Coalesced",provider:"codex" as const,model:"gpt-5.6-sol",approvalMode:"ask" as const,workspacePath:"/project",createdAt:"2026-10-23T10:00:00Z",updatedAt:"2026-10-23T10:00:00Z"};
  const run={id:"coalesced-run",taskId:task.id,sessionId:saved.id,instruction:"Check",status:"running" as const,stopRequested:false,provider:"codex" as const,model:saved.model,workspacePath:"/project",evidence:[],formalRequests:[],workLogEntryId:"coalesced-log",workLogSyncState:"pending" as const,revision:1};
  let notify!:(snapshot:import("../../types/taskWorkbench").TaskExecutionSnapshot)=>void;
  execution.subscribe.mockImplementation(async(_input:unknown,callback:typeof notify)=>{notify=callback;return{runs:[run],activeRunId:run.id,selectedRun:run};});
  let block=false;let reads=0;let release!:(value:ReturnType<typeof response>)=>void;
  let persisted:import("../../types/taskWorkbench").TaskAggregate={...task};
  window.llmWikiApplication={request:vi.fn(async({path}:{path:string})=>{
    if(path.endsWith("work-sessions"))return response({sessions:[saved]});
    if(path.endsWith(saved.id))return response({session:saved,entries:[]});
    if(path===`/tasks/${task.id}`){reads++;if(block)return new Promise<ReturnType<typeof response>>(resolve=>{release=resolve;});}
    return response(JSON.parse(JSON.stringify(persisted)));
  }) as never};
  render(<TaskDetail taskId={task.id} onClose={vi.fn()} onChanged={vi.fn()}/>);
  fireEvent.click(await screen.findByRole("tab",{name:"Sessions"}));
  await screen.findByRole("heading",{name:"Run status: Running"});
  await waitFor(()=>expect(reads).toBe(2));
  block=true;
  const finished={...run,status:"succeeded" as const,workLogSyncState:"synced" as const,revision:2};
  await act(async()=>notify({revision:2,runs:[finished],activeRunId:null,selectedRun:finished}));
  expect(reads).toBe(3);
  fireEvent.click(screen.getByRole("button",{name:"Open Work Log entry"}));
  fireEvent.click(screen.getByRole("button",{name:"Open Work Log entry"}));
  expect(reads).toBe(3);
  // A second persisted revision during the read requires one trailing read.
  await act(async()=>notify({revision:3,runs:[{...finished,revision:3}],activeRunId:null,selectedRun:{...finished,revision:3}}));
  expect(reads).toBe(3);
  persisted={...task,workLog:[{id:"coalesced-log",body:"Coalesced saved result"}]};block=false;
  await act(async()=>release(response({...task})));
  await waitFor(()=>expect(document.querySelector('[data-work-log-entry="coalesced-log"]')).toHaveFocus());
  expect(reads).toBe(4);
});

it("ignores an old Task's pending log-open refresh after switching modal identity",async()=>{
 const saved={id:"stale-session",taskId:task.id,title:"Stale",provider:"codex" as const,model:"gpt-5.6-sol",approvalMode:"ask" as const,workspacePath:"/project",createdAt:"2026-10-23T10:00:00Z",updatedAt:"2026-10-23T10:00:00Z"};
 const run={id:"stale-run",taskId:task.id,sessionId:saved.id,instruction:"Check",status:"succeeded" as const,stopRequested:false,provider:"codex" as const,model:saved.model,workspacePath:"/project",evidence:[],formalRequests:[],workLogEntryId:"old-task-log",workLogSyncState:"synced" as const,revision:1};
 execution.subscribe.mockResolvedValue({runs:[run],activeRunId:null,selectedRun:run});
 let block=false;let release!:(value:ReturnType<typeof response>)=>void;
 const second={...task,id:"task-2",title:"Second modal Task",workLog:[{id:"second-log",body:"Second Task evidence"}]};
 window.llmWikiApplication={request:vi.fn(async({path}:{path:string})=>{
  if(path.endsWith("work-sessions"))return response({sessions:[saved]});
  if(path.endsWith(saved.id))return response({session:saved,entries:[]});
  if(path==="/tasks/task-2")return response(second);
  if(path===`/tasks/${task.id}`&&block)return new Promise<ReturnType<typeof response>>(resolve=>{release=resolve;});
  return response({...task});
 }) as never};
 const view=render(<TaskDetail key={task.id} taskId={task.id} onClose={vi.fn()} onChanged={vi.fn()}/>);
 fireEvent.click(await screen.findByRole("tab",{name:"Sessions"}));
 await screen.findByRole("heading",{name:"Run status: Finished"});await act(async()=>{});
 block=true;fireEvent.click(screen.getByRole("button",{name:"Open Work Log entry"}));
 view.rerender(<TaskDetail key="task-2" taskId="task-2" onClose={vi.fn()} onChanged={vi.fn()}/>);
 await screen.findByRole("heading",{name:"Second modal Task"});
 await act(async()=>release(response({...task,workLog:[{id:"old-task-log",body:"Old Task response"}]})));
 expect(screen.getByText("Second Task evidence")).toBeVisible();
 expect(screen.queryByText("Old Task response")).not.toBeInTheDocument();
 expect(screen.getByRole("tab",{name:"Work"})).toHaveAttribute("aria-selected","true");
});

it("rereads saved Work Log when keyboard navigation returns to Work",async()=>{
 execution.subscribe.mockResolvedValue({runs:[],activeRunId:null,selectedRun:null});
 let persisted:import("../../types/taskWorkbench").TaskAggregate={...task,workLog:[]};
 window.llmWikiApplication={request:vi.fn(async({path}:{path:string})=>path.endsWith("work-sessions")?response({sessions:[]}):response(JSON.parse(JSON.stringify(persisted)))) as never};
 render(<TaskDetail taskId={task.id} onClose={vi.fn()} onChanged={vi.fn()}/>);
 fireEvent.click(await screen.findByRole("tab",{name:"Sessions"}));
 persisted={...task,workLog:[{id:"keyboard-log",body:"Saved while another tab was open"}]};
 fireEvent.keyDown(screen.getByRole("tab",{name:"Sessions"}),{key:"ArrowLeft"});
 expect(await screen.findByText("Saved while another tab was open")).toBeVisible();
});

it("keeps refresh through the runnable Queue gap before its next Run appears",async()=>{
 vi.useFakeTimers();
 let persisted:import("../../types/taskWorkbench").TaskAggregate={...task,workLog:[],workLogRefreshPending:true};
 const request=vi.fn(async()=>response(JSON.parse(JSON.stringify(persisted))));window.llmWikiApplication={request:request as never};
 const view=render(<TaskDetail taskId={task.id} onClose={vi.fn()} onChanged={vi.fn()}/>);
 try{
  await act(async()=>{});
  persisted={...task,workLogRefreshPending:false,workLog:[{id:"queued-log",body:"Queued follow-up saved"}]};
  await act(async()=>vi.advanceTimersByTimeAsync(1000));
  expect(screen.getByText("Queued follow-up saved")).toBeVisible();
  const count=request.mock.calls.length;await act(async()=>vi.advanceTimersByTimeAsync(5000));expect(request).toHaveBeenCalledTimes(count);
 }finally{view.unmount();vi.useRealTimers();}
});

it("offers reviewed stop-and-complete from the normal Task completion button",async()=>{
 Object.defineProperty(HTMLDialogElement.prototype,'showModal',{configurable:true,value:function(this:HTMLDialogElement){this.open=true;}});
 Object.defineProperty(HTMLDialogElement.prototype,'close',{configurable:true,value:function(this:HTMLDialogElement){this.open=false;}});
 completion.preview.mockResolvedValue({taskId:task.id,taskRevision:2,taskState:"in_progress",reviewHash:"review",runs:[{id:"run",instruction:"Finish draft",status:"running"}],queued:[],responses:[]});
 window.llmWikiApplication={request:vi.fn(async request=>request.path.endsWith("/completions")?{...response({detail:"active_task_execution"}),ok:false,status:409}:response(task)) as never};
 await act(async()=>{render(<TaskDetail taskId={task.id} onClose={vi.fn()} onChanged={vi.fn()}/>);});
 const reviewTab=document.querySelector<HTMLButtonElement>('[data-control="task-detail-tab-review"]');
 expect(reviewTab).toBeInTheDocument();
 await act(async()=>{fireEvent.click(reviewTab!);});
 const evidence=document.querySelector<HTMLTextAreaElement>('[data-control="task-completion-evidence"]')!;
 expect(evidence).toHaveAccessibleName("Completion evidence");
 fireEvent.change(evidence,{target:{value:"Report saved"}});
 await act(async()=>{fireEvent.click(document.querySelector<HTMLButtonElement>('[data-control="task-completion-complete"]')!);});
 expect(completion.preview).toHaveBeenCalledWith(task.id);
 const dialog=document.querySelector<HTMLDialogElement>('.task-stop-complete-dialog')!;
 expect(dialog.open).toBe(true);
 expect(dialog.querySelector("h2")).toHaveTextContent("Stop executions and complete?");
 expect(dialog).toHaveTextContent("Finish draft");expect(completion.control).not.toHaveBeenCalled();
});
