import runtime from '../../public/runtime/jobs.js?raw';
import { afterEach, expect, it, vi } from 'vitest';

type Job = { id: string; status: string; task_kind: string; entity_type: string; entity_id: string; result_interface: string; error?: { message: string } };

function renderShell() {
  document.body.innerHTML = '<button id="queue-toggle"></button><section id="queue-panel" hidden><header><button></button></header></section><section id="queue-list"></section><button data-view="ai-setup"></button><button data-view="workbench"></button><aside id="queue-toast" hidden><button></button><strong id="queue-toast-title"></strong></aside><button id="alert-toggle"></button><section id="alert-panel" hidden><header><button></button></header></section><span id="alert-badge"></span><section id="alert-list"></section><span id="organize-status"></span>';
}

const notificationListeners:EventListener[]=[];
afterEach(()=>{for(const listener of notificationListeners.splice(0))window.removeEventListener('llm-wiki:notifications-changed',listener);});
function startRuntime(api: (path: string, options?: { method?: string }) => Promise<unknown>, options: { t?: (key: string) => string; showNotice?: ReturnType<typeof vi.fn>; onJobEvent?: (refresh: () => void) => void } = {}) {
  const $ = (selector: string) => document.querySelector(selector) as HTMLElement;
  const noop = vi.fn();
  window.llmWikiFormatSystemTime = () => 'now';
  const original=window.addEventListener;
  const spy=vi.spyOn(window,'addEventListener').mockImplementation((type,listener,options)=>{
    if(type==='llm-wiki:notifications-changed'&&typeof listener==='function')notificationListeners.push(listener);
    original.call(window,type,listener,options);
  });
  try { new Function('api', '$', 'esc', 't', 'preview', 'activeLocale', 'chatTarget', 'chatModal', 'itemDetailModal', 'applicationEvents', 'renderExploreWork', 'openSolutionDetail', 'loadBoard', 'showCompletionReviewResult', 'showConflictReviewResult', 'showNotice', 'searchArchivedDocument', 'loadWorkbenchContext', 'openCompletedWorkspace', 'setPreviewTab', runtime)(
    api, $, (value: unknown) => String(value), options.t ?? ((key: string) => key), (value: string) => value, 'en', null, { open: false }, { open: false }, (_url: string, _type: string, refresh: () => void) => { options.onJobEvent?.(refresh); return { signal: new AbortController().signal }; }, noop, noop, noop, noop, noop, options.showNotice ?? noop, noop, noop, noop,
  ); } finally { spy.mockRestore(); }
}

const tick = () => new Promise((resolve) => setTimeout(resolve, 0));

it('CB-038 renders production Queue and notification actions before dispatching their real handlers', async () => {
  renderShell();
  const api = vi.fn(async (path: string, options?: { method?: string }) => {
    if (path === '/jobs') return { jobs: [
      { id: 'running', status: 'running', task_kind: 'workbench_organization', entity_type: 'workbench', entity_id: 'current', result_interface: 'workbench' },
      { id: 'failed', status: 'failed', task_kind: 'workflow_draft', entity_type: 'captures', entity_id: 'capture', result_interface: 'none', error: { message: 'Configure an API key in AI setup before using AI' } },
      { id: 'ready', status: 'completed', task_kind: 'workflow_draft', entity_type: 'captures', entity_id: 'capture', result_interface: 'workbench' },
    ] };
    if (path === '/notifications') return { unread_count: 1, notifications: [{ id: 'notice', title: 'Ready', job_id: 'ready' }] };
    if (options?.method === 'POST') return {};
    if (path.endsWith('/result')) return { result: { organized: 1 } };
    return {};
  });
  startRuntime(api);
  await tick();
  expect(document.querySelectorAll('[data-job-action="cancel"]')).toHaveLength(1);
  expect(document.querySelectorAll('[data-job-action="retry"]')).toHaveLength(1);
  expect(document.querySelector('[data-job-action="setup"]')).toHaveTextContent('Open AI setup');
  expect(document.querySelector('.queue-provider-help')).toHaveTextContent('No API key is configured. Save your connection details in AI setup, then retry.');
  expect(document.querySelector<HTMLButtonElement>('[data-job-action="result"]:not(:disabled)')).not.toBeNull();
  document.querySelector<HTMLButtonElement>('[data-job-action="cancel"]')!.click();
  document.querySelector<HTMLButtonElement>('[data-job-action="retry"]')!.click();
  const setup = document.querySelector<HTMLButtonElement>('[data-job-action="setup"]')!;
  const navigate = vi.fn();
  document.querySelector('[data-view="ai-setup"]')!.addEventListener('click', navigate);
  setup.click();
  expect(navigate).toHaveBeenCalledOnce();
  document.querySelector<HTMLButtonElement>('[data-job-action="result"]:not(:disabled)')!.click();
  document.querySelector<HTMLButtonElement>('[data-notification-action="open"]')!.click();
  document.querySelector<HTMLButtonElement>('[data-notification-action="dismiss"]')!.click();
  await tick();
  expect(api).toHaveBeenCalledWith('/jobs/running/cancel', { method: 'POST' });
  expect(api).toHaveBeenCalledWith('/jobs/failed/retry', { method: 'POST' });
  expect(api).toHaveBeenCalledWith('/notifications/notice/read', { method: 'POST' });
  expect(api).toHaveBeenCalledWith('/notifications/notice/dismiss', { method: 'POST' });
  expect(document.getElementById('queue-panel')?.hidden).toBe(true);
  document.querySelector<HTMLButtonElement>('#queue-toggle')!.click();
  expect(document.getElementById('queue-panel')?.hidden).toBe(false);
  document.querySelector<HTMLButtonElement>('#alert-toggle')!.click();
  expect(document.getElementById('alert-panel')?.hidden).toBe(false);
});

it('CB-038 localizes the known native missing-key recovery copy in Korean', async () => {
  renderShell();
  const translations: Record<string, string> = {
    'queue.provider_missing': 'API 키가 설정되지 않았습니다. AI 설정에서 연결 정보를 저장한 뒤 다시 시도하세요.',
    'queue.open_ai_setup': 'AI 설정 열기',
    'queue.task.knowledge_translation': 'Knowledge 번역',
  };
  startRuntime(async (path: string) => path === '/jobs'
    ? { jobs: [{ id: 'missing', status: 'failed', task_kind: 'knowledge_translation', entity_type: 'knowledge', entity_id: 'queue-recovery.md', result_interface: 'knowledge_document', error: { message: 'Configure an API key in AI setup before using AI' } }] }
    : { unread_count: 0, notifications: [] }, { t: (key) => translations[key] ?? key });
  await tick();
  expect(document.querySelector('.queue-provider-help')).toHaveTextContent(translations['queue.provider_missing']);
  expect(document.querySelector('[data-job-action="setup"]')).toHaveTextContent(translations['queue.open_ai_setup']);
});

it('CB-038 opens the exact completed Knowledge draft returned by its Queue job', async () => {
  renderShell();
  const navigate = vi.fn();
  document.querySelector('[data-view="workbench"]')!.addEventListener('click', navigate);
  const openDraft = vi.fn();
  window.llmWikiOpenKnowledgeDraft = openDraft;
  startRuntime(async (path: string) => {
    if (path === '/jobs') return { jobs: [{ id: 'knowledge-1', status: 'completed', task_kind: 'knowledge_draft', entity_type: 'tasks', entity_id: 'task-1', result_interface: 'task_knowledge_draft' }] };
    if (path === '/notifications') return { unread_count: 0, notifications: [] };
    if (path === '/jobs/knowledge-1/result') return { result: { taskId: 'task-1', draftRevision: 2, bodyMarkdown: '# Exact draft', contentHash: 'body-2', sourceHash: 'source-2', state: 'draft' } };
    return {};
  });
  await tick();
  expect(document.querySelector('[data-job-action="result"]')).toHaveTextContent('Open result page');
  document.querySelector<HTMLButtonElement>('[data-job-action="result"]')!.click();
  await tick();
  expect(navigate).toHaveBeenCalledOnce();
  expect(document.querySelector<HTMLButtonElement>('#queue-panel')!.hidden).toBe(true);
  expect(openDraft).toHaveBeenCalledWith(expect.objectContaining({ taskId: 'task-1', draftRevision: 2, bodyMarkdown: '# Exact draft' }));
});

it('CB-038 prevents duplicate retry while a job-event repaint occurs', async () => {
  renderShell();
  let releaseRetry: (() => void) | undefined;
  let refreshFromEvent: (() => void) | undefined;
  const failed: Job = { id: 'failed', status: 'failed', task_kind: 'knowledge_translation', entity_type: 'knowledge', entity_id: 'queue-recovery.md', result_interface: 'knowledge_document', error: { message: 'Configure an API key in AI setup before using AI' } };
  const api = vi.fn((path: string, options?: { method?: string }) => {
    if (path === '/jobs') return Promise.resolve({ jobs: [failed] });
    if (path === '/notifications') return Promise.resolve({ unread_count: 0, notifications: [] });
    if (path === '/jobs/failed/retry' && options?.method === 'POST') return new Promise((resolve) => { releaseRetry = () => resolve({}); });
    return Promise.resolve({});
  });
  startRuntime(api, { onJobEvent: (refresh) => { refreshFromEvent = refresh; } });
  await tick();
  document.querySelector<HTMLButtonElement>('[data-job-action="retry"]')!.click();
  expect(document.querySelector<HTMLButtonElement>('[data-job-action="retry"]')!.disabled).toBe(true);
  refreshFromEvent?.();
  await tick();
  const repainted = document.querySelector<HTMLButtonElement>('[data-job-action="retry"]')!;
  expect(repainted.disabled).toBe(true);
  repainted.click();
  expect(api.mock.calls.filter(([path, request]) => path === '/jobs/failed/retry' && request?.method === 'POST')).toHaveLength(1);
  releaseRetry?.();
  await tick(); await tick();
  expect(document.querySelector<HTMLButtonElement>('[data-job-action="retry"]')!.disabled).toBe(false);
});

it('CB-038 restores a failed job retry when both retry and its queue refresh fail', async () => {
  renderShell();
  const failed: Job = { id: 'failed', status: 'failed', task_kind: 'workflow_draft', entity_type: 'captures', entity_id: 'capture', result_interface: 'none', error: { message: 'deterministic fixture failure' } };
  const notice = vi.fn();
  let jobReads = 0;
  const api = vi.fn(async (path: string, options?: { method?: string }) => {
    if (path === '/jobs') {
      jobReads += 1;
      if (jobReads > 1) throw new Error('queue refresh unavailable');
      return { jobs: [failed] };
    }
    if (path === '/notifications') return { unread_count: 0, notifications: [] };
    if (path === '/jobs/failed/retry' && options?.method === 'POST') throw new Error('retry unavailable');
    return {};
  });
  startRuntime(api, { showNotice: notice });
  await tick();
  document.querySelector<HTMLButtonElement>('[data-job-action="retry"]')!.click();
  await tick(); await tick();
  expect(document.querySelector<HTMLButtonElement>('[data-job-action="retry"]')!.disabled).toBe(false);
  expect(document.querySelector('[data-job-id="failed"]')).toHaveTextContent('deterministic fixture failure');
  expect(notice).toHaveBeenCalledWith('Could not retry this job. Try again.', 'retry unavailable');
});


it('opens the Task owning a completed image summary from the Queue', async () => {
  renderShell();
  const open = vi.fn();
  window.llmWikiOpenTaskImageSummary = open;
  const updated = vi.fn();
  window.addEventListener('llm-wiki:image-summary-updated', updated);
  try {
    startRuntime(async (path) => {
      if (path === '/jobs') return { jobs: [{ id: 'image-job', task_kind: 'image_summary', entity_type: 'task_work_log_entries', entity_id: 'entry-1', status: 'completed', result_interface: 'task_work_summary' }] };
      if (path.endsWith('/result')) return { result: { taskId: 'task-1', entry_id: 'entry-1', summary: 'Screenshot evidence' } };
      return { notifications: [], unread_count: 0 };
    });
    await tick();
    expect(document.querySelector('.queue-job')).toHaveTextContent('Task Work Log · Image attachment');
    expect(updated).toHaveBeenCalledOnce();
    document.querySelector<HTMLButtonElement>('[data-job-action="result"]')!.click();
    await tick();
    expect(open).toHaveBeenCalledWith('task-1', 'entry-1');
  } finally {
    window.removeEventListener('llm-wiki:image-summary-updated', updated);
    delete window.llmWikiOpenTaskImageSummary;
  }
});

it('opens Task Details for a completed Task journey Queue result', async () => {
  renderShell();
  const open = vi.fn();
  window.llmWikiOpenTaskJourney = open;
  try {
    startRuntime(async (path) => {
      if (path === '/jobs') return { jobs: [{ id: 'journey-job', task_kind: 'lineage_inference', entity_type: 'tasks', entity_id: 'task-1', status: 'completed', result_interface: 'task_journey' }] };
      if (path.endsWith('/result')) return { result: { taskId: 'task-1' } };
      return { notifications: [], unread_count: 0 };
    });
    await tick();
    document.querySelector<HTMLButtonElement>('[data-job-action="result"]')!.click();
    await tick();
    expect(open).toHaveBeenCalledWith('task-1');
  } finally { delete window.llmWikiOpenTaskJourney; }
});


it('observes multi-call foreground requests without offering retry or applying a proposal',async()=>{
  renderShell();let release!:()=>void;const pending=new Promise<void>(resolve=>{release=resolve;});
  const open=vi.fn();window.llmWikiOpenAIOrigin=open;
  const origin={taskId:'task',sessionId:'session',view:'sessions'};
  const api=vi.fn(async(path:string)=>{if(path==='/jobs')return {jobs:[{id:'summary',task_kind:'session_context_summary',status:'running',observation_only:true,model:'global-summary-model',calls_started:3,calls_completed:1,origin},{id:'revision',task_kind:'knowledge_revision',status:'failed',observation_only:true,model:'revision-model',calls_started:1,calls_completed:1,origin:{taskId:'task',revision:2,turnId:'turn'},error:{message:'Invalid candidate retained'}}]};if(path==='/jobs/summary/cancel')await pending;return {notifications:[],unread_count:0};});
  startRuntime(api);await new Promise(resolve=>setTimeout(resolve,0));
  expect(document.querySelector('[data-job-id="summary"]')).toHaveTextContent('global-summary-model');
  expect(document.querySelector('[data-job-id="summary"]')).toHaveTextContent('1 / 3');
  expect(document.querySelector('[data-job-action="retry"]')).toBeNull();expect(document.querySelector('[data-job-action="result"]')).toBeNull();
  document.querySelector<HTMLButtonElement>('[data-job-id="revision"] [data-job-action="origin"]')!.click();
  expect(open).toHaveBeenCalledWith({taskId:'task',revision:2,turnId:'turn'});
  const cancel=document.querySelector<HTMLButtonElement>('[data-job-id="summary"] [data-job-action="cancel"]')!;cancel.click();cancel.click();
  expect(api.mock.calls.filter(([path])=>path==='/jobs/summary/cancel')).toHaveLength(1);release();await pending;
  expect(api.mock.calls.some(([path])=>path.includes('/apply'))).toBe(false);delete window.llmWikiOpenAIOrigin;
});

it('opens a failed report at its exact Reports destination instead of rerunning it', async () => {
  renderShell();
  const api = vi.fn(async (path:string) => path==='/jobs' ? {jobs:[
    {id:'report-job',status:'failed',task_kind:'report_writing',entity_type:'report',entity_id:'report-identity',result_interface:'report_writer',error:{message:'save_failed'}},
  ]} : {unread_count:0,notifications:[]});
  const open=vi.fn();
  window.addEventListener('llm-wiki:open-report',open,{once:true});
  startRuntime(api);
  await tick();
  expect(document.querySelector('[data-job-action="retry"]')).toBeNull();
  document.querySelector<HTMLButtonElement>('[data-job-action="result"]')!.click();
  expect(open).toHaveBeenCalledWith(expect.objectContaining({detail:'report-identity'}));
  expect(api).not.toHaveBeenCalledWith('/jobs/report-job/retry',expect.anything());
});

it('opens the exact Reports origin from a tracked cleanup without saving or retrying', async () => {
  renderShell();
  const api=vi.fn(async (path:string) => path==='/jobs'
    ? {jobs:[{id:'cleanup-job',status:'running',task_kind:'report_cleanup',observation_only:true,origin:{reportId:'owner-report'}}]}
    : {unread_count:0,notifications:[]});
  const open=vi.fn();
  window.addEventListener('llm-wiki:open-report',open,{once:true});
  startRuntime(api);
  await tick();
  const row=document.querySelector('[data-job-id="cleanup-job"]')!;
  expect(row).toHaveTextContent('Report cleanup');
  expect(row).toHaveTextContent('without saving');
  expect(row.querySelector('[data-job-action="retry"]')).toBeNull();
  row.querySelector<HTMLButtonElement>('[data-job-action="origin"]')!.click();
  expect(open).toHaveBeenCalledWith(expect.objectContaining({detail:'owner-report'}));
  expect(api.mock.calls.map(([path])=>path)).toEqual(['/jobs','/notifications']);
});

it('shows an unread Wiki answer toast and opens its exact conversation instead of a Queue job',async()=>{
 renderShell();
 let ready=false,read=false;
 const api=vi.fn(async(path:string)=>{
   if(path==='/jobs')return {jobs:[]};
   if(path==='/notifications')return {unread_count:ready&&!read?1:0,notifications:ready?[{id:'wiki-notice',job_id:'wiki:turn',kind:'wiki_chat_ready',title:'Wiki answer ready · Question',target:{sessionId:'session',turnId:'turn'},read_at:read?'now':null}]:[]};
   if(path==='/notifications/wiki-notice/read'){read=true;return {};}
   return {};
 });
 startRuntime(api);await tick();
 const open=vi.fn();window.addEventListener('llm-wiki:open-wiki-answer',open);
 try {
   ready=true;window.dispatchEvent(new Event('llm-wiki:notifications-changed'));await tick();
   expect(document.querySelector('#alert-badge')).toHaveTextContent('1');
   expect(document.querySelector('#queue-toast')).not.toHaveAttribute('hidden');
   expect(document.querySelector('#queue-toast-title')).toHaveTextContent('Wiki answer ready');
   document.querySelector<HTMLButtonElement>('#alert-toggle')!.click();await tick();
   document.querySelector<HTMLButtonElement>('[data-notification-action="open"]')!.click();await tick();
   expect(open).toHaveBeenCalledOnce();
   expect(open.mock.calls[0][0].detail).toEqual({sessionId:'session',turnId:'turn'});
   expect(document.querySelector('#alert-panel')).toHaveAttribute('hidden');
   expect(document.querySelector('#alert-badge')).toHaveAttribute('hidden');
   expect(api.mock.calls.some(([path])=>path.startsWith('/jobs/wiki:'))).toBe(false);
 }finally{window.removeEventListener('llm-wiki:open-wiki-answer',open);}
});
