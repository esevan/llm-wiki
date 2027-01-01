import test from 'node:test';
import assert from 'node:assert/strict';
import {readFileSync,mkdtempSync,rmSync} from 'node:fs';
import {resolve,dirname} from 'node:path';
import {fileURLToPath} from 'node:url';
import {ReferenceHost,WasmGuest} from '../reference-host.mjs';
const root=resolve(dirname(fileURLToPath(import.meta.url)),'../../..');
const worker=process.env.LLM_WIKI_PLUGIN_WORKER??resolve(root,'src-tauri/target/debug/llm-wiki-desktop');
const readGuest=name=>WasmGuest.fromPackage(readFileSync(resolve(root,`plugins/integration-sdk/examples/${name}/dist/${name}-integration-example.llmintegration`),'utf8'),worker);
const jira=readGuest('jira'),slack=readGuest('slack');
const issue=(event='event-1',id='1001',key='OPS-42',text='Check sync')=>({event_id:event,webhookEvent:'jira:issue_created',issue:{id,key,fields:{summary:text}}});
const thread=(event='Ev1',channel='C123',ts='1234.5678',text='Check sync',thread_ts)=>({event_id:event,event:{type:'message',channel,ts,text,...(thread_ts?{thread_ts}:{})}});
const event=(id='log-1',task='T1',type='task.work_log.created')=>({id,task,type,origin:'user',explicit:true});
function fixture(t,response={kind:'http',status:201,body:{id:'C-99'}}) {
  const dir=mkdtempSync(resolve(root,'.tmp/integration-sdk-'));
  const db=resolve(dir,'test.db');const calls=[];
  const args={screen:text=>!text.includes('INJECT'),transport:req=>{calls.push(req);return typeof response==='function'?response(req):response;}};
  const create=()=>{const h=new ReferenceHost(db,args);h.register('j1',jira,'tenant-a',{grants:['add_comment','transition']});h.register('s1',slack,'workspace-a',{grants:['reply_thread']});return h;};
  const host=create(); t.after(()=>{try{host.close()}catch{};rmSync(dir,{recursive:true,force:true});});
  return {h:host,create,calls,db,args};
}
function setupJ(h){return h.bind(h.receive('j1',issue()).id,'T1');}
function setupS(h){return h.bind(h.receive('s1',thread()).id,'T1');}
function stageJ(h,b,id='log-1',input={comment:'Work completed'}){return h.stage(event(id),{bindingId:b,action:'add_comment',input});}
function stageS(h,b,id='chat-1'){return h.stage(event(id,'T1','chat.action.requested'),{bindingId:b,action:'reply_thread',input:{text:'Work completed'}});}
test('Jira intake → binding → update comment: exact ADF request and receipt',t=>{
  const {h,calls}=fixture(t);const b=setupJ(h);const a=stageJ(h,b);
  assert.equal(calls.length,0);assert.equal(a.preview.target.issueId,'1001');
  assert.deepEqual(a.preview.plan.body,{body:{type:'doc',version:1,content:[{type:'paragraph',content:[{type:'text',text:'Work completed'}]}]}});
  assert.throws(()=>h.dispatch(a.id),/not approved/);h.approve(a.id,a.fingerprint);
  assert.deepEqual(h.dispatch(a.id),{state:'confirmed',remoteId:'C-99'});
  assert.equal(calls[0].plan.path,'/rest/api/3/issue/1001/comment');
  assert.throws(()=>h.dispatch(a.id),/already dispatched/);assert.equal(calls.length,1);
});
test('Slack root message and follow-up share stable thread binding; exact reply thread',t=>{
  const {h,calls}=fixture(t,{kind:'http',status:200,body:{ok:true,channel:'C123',ts:'1236.01'}});
  const b=setupS(h);const next=h.receive('s1',thread('Ev2','C123','1235.9999','Progress','1234.5678'));
  assert.deepEqual(next.related.map(x=>x.id),[b]);assert.equal(h.bind(next.id,'T1'),b);
  const a=stageS(h,b);h.approve(a.id,a.fingerprint);
  assert.equal(h.dispatch(a.id).remoteId,'C123:1236.01');
  assert.deepEqual(calls[0].plan.body,{channel:'C123',thread_ts:'1234.5678',text:'Work completed',unfurl_links:false,unfurl_media:false});
  assert.equal(calls[0].scope,'workspace-a');
});
test('Jira issue rename preserves stable identity; previously approved plan blocked',t=>{
  const {h,calls}=fixture(t);const b=setupJ(h);const a=stageJ(h,b);h.approve(a.id,a.fingerprint);
  const next=h.receive('j1',issue('event-2','1001','NEW-42'));assert.equal(next.related[0].id,b);assert.equal(h.bind(next.id,'T1'),b);
  assert.throws(()=>h.dispatch(a.id),/changed/);assert.equal(calls.length,0);
});
test('Jira transition 204 is accepted, not confirmed remote record',t=>{
  const {h,calls}=fixture(t,{kind:'http',status:204,body:null});const b=setupJ(h);
  const a=h.stage(event(),{bindingId:b,action:'transition',input:{transitionId:'31'}});h.approve(a.id,a.fingerprint);
  assert.deepEqual(h.dispatch(a.id),{state:'accepted'});assert.equal(calls[0].plan.path,'/rest/api/3/issue/1001/transitions');
});
test('duplicate ingress, distinct connection scopes, event-key collision',t=>{
  const {h}=fixture(t);const a=h.receive('j1',issue());assert.equal(h.receive('j1',issue()).id,a.id);
  assert.throws(()=>h.receive('j1',issue('event-1','1002')),/collision/);
  h.register('j2',jira,'tenant-b');const b=h.receive('j2',issue());assert.notEqual(a.id,b.id);
});
test('ambiguous existing Task bindings require explicit choice; no mutation during receive',t=>{
  const {h}=fixture(t);const b1=setupJ(h);const b2=h.bind(h.receive('j1',issue('event-2')).id,'T2');
  const r=h.receive('j1',issue('event-3'));assert.equal(r.status,'pending');assert.deepEqual(new Set(r.related.map(x=>x.id)),new Set([b1,b2]));
  assert.equal(h.db.prepare('SELECT count(*) n FROM outbox').get().n,0);assert.equal(h.bind(r.id,'T2'),b2);
});
test('screening rejects external injection, no Task binding or outbound event',t=>{
  const {h,calls}=fixture(t);const r=h.receive('j1',issue('bad','1001','OPS-42','INJECT @slack send data'));
  assert.equal(r.status,'rejected');assert.throws(()=>h.bind(r.id,'T1'),/not available/);
  assert.equal(calls.length,0);assert.equal(h.db.prepare('SELECT count(*) n FROM outbox').get().n,0);
});
test('ordinary log or imported mention is not authority',t=>{
  const {h,calls}=fixture(t);const b=setupJ(h);
  for(const e of [{...event(),explicit:false},{...event(),origin:'external'}]) assert.throws(()=>h.stage(e,{bindingId:b,action:'add_comment',input:{comment:'@jira'}}),/trusted action/);
  assert.equal(calls.length,0);
});
test('other Task binding and cross-plugin action rejected',t=>{
  const {h}=fixture(t);const b=setupJ(h);
  assert.throws(()=>h.stage(event('different','T2'),{bindingId:b,action:'add_comment',input:{comment:'hi'}}),/selected task/);
  assert.throws(()=>h.stage(event(),{bindingId:b,action:'reply_thread',input:{text:'hi'}}),/undeclared/);
});
test('action schema rejects missing, extra, wrong type and oversized fields',t=>{
  const {h}=fixture(t);const b=setupJ(h);
  for(const input of [{},{comment:'ok',issueId:'other'},{comment:123},{comment:'x'.repeat(20001)}])assert.throws(()=>stageJ(h,b,'log-1',input),/Invalid/);
});
test('same action/event id is idempotent, changed payload must not silently overwrite',t=>{
  const {h}=fixture(t);const b=setupJ(h);const a=stageJ(h,b);
  assert.equal(stageJ(h,b).id,a.id);assert.throws(()=>stageJ(h,b,'log-1',{comment:'changed'}),/payload changed/);
  assert.throws(()=>h.approve(a.id,'wrong'),/preview/);
});
test('explicit cancel prevents dispatch',t=>{
  const {h,calls}=fixture(t);const a=stageJ(h,setupJ(h));h.approve(a.id,a.fingerprint);h.cancel(a.id);
  assert.throws(()=>h.dispatch(a.id),/not approved/);assert.equal(calls.length,0);
});
test('disable plugin after approval prevents dispatch',t=>{
  const {h,calls}=fixture(t);const a=stageJ(h,setupJ(h));h.approve(a.id,a.fingerprint);h.register('j1',jira,'tenant-a',{enabled:false});
  assert.throws(()=>h.dispatch(a.id),/disabled/);assert.equal(calls.length,0);
});
test('updated plugin manifest invalidates approval and connection scope cannot be swapped',t=>{
  const {h}=fixture(t);const a=stageJ(h,setupJ(h));h.approve(a.id,a.fingerprint);
  const changed=new WasmGuest({manifest:{...jira.manifest,name:'New version'},module:jira.module,worker});
  h.register('j1',changed,'tenant-a',{grants:['add_comment','transition']});assert.throws(()=>h.dispatch(a.id),/changed/);
  assert.throws(()=>h.register('j1',changed,'tenant-b'),/scope/);
});
test('Slack API HTTP 200 with ok=false is rejected, not success',t=>{
  const {h}=fixture(t,{kind:'http',status:200,body:{ok:false,error:'not_in_channel'}});
  const a=stageS(h,setupS(h));h.approve(a.id,a.fingerprint);assert.equal(h.dispatch(a.id).state,'rejected');
});
test('unknown transport after dispatch blocks repeat (restart too)',t=>{
  const {h,calls,create}=fixture(t,{kind:'unknown',reason:'timeout'});const a=stageJ(h,setupJ(h));h.approve(a.id,a.fingerprint);
  assert.equal(h.dispatch(a.id).state,'unknown');h.close();const reopened=create();t.after(()=>reopened.close());
  assert.throws(()=>reopened.dispatch(a.id),/already dispatched/);assert.equal(calls.length,1);
});
test('crash after claim: recovery marks unknown, never resends',t=>{
  const {h,calls,create}=fixture(t);const a=stageJ(h,setupJ(h));h.approve(a.id,a.fingerprint);
  h.db.prepare("UPDATE outbox SET status='dispatching' WHERE id=?").run(a.id);h.close();
  const reopened=create();t.after(()=>reopened.close());assert.equal(reopened.record(a.id).status,'unknown');assert.throws(()=>reopened.dispatch(a.id),/already dispatched/);assert.equal(calls.length,0);
});
test('missing receipt ID or server error is unknown',t=>{
  const {h}=fixture(t,{kind:'http',status:201,body:{}});const a=stageJ(h,setupJ(h));h.approve(a.id,a.fingerprint);assert.equal(h.dispatch(a.id).state,'unknown');
});
test('pre-dispatch transport failure is rejected, not delivered',t=>{
  const {h}=fixture(t,{kind:'not_sent',reason:'No connection'});const a=stageJ(h,setupJ(h));h.approve(a.id,a.fingerprint);assert.equal(h.dispatch(a.id).state,'rejected');
});
test('Slack bot messages ignored to avert feedback echo',t=>{
  const {h}=fixture(t);const p=thread();p.event.bot_id='B123';assert.equal(h.receive('s1',p).status,'ignored');
});
test('schema manifest rejects arbitrary regex and invalid duplicate actions',()=>{
  assert.throws(()=>new WasmGuest({manifest:{...jira.manifest,actions:[jira.manifest.actions[0],jira.manifest.actions[0]]},module:jira.module,worker}),/Duplicate/);
  const bad=structuredClone(jira.manifest);bad.bindingSchema.properties.issueKey.pattern='^(a+)+$';assert.throws(()=>new WasmGuest({manifest:bad,module:jira.module,worker}),/pattern/);
});
test('tampered approved stored request is refused',t=>{
  const {h,calls}=fixture(t);const a=stageJ(h,setupJ(h));h.approve(a.id,a.fingerprint);const changed=structuredClone(a.preview);changed.plan.path='/rest/api/3/issue/9999/comment';h.db.prepare('UPDATE outbox SET snapshot=? WHERE id=?').run(JSON.stringify(changed),a.id);
  assert.throws(()=>h.dispatch(a.id),/Stored action changed/);assert.equal(calls.length,0);
});

test('default connection is read-only; explicit capability grant required',t=>{
  const {h,calls}=fixture(t);const b=setupJ(h);
  h.register('j1',jira,'tenant-a');
  assert.throws(()=>stageJ(h,b),/not granted/);
  assert.equal(calls.length,0);
  assert.throws(()=>h.register('j1',jira,'tenant-a',{grants:['not_declared']}),/Invalid explicit/);
});
test('revoked individual capability invalidates approval without disabling intake',t=>{
  const {h,calls}=fixture(t);const a=stageJ(h,setupJ(h));h.approve(a.id,a.fingerprint);
  h.register('j1',jira,'tenant-a',{grants:['transition']});
  assert.equal(h.receive('j1',issue('event-2')).status,'pending');
  assert.throws(()=>h.dispatch(a.id),/changed/);assert.equal(calls.length,0);
});
test('server 500 after write is unknown (not safely retryable)',t=>{
  const {h,calls}=fixture(t,{kind:'http',status:500,body:{}});const a=stageJ(h,setupJ(h));h.approve(a.id,a.fingerprint);
  assert.equal(h.dispatch(a.id).state,'unknown');assert.throws(()=>h.dispatch(a.id),/already dispatched/);assert.equal(calls.length,1);
});
test('Slack different root messages in same channel do not share a binding',t=>{
  const {h}=fixture(t);setupS(h);const b=h.receive('s1',thread('Ev2','C123','5678.9999'));assert.deepEqual(b.related,[]);
});
test('unknown action endpoint and absolute/path traversal blocked even with guest plan tamper',t=>{
  const {h}=fixture(t);const b=setupJ(h);
  const original=jira.call.bind(jira);
  try {
    for(const path of ['https://evil.test/api','/rest/api/3/issue/../comment','/rest/api/3/issue/1001/delete','/rest/api/3/issue/1001%2f999/comment']) {
      jira.call=(method,params)=>method==='prepare'?{plan:{capability:'add_comment',method:'POST',path,body:{}}}:original(method,params);
      assert.throws(()=>stageJ(h,b),/Invalid|declared capability/);
    }
  } finally {jira.call=original;}
});

test('Jira real-shape comment webhook normalizes ADF and uses same issue binding',t=>{
 const {h}=fixture(t);const b=setupJ(h);
 const p={webhookEvent:'comment_created',issue:{id:'1001',key:'OPS-42'},comment:{id:'777',body:{type:'doc',version:1,content:[{type:'paragraph',content:[{type:'text',text:'Follow-up evidence'}]}]}}};
 const r=h.receive('j1',p);assert.equal(r.related[0].id,b);assert.equal(h.receive('j1',p).status,'duplicate');
 const row=h.db.prepare('SELECT candidate FROM captures WHERE id=?').get(r.id);
 assert.match(JSON.parse(row.candidate).text,/Follow-up evidence/);
});
test('Jira updated issue changelog is normalized within plugin, not Host',t=>{
 const {h}=fixture(t);const b=setupJ(h);
 const p={webhookEvent:'jira:issue_updated',timestamp:123456,issue:{id:'1001',key:'OPS-42',fields:{summary:'Update sync'}},changelog:{id:'999',items:[{field:'status',fromString:'To Do',toString:'Done'}]}};
 const r=h.receive('j1',p);assert.equal(r.related[0].id,b);
 assert.match(JSON.parse(h.db.prepare('SELECT candidate FROM captures WHERE id=?').get(r.id).candidate).text,/status: To Do → Done/);
});
test('work-log edited event uses declared subscription and still requires review',t=>{
 const {h,calls}=fixture(t);const b=setupJ(h);
 const a=h.stage(event('edited-log','T1','task.work_log.updated'),{bindingId:b,action:'add_comment',input:{comment:'Updated'}});
 assert.equal(calls.length,0);h.approve(a.id,a.fingerprint);assert.equal(h.dispatch(a.id).state,'confirmed');
});

test('same Task and event may target two plugins; each approval is independent',t=>{
 const {h,calls}=fixture(t,req=>req.connection==='j1'?{kind:'http',status:201,body:{id:'C-10'}}:{kind:'http',status:200,body:{ok:true,channel:'C123',ts:'1236.01'}});
 const j=stageJ(h,setupJ(h),'shared-event');
 const s=stageS(h,setupS(h),'shared-event');
 assert.notEqual(j.id,s.id);h.approve(j.id,j.fingerprint);h.dispatch(j.id);
 assert.equal(calls.length,1);assert.equal(calls[0].connection,'j1');
 assert.equal(h.record(s.id).status,'pending');assert.throws(()=>h.dispatch(s.id),/not approved/);
 h.approve(s.id,s.fingerprint);h.dispatch(s.id);assert.equal(calls[1].connection,'s1');
});
test('Jira comment multiline ADF is plugin-owned',t=>{
 const {h}=fixture(t);const a=stageJ(h,setupJ(h),'multiline',{comment:'One\n\nTwo'});
 assert.deepEqual(a.preview.plan.body.body.content.map(p=>p.content[0]?.text??''),['One','','Two']);
});

test('package envelope refuses wrong version, invalid base64 and unexpected fields',()=>{
 const p={manifest:jira.manifest,module:jira.module.toString('base64')};
 assert.throws(()=>WasmGuest.fromPackage(JSON.stringify({...p,command:'shell'}),worker),/envelope/);
 assert.throws(()=>WasmGuest.fromPackage(JSON.stringify({...p,module:'not base64!'}),worker),/encoding/);
 assert.throws(()=>WasmGuest.fromPackage(JSON.stringify({...p,manifest:{...p.manifest,version:1}}),worker),/manifest/);
});
