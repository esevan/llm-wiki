// Executable conformance reference, not an application service.
// All provider context is opaque. No network/credentials are implemented here.
import { createHash, randomUUID } from 'node:crypto';
import { readFileSync } from 'node:fs';
import { spawnSync } from 'node:child_process';
import { DatabaseSync } from 'node:sqlite';
import Ajv from 'ajv';

const MAX = 64 * 1024;
const stable = v => v === null || typeof v !== 'object' ? JSON.stringify(v) :
  Array.isArray(v) ? '[' + v.map(stable).join(',') + ']' :
    '{' + Object.keys(v).sort().map(k=>JSON.stringify(k)+':'+stable(v[k])).join(',') + '}';
const hash = v => createHash('sha256').update(stable(v)).digest('hex');
const valid = (condition,message) => { if (!condition) throw new Error(message); };
const object = v => v !== null && typeof v === 'object' && !Array.isArray(v);
const exact = (v,keys)=>object(v)&&Object.keys(v).length===keys.length&&keys.every(k=>Object.hasOwn(v,k));
const bounded = v => { valid(Buffer.byteLength(stable(v))<=MAX,'Oversized integration payload'); return v; };
const str = (v,n=256)=>typeof v==='string'&&v.length>0&&v.length<=n&&!/[\u0000-\u0008\u000b\u000c\u000e-\u001f]/.test(v);
const ajv = new Ajv({allErrors:false, schemaId:'auto', logger:false});
const validateManifest=ajv.compile(JSON.parse(readFileSync(new URL('./manifest.schema.json',import.meta.url))));
const contract=JSON.parse(readFileSync(new URL('./protocol.schema.json',import.meta.url)));
const wireRequest=ajv.compile({...contract,$ref:'#/definitions/request'});
const wireResponse=ajv.compile({...contract,$ref:'#/definitions/response'});
function compileSafe(s) {
  // The SDK accepts a deliberately small, closed JSON Schema subset. Deny
  // remote refs, arbitrary regex and executable/custom formats. The three
  // patterns used by examples are bounded character class + repetition;
  // permit only that simple, linear-time family.
  for (const p of Object.values(s.properties)) {
    if (p.pattern) valid(/^\^\[[A-Za-z0-9_\-]+\]\{\d+,\d+\}(?:\\\.\[[A-Za-z0-9_\-]+\]\{\d+,\d+\})?\$$/.test(p.pattern),'Unsupported schema pattern');
  }
  valid(s.required.every(k=>Object.hasOwn(s.properties,k)),'Invalid schema required field');
  return ajv.compile(s);
}
const pathSegments = path => {
  valid(typeof path==='string' && path.length<=512 && path.startsWith('/') && !/[?#%\\\u0000-\u0020]/.test(path),'Invalid relative transport path');
  const parts=path.slice(1).split('/');
  valid(parts.every(s=>/^[A-Za-z0-9_.-]{1,128}$/.test(s)&&s!=='.'&&s!=='..'),'Invalid path segment');
  return parts;
};
function validatePlan(plan,action) {
  valid(exact(plan,['capability','method','path','body'])&&plan.capability===action.id&&plan.method===action.capability.method,'Undeclared capability');
  const parts=pathSegments(plan.path);
  const template=action.capability.pathTemplate.slice(1).split('/');
  valid(parts.length===template.length&&parts.every((s,i)=>template[i]==='{id}'?/^[A-Za-z0-9_-]+$/.test(s):s===template[i]),'Path outside declared capability');
  valid(object(plan.body),'Invalid request body'); bounded(plan);
}
export class WasmGuest {
  static fromPackage(raw,worker) {
    valid(Buffer.byteLength(raw)<=1536*1024,'Integration package too large');
    const p=JSON.parse(raw);
    valid(exact(p,['manifest','module'])&&typeof p.module==='string'&&p.module.length<=1398104,'Invalid package envelope');
    const module=Buffer.from(p.module,'base64');
    valid(module.length>=8&&module.toString('base64')===p.module,'Invalid module encoding');
    // Compile without running any guest start function; reject ambient imports.
    const binary=new WebAssembly.Module(module);
    valid(WebAssembly.Module.imports(binary).every(i=>i.module==='llm_wiki'&&i.name==='host_call'),'Ambient import not allowed');
    const exports=WebAssembly.Module.exports(binary);
    for(const name of ['memory','alloc','handle'])valid(exports.some(e=>e.name===name),'Missing required export');
    return new WasmGuest({manifest:p.manifest,module,worker});
  }
  constructor({manifest,module,worker}) {
    valid(validateManifest(manifest),'Invalid integration manifest');
    bounded(manifest);
    valid(new Set(manifest.actions.map(a=>a.id)).size===manifest.actions.length,'Duplicate action');
    this.manifest=JSON.parse(stable(manifest)); this.module=Buffer.from(module);
    valid(this.module.length<=1024*1024,'WASM module too large');
    this.worker=worker;
    this.identity=hash({manifest:this.manifest,module:createHash('sha256').update(this.module).digest('hex')});
    this.bindingValidator=compileSafe(this.manifest.bindingSchema);
    this.inputValidators=new Map(this.manifest.actions.map(a=>[a.id,compileSafe(a.inputSchema)]));
  }
  call(method,params) {
    bounded(params);
    const request={version:2,method,params};
    valid(wireRequest(request),'Invalid integration wire request');
    const msg={jsonrpc:'2.0',id:1,method:'execute',params:{version:1,module:this.module.toString('base64'),request}};
    const proc=spawnSync(this.worker,['--input-plugin-worker'],{input:JSON.stringify(msg)+'\n',encoding:'utf8',timeout:15000,maxBuffer:6*1024*1024,env:{PATH:process.env.PATH??''}});
    valid(proc.status===0,'WASM worker failed or timed out');
    const reply=JSON.parse(proc.stdout);
    valid(reply.id===1&&reply.jsonrpc==='2.0'&&!reply.error&&object(reply.result)&&!reply.result.error,'Guest contract error: '+String(reply.result?.error??reply.error?.message??'invalid result'));
    valid(wireResponse(reply.result),'Invalid integration wire response');
    return bounded(reply.result);
  }
}
export class ReferenceHost {
  constructor(dbPath,{screen,transport}) {
    this.db=new DatabaseSync(dbPath);this.screen=screen;this.transport=transport;this.guests=new Map();
    this.db.exec(`
      PRAGMA foreign_keys=ON;
      CREATE TABLE IF NOT EXISTS connections(id TEXT PRIMARY KEY, plugin TEXT NOT NULL, identity TEXT NOT NULL, scope TEXT NOT NULL, rev INTEGER NOT NULL, enabled INTEGER NOT NULL, grants TEXT NOT NULL);
      CREATE TABLE IF NOT EXISTS captures(id TEXT PRIMARY KEY, connection TEXT NOT NULL, event_key TEXT NOT NULL, candidate TEXT NOT NULL, status TEXT NOT NULL, UNIQUE(connection,event_key));
      CREATE TABLE IF NOT EXISTS bindings(id TEXT PRIMARY KEY, connection TEXT NOT NULL, task TEXT NOT NULL, target_key TEXT NOT NULL, target TEXT NOT NULL,label TEXT NOT NULL,rev INTEGER NOT NULL,UNIQUE(connection,target_key,task));
      CREATE TABLE IF NOT EXISTS outbox(id TEXT PRIMARY KEY, event_key TEXT UNIQUE NOT NULL, snapshot TEXT NOT NULL, fingerprint TEXT NOT NULL,status TEXT NOT NULL,receipt TEXT);
    `);
    // Exclusive owner on startup; never replay a side effect after process death.
    this.db.prepare("UPDATE outbox SET status='unknown',receipt=? WHERE status='dispatching'").run(JSON.stringify({state:'unknown',reason:'Interrupted after dispatch claim'}));
  }
  close(){this.db.close();}
  register(id,guest,scope,{enabled=true,grants=[]}={}) {
    valid(str(id)&&str(scope),'Invalid connection');
    valid(Array.isArray(grants)&&new Set(grants).size===grants.length&&grants.every(x=>guest.manifest.actions.some(a=>a.id===x)),'Invalid explicit capability grants');
    const permissions=stable([...grants].sort());
    const prev=this.db.prepare('SELECT * FROM connections WHERE id=?').get(id);
    valid(!prev||prev.plugin===guest.manifest.id && prev.scope===scope,'Connection identity/scope cannot be reused');
    const rev=prev ? prev.rev+Number(prev.identity!==guest.identity||prev.enabled!==Number(enabled)||prev.grants!==permissions) : 1;
    this.db.prepare('INSERT INTO connections VALUES(?,?,?,?,?,?,?) ON CONFLICT(id) DO UPDATE SET identity=excluded.identity,rev=excluded.rev,enabled=excluded.enabled,grants=excluded.grants').run(id,guest.manifest.id,guest.identity,scope,rev,Number(enabled),permissions);
    this.guests.set(id,guest);
  }
  connection(id) {
    const c=this.db.prepare('SELECT * FROM connections WHERE id=?').get(id);
    const g=this.guests.get(id);
    valid(c&&c.enabled&&g&&c.identity===g.identity,'Connection disabled or unavailable');
    return [c,g];
  }
  receive(connection,payload) {
    const [,g]=this.connection(connection);
    const result=g.call('normalize',{payload});
    if(exact(result,['ignored'])&&result.ignored===true)return {status:'ignored'};
    const candidate=result.candidate;
    valid(exact(result,['candidate'])&&exact(candidate,['eventKey','targetKey','targetLabel','target','text'])&&str(candidate.eventKey)&&str(candidate.targetKey)&&str(candidate.targetLabel)&&str(candidate.text,20000)&&g.bindingValidator(candidate.target),'Invalid normalized candidate');
    const old=this.db.prepare('SELECT * FROM captures WHERE connection=? AND event_key=?').get(connection,candidate.eventKey);
    if(old){valid(old.candidate===stable(candidate),'Event identity collision');return {status:'duplicate',id:old.id};}
    const id=randomUUID();
    const status=this.screen(candidate.text)===true?'pending':'rejected';
    this.db.prepare('INSERT INTO captures VALUES(?,?,?,?,?)').run(id,connection,candidate.eventKey,stable(candidate),status);
    const related=this.db.prepare('SELECT id,task FROM bindings WHERE connection=? AND target_key=? ORDER BY id').all(connection,candidate.targetKey);
    return {id,status,related:status==='pending'?related:[]};
  }
  bind(captureId,task) {
    valid(str(task),'Invalid task');
    const cap=this.db.prepare('SELECT * FROM captures WHERE id=?').get(captureId);
    valid(cap&&cap.status==='pending','Capture not available');const [,g]=this.connection(cap.connection);
    const target=JSON.parse(cap.candidate); valid(g.bindingValidator(target.target),'Binding schema changed');
    this.db.exec('BEGIN IMMEDIATE');
    try {
      const existing=this.db.prepare('SELECT * FROM bindings WHERE connection=? AND target_key=? AND task=?').get(cap.connection,target.targetKey,task);
      const id=existing?.id??randomUUID();
      if(existing) {
        const changed=existing.target!==stable(target.target)||existing.label!==target.targetLabel;
        if(changed)this.db.prepare('UPDATE bindings SET target=?,label=?,rev=rev+1 WHERE id=?').run(stable(target.target),target.targetLabel,id);
      } else this.db.prepare('INSERT INTO bindings VALUES(?,?,?,?,?,?,1)').run(id,cap.connection,task,target.targetKey,stable(target.target),target.targetLabel);
      this.db.prepare("UPDATE captures SET status='bound' WHERE id=? AND status='pending'").run(captureId);
      this.db.exec('COMMIT');return id;
    }catch(e){this.db.exec('ROLLBACK');throw e;}
  }
  // Only called for a trusted application UI event. Imported payloads are never
  // promoted to user actions based on containing a string that looks like a mention.
  stage(event,{bindingId,action,input}) {
    valid(event.origin==='user'&&event.explicit===true&&str(event.id)&&str(event.task),'Explicit trusted action required');
    const b=this.db.prepare('SELECT * FROM bindings WHERE id=?').get(bindingId);
    valid(b&&b.task===event.task,'Binding does not belong to selected task');
    const [c,g]=this.connection(b.connection);
    valid(g.manifest.subscriptions.includes(event.type),'Plugin not subscribed');
    const a=g.manifest.actions.find(x=>x.id===action);
    valid(a&&g.inputValidators.get(action)(input),'Invalid or undeclared action input');
    valid(JSON.parse(c.grants).includes(action),'Capability not granted');
    const target=JSON.parse(b.target); valid(g.bindingValidator(target),'Invalid binding');
    const result=g.call('prepare',{action,target,input});
    valid(exact(result,['plan']),'Invalid action plan'); validatePlan(result.plan,a);
    const snapshot={eventId:event.id,task:event.task,bindingId,connection:c.id,connectionRevision:c.rev,scope:c.scope,identity:c.identity,bindingRevision:b.rev,targetLabel:b.label,target,action,input,plan:result.plan};
    const fingerprint=hash(snapshot), key=hash([event.id,bindingId,action]);
    const prev=this.db.prepare('SELECT * FROM outbox WHERE event_key=?').get(key);
    if(prev){valid(prev.fingerprint===fingerprint,'Action event payload changed');return {id:prev.id,fingerprint,preview:snapshot};}
    const id=randomUUID();this.db.prepare('INSERT INTO outbox VALUES(?,?,?,?,?,NULL)').run(id,key,stable(snapshot),fingerprint,'pending');
    return {id,fingerprint,preview:snapshot};
  }
  record(id){const r=this.db.prepare('SELECT * FROM outbox WHERE id=?').get(id);valid(r,'Unknown action');return {...r,snapshot:JSON.parse(r.snapshot),receipt:r.receipt?JSON.parse(r.receipt):null};}
  check(r){
    const s=r.snapshot;
    valid(hash(s)===r.fingerprint,'Stored action changed');
    const [c,g]=this.connection(s.connection);
    const b=this.db.prepare('SELECT * FROM bindings WHERE id=?').get(s.bindingId);
    valid(b&&b.rev===s.bindingRevision&&b.task===s.task&&b.connection===s.connection&&b.target===stable(s.target)&&b.label===s.targetLabel&&c.rev===s.connectionRevision&&c.identity===s.identity&&c.scope===s.scope,'Binding, plugin or connection changed; new approval required');
    const a=g.manifest.actions.find(x=>x.id===s.action);
    valid(a&&g.inputValidators.get(s.action)(s.input)&&g.bindingValidator(s.target),'Contract changed');
    valid(JSON.parse(c.grants).includes(s.action),'Capability not granted');
    validatePlan(s.plan,a);return g;
  }
  approve(id,fingerprint){
    const r=this.record(id);valid(r.status==='pending'&&fingerprint===r.fingerprint,'Approval does not match preview');this.check(r);
    valid(this.db.prepare("UPDATE outbox SET status='approved' WHERE id=? AND status='pending'").run(id).changes===1,'Action not pending');
  }
  cancel(id){valid(this.db.prepare("UPDATE outbox SET status='cancelled' WHERE id=? AND status IN ('pending','approved')").run(id).changes===1,'Cannot cancel dispatched action');}
  dispatch(id) {
    const r=this.record(id);valid(r.status==='approved','Action not approved or already dispatched');const g=this.check(r),s=r.snapshot;
    valid(this.db.prepare("UPDATE outbox SET status='dispatching' WHERE id=? AND status='approved'").run(id).changes===1,'Action already claimed');
    let receipt,wire;
    try {
      // Only the exact reviewed immutable transport plan; credentials and
      // account lookup belong to the trusted transport, never the guest.
      wire=this.transport({connection:s.connection,scope:s.scope,plan:s.plan,idempotencyKey:id});
      bounded(wire);
      const result=g.call('interpret',{action:s.action,transport:wire});
      receipt=result.receipt;
      valid(exact(result,['receipt'])&&object(receipt),'Invalid receipt');
      const st=receipt.state;
      valid(st==='confirmed'?exact(receipt,['state','remoteId'])&&str(receipt.remoteId):
        st==='accepted'?exact(receipt,['state']):
        ['rejected','unknown'].includes(st)&&exact(receipt,['state','reason'])&&str(receipt.reason,2000),'Invalid receipt state');
      // The transport, not an untrusted guest, establishes whether a request
      // may have been sent. No invented positive receipt on unknown failure.
      if(wire.kind==='unknown') receipt={state:'unknown',reason:'Transport outcome unknown'};
      else if(wire.kind==='not_sent')receipt={state:'rejected',reason:'Transport did not send'};
      else if(wire.kind!=='http'||wire.status<200||wire.status>=300){
        if(receipt.state!=='rejected'||wire.status>=500)receipt={state:'unknown',reason:'Non-success HTTP outcome'};
      }
    }catch(e){receipt={state:'unknown',reason:'Dispatch or receipt interpretation interrupted'};}
    this.db.prepare('UPDATE outbox SET status=?,receipt=? WHERE id=? AND status=\'dispatching\'').run(receipt.state,stable(receipt),id);
    return receipt;
  }
}
