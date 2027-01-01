// Measure guest execution + worker startup/IPC, excluding model calls and polling.
import { spawnSync } from 'node:child_process';
import { mkdtempSync, mkdirSync, readFileSync, writeFileSync, utimesSync, rmSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join, resolve } from 'node:path';
import { performance } from 'node:perf_hooks';
const executable=resolve(process.argv[2] || 'src-tauri/target/release/llm-wiki-desktop');
const root=mkdtempSync(join(tmpdir(),'llm-wiki-plugin-bench-'));
const module=readFileSync('plugins/filesystem/plugin.wasm').toString('base64');
const now=new Date(Date.now()-3000);
const run=(directory)=> {
  const request={jsonrpc:'2.0',id:1,method:'execute',params:{version:1,module,directory,request:{version:1,method:'scan',params:{version:1,settings:{},known:[]}}}};
  const start=performance.now();
  const result=spawnSync(executable,['--input-plugin-worker'],{input:JSON.stringify(request)+'\n',encoding:'utf8',maxBuffer:7*1024*1024,timeout:15000});
  const ms=performance.now()-start;
  if(result.error || result.status!==0) throw new Error(String(result.error || result.stderr));
  const reply=JSON.parse(result.stdout);
  if(!reply.result || !Array.isArray(reply.result.items)) throw new Error(JSON.stringify(reply.error ?? reply));
  return {ms,items:reply.result.items.length};
};
const cases=[['empty',0],['four-notes',4],['max-image',1]];
try {
  const results=[];
  for(const [name,count] of cases){
    const dir=join(root,name);mkdirSync(dir);
    if(name==='max-image') {
      const bytes=Buffer.alloc(2*1024*1024);
      // Synthetic maximum-sized input; image decoding/model screening are not measured.
      Buffer.from([137,80,78,71,13,10,26,10]).copy(bytes);
      const p=join(dir,'max.png');writeFileSync(p,bytes);utimesSync(p,now,now);
    } else for(let i=0;i<count;i++){const p=join(dir,`note-${i}.md`);writeFileSync(p,'Synthetic work note '.repeat(100));utimesSync(p,now,now);}
    const runs=Array.from({length:10},()=>run(dir));
    if(runs.some(x=>x.items!==count)) throw new Error(`${name} expected ${count} items, got ${JSON.stringify(runs)}`);
    const sorted=runs.map(x=>x.ms).sort((a,b)=>a-b);
    results.push({case:name,runs:runs.length,p50Ms:+((sorted[4]+sorted[5])/2).toFixed(1),p95Ms:+sorted[9].toFixed(1),items:count});
  }
  console.log(JSON.stringify({executable:executable.split('/').slice(-3).join('/'),results},null,2));
}finally{rmSync(root,{recursive:true,force:true});}
