import { invoke } from '@tauri-apps/api/core';
import { beforeEach, describe, expect, it, vi } from 'vitest';
import { TauriApplicationClient } from './tauriApplicationClient';

vi.mock('@tauri-apps/api/core', () => ({ invoke: vi.fn(), Channel: class { onmessage?: (value:unknown)=>void; } }));

describe('Tauri domain command adapter', () => {
  beforeEach(() => vi.mocked(invoke).mockReset());

  it('routes Wiki turns through a progress channel and sends events to the caller',async()=>{
    const onProgress=vi.fn();
    vi.mocked(invoke).mockImplementation(async (_command,args)=>{
      if(_command==='wiki_chat_command') (args as {progress:{onmessage:(event:unknown)=>void}}).progress.onmessage({stage:'tool_call',tool:'search_wiki'});
      return {status:200,body:{id:'turn'}};
    });
    const request={sessionId:'s',turnId:'t',message:'question',mode:'ask'};
    const result=await new TauriApplicationClient().request({path:'/wiki/turn',method:'POST',body:JSON.stringify(request),onProgress});
    expect(await result.json()).toEqual({id:'turn'});
    expect(onProgress).toHaveBeenCalledWith({stage:'tool_call',tool:'search_wiki'});
    expect(invoke).toHaveBeenCalledWith('wiki_chat_command',{operation:{name:'wiki.turn',input:{...request,locale:'en'}},progress:expect.anything()});
  });

  it('routes Work Log edits and comment deletion with URL-bound identities',async()=>{
    vi.mocked(invoke).mockResolvedValue({status:200,body:{id:'entry'}});
    const client=new TauriApplicationClient();
    const input={operationId:'edit',expectedTaskRevision:2,expectedBody:'old',body:'**new**',taskId:'wrong',entryId:'wrong'};
    await client.request({path:'/tasks/task/work-log/entry',method:'PUT',body:JSON.stringify(input)});
    expect(invoke).toHaveBeenLastCalledWith('workflow_command',{operation:{name:'task.work-log.update',input:{...input,taskId:'task',entryId:'entry',locale:'en'}}});
    const deletion={operationId:'delete',expectedTaskRevision:2,expectedBody:'comment'};
    await client.request({path:'/tasks/task/work-log/entry/comments/comment',method:'DELETE',body:JSON.stringify(deletion)});
    expect(invoke).toHaveBeenLastCalledWith('workflow_command',{operation:{name:'work-log.comment.delete',input:{...deletion,taskId:'task',entryId:'entry',commentId:'comment',locale:'en'}}});
  });

  it('routes Notepad saves to the native workflow without a provider',async()=>{
    vi.mocked(invoke).mockResolvedValue({status:200,body:{title:'Test note'}});
    const note={operationId:'notepad-fixture',text:'Test note'};
    const response=await new TauriApplicationClient().request({path:'/notepad/save',method:'POST',body:JSON.stringify(note)});
    expect(await response.json()).toEqual({title:'Test note'});
    expect(invoke).toHaveBeenCalledExactlyOnceWith('workflow_command',{operation:{name:'notepad.save',input:note}});
  });

  it('passes the memo search and opaque page cursor through the native bridge',async()=>{
    const page={notes:[{id:'older',title:'Older',createdDate:'2026-12-14'}],nextCursor:null};
    vi.mocked(invoke).mockResolvedValue({status:200,body:page});
    const result=await new TauriApplicationClient().request({path:'/notepad/notes?q=old%20note&cursor=day%7Cid'});
    expect(await result.json()).toEqual(page);
    expect(invoke).toHaveBeenCalledExactlyOnceWith('workflow_command',{
      operation:{name:'notepad.list',input:{query:'old note',cursor:'day|id'}},
    });
  });

  it('Given a board query, when invoked, then only the workflow command receives a typed operation', async () => {
    vi.mocked(invoke).mockResolvedValue({ status: 200, body: { captures: [] } });
    const response = await new TauriApplicationClient().request({ path: '/board' });
    expect(await response.json()).toEqual({ captures: [] });
    expect(invoke).toHaveBeenCalledWith('workflow_command', {
      operation: { name: 'board.get', input: { locale: 'en' } },
    });
  });

  it('Given vault and settings queries, then they cannot cross domain command boundaries', async () => {
    vi.mocked(invoke).mockResolvedValue({ status: 200, body: {} });
    const client = new TauriApplicationClient();
    await client.request({ path: '/search?q=native' });
    await client.request({ path: '/provider/config' });
    await client.request({ path: '/settings/vault' });
    await client.request({ path: '/settings/codex-home' });
    expect(invoke).toHaveBeenNthCalledWith(1, 'vault_command', {
      operation: { name: 'vault.search', input: { query: 'native', limit: 20, offset: 0, semantic: false } },
    });
    expect(invoke).toHaveBeenNthCalledWith(2, 'settings_command', {
      operation: { name: 'provider.get', input: {} },
    });
    expect(invoke).toHaveBeenNthCalledWith(3, 'settings_command', {
      operation: { name: 'settings.vault.get', input: {} },
    });
    expect(invoke).toHaveBeenNthCalledWith(4, 'settings_command', {
      operation: { name: 'settings.codex_home.get', input: {} },
    });
  });

  it('routes plugin configuration and logs solely through native settings', async () => {
    vi.mocked(invoke).mockResolvedValue({status:200,body:{}});
    const client=new TauriApplicationClient();
    await client.request({path:'/settings/input-plugins'});
    await client.request({path:'/settings/input-plugins/logs?id=filesystem'});
    await client.request({path:'/settings/input-plugins',method:'PUT',body:JSON.stringify({id:'filesystem',enabled:false,revision:1,settings:{}})});
    expect(invoke).toHaveBeenNthCalledWith(1,'settings_command',{operation:{name:'settings.input_plugins.list',input:{}}});
    expect(invoke).toHaveBeenNthCalledWith(2,'settings_command',{operation:{name:'settings.input_plugins.logs',input:{id:'filesystem'}}});
    expect(invoke).toHaveBeenNthCalledWith(3,'settings_command',{operation:{name:'settings.input_plugins.save',input:{id:'filesystem',enabled:false,revision:1,settings:{}}}});
  });

  it('routes profile reading and saving only through native settings', async () => {
    vi.mocked(invoke).mockResolvedValue({status:200,body:{}});
    const client = new TauriApplicationClient();
    const profile = {name:'Evan',aliases:['Rain']};
    await client.request({path:'/settings/profile'});
    await client.request({path:'/settings/profile',method:'PUT',body:JSON.stringify(profile)});
    expect(invoke).toHaveBeenNthCalledWith(1,'settings_command',{operation:{name:'settings.profile.get',input:{}}});
    expect(invoke).toHaveBeenNthCalledWith(2,'settings_command',{operation:{name:'settings.profile.save',input:profile}});
  });

  it('routes agent profiles only through native settings', async () => {
    vi.mocked(invoke).mockResolvedValue({status:200,body:{agentProfile:"default",profiles:["default","fast"]}});
    const client = new TauriApplicationClient();
    const options = {agentProfile:"fast"};
    await client.request({path:'/settings/agent-profile'});
    await client.request({path:'/settings/agent-profile',method:'PUT',body:JSON.stringify(options)});
    expect(invoke).toHaveBeenNthCalledWith(1,'settings_command',{operation:{name:'settings.agent_profile.get',input:{}}});
    expect(invoke).toHaveBeenNthCalledWith(2,'settings_command',{operation:{name:'settings.agent_profile.save',input:options}});
    const file = {filename:'another.conf',data:'YWdlbnRzOiB7fQ=='};
    await client.request({path:'/settings/agent-profile/import',method:'POST',body:JSON.stringify(file)});
    expect(invoke).toHaveBeenNthCalledWith(3,'settings_command',{operation:{name:'settings.agent_profile.import',input:file}});
  });

  it('Given a durable AI request, then the native job command receives domain identifiers instead of HTTP data', async () => {
    vi.mocked(invoke).mockResolvedValue({ status: 202, body: { id: 'job-1', status: 'queued' } });
    await new TauriApplicationClient().request({ path: '/captures/capture-1/draft', method: 'POST' });
    expect(invoke).toHaveBeenCalledWith('enqueue_ai_job', {
      operation: { name: 'jobs.enqueue', input: { taskKind: 'workflow_draft', entityType: 'captures', entityId: 'capture-1', locale: 'en' } },
    });
  });

  it('Given a Korean Capture, when it is saved, then the authored locale reaches the translation scheduler', async () => {
    vi.mocked(invoke).mockResolvedValue({ status: 201, body: { id: 'capture-1', text: '기록' } });
    await new TauriApplicationClient().request({
      path: '/captures',
      method: 'POST',
      headers: { 'X-LLM-Wiki-Locale': 'ko' },
      body: JSON.stringify({ text: '기록' }),
    });
    expect(invoke).toHaveBeenCalledWith('workflow_command', {
      operation: { name: 'capture.create', input: { text: '기록', locale: 'ko' } },
    });
  });

  it('Given Korean content and a native-only feature, then locale and domain data survive without an HTTP route crossing IPC', async () => {
    vi.mocked(invoke).mockResolvedValue({ status: 204, body: null });
    await new TauriApplicationClient().request({
      path: '/items/problems/problem-1/localizations',
      method: 'PUT',
      headers: { 'X-LLM-Wiki-Locale': 'ko' },
      body: JSON.stringify({ locale: 'en', fields: { statement: 'English problem' } }),
    });
    expect(invoke).toHaveBeenCalledWith('workflow_command', {
      operation: {
        name: 'item.localization.save',
        input: { entityType: 'problems', entityId: 'problem-1', locale: 'en', fields: { statement: 'English problem' } },
      },
    });
  });

  it('Given provider verification, then the dedicated async provider command receives no URL-shaped payload', async () => {
    vi.mocked(invoke).mockResolvedValue({ status: 200, body: { models: ['local-model'] } });
    await new TauriApplicationClient().request({ path: '/provider/test', method: 'POST' });
    expect(invoke).toHaveBeenCalledWith('provider_request', {
      operation: { name: 'provider.test', input: {} },
    });
  });

  it('Given an already-cancelled request, when invoked, then no native command starts', async () => {
    const controller = new AbortController();
    controller.abort();
    await expect(new TauriApplicationClient().request({ path: '/board', signal: controller.signal })).rejects.toMatchObject({ name: 'AbortError' });
    expect(invoke).not.toHaveBeenCalled();
  });

  it('routes tracked-session reads and writes only through the work-tracking command',async()=>{
    vi.mocked(invoke).mockResolvedValue({status:200,body:{sessionId:'session-1',headRevision:2}});
    const client=new TauriApplicationClient();
    await client.request({path:'/work-tracking/sessions/session-1'});
    await client.request({path:'/work-tracking/append',method:'POST',body:JSON.stringify({operationId:'a'})});
    expect(invoke).toHaveBeenNthCalledWith(1,'work_tracking_command',{operation:{name:'work_tracking.session',input:{sessionId:'session-1'}}});
    expect(invoke).toHaveBeenNthCalledWith(2,'work_tracking_command',{operation:{name:'work_tracking.append',input:{operationId:'a'}}});
  });

  it('routes scoped evidence and publication deferral through the shared work-tracking boundary',async()=>{
    vi.mocked(invoke).mockResolvedValue({status:200,body:{}});
    const client=new TauriApplicationClient();
    await client.request({path:'/work-tracking/vault/lexical',method:'POST',body:JSON.stringify({query:'conflict',scope:'topic',targetId:'LLM Wiki'})});
    await client.request({path:'/work-tracking/knowledge/defer',method:'POST',body:JSON.stringify({sessionId:'s',completionRevision:4})});
    expect(invoke).toHaveBeenNthCalledWith(1,'work_tracking_command',{operation:{name:'work_tracking.vault.lexical',input:{query:'conflict',scope:'topic',targetId:'LLM Wiki'}}});
    expect(invoke).toHaveBeenNthCalledWith(2,'work_tracking_command',{operation:{name:'work_tracking.knowledge.defer',input:{sessionId:'s',completionRevision:4}}});
  });
});

it('routes Vault browsing and relative image reads through the Vault domain only',async()=>{
  vi.mocked(invoke).mockResolvedValue({status:200,body:{}});
  const client=new TauriApplicationClient();
  await client.request({path:'/vault/browse'});
  expect(invoke).toHaveBeenLastCalledWith('vault_command',{operation:{name:'vault.browse',input:{}}});
  await client.request({path:'/vault/image?path=Guides%2Fnote.md&source=..%2Fassets%2Fimage.png'});
  expect(invoke).toHaveBeenLastCalledWith('vault_command',{operation:{name:'vault.image',input:{path:'Guides/note.md',source:'../assets/image.png'}}});
});
