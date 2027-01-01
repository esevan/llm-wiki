import test from 'node:test';
import assert from 'node:assert/strict';
import {readFileSync,mkdtempSync,writeFileSync,utimesSync,existsSync,rmSync} from 'node:fs';
import {resolve,dirname} from 'node:path';
import {fileURLToPath} from 'node:url';
import {spawnSync} from 'node:child_process';
const root=resolve(dirname(fileURLToPath(import.meta.url)),'../../..');
const worker=process.env.LLM_WIKI_PLUGIN_WORKER??resolve(root,'src-tauri/target/debug/llm-wiki-desktop');
function invoke(module,method,params,directory){
 const r=spawnSync(worker,['--input-plugin-worker'],{input:JSON.stringify({jsonrpc:'2.0',id:1,method:'execute',params:{version:1,module:readFileSync(module).toString('base64'),request:{version:1,method,params},...(directory?{directory}:{})}})+'\n',encoding:'utf8',timeout:15000,maxBuffer:6*1024*1024});
 assert.equal(r.status,0);const result=JSON.parse(r.stdout);assert.equal(result.error,undefined);return result.result;
}
test('newly rebuilt v1 static-note still speaks scan and ack',()=>{
 const m=resolve(root,'plugins/examples/static-note/guest/target/wasm32-unknown-unknown/release/llm_wiki_static_note_plugin.wasm');
 const result=invoke(m,'scan',{version:1,settings:{note:'Existing plugin compatibility'},known:[]});
 assert.equal(result.items[0].text,'Existing plugin compatibility');
 const item=result.items[0];
 assert.equal(invoke(m,'ack',{externalId:'unrelated',receipt:item.receipt}).acknowledged,false);
});
test('newly rebuilt v1 filesystem still reads scoped file and proposes archive, not delete',t=>{
 const dir=mkdtempSync(resolve(root,'.tmp/legacy-sdk-'));t.after(()=>rmSync(dir,{recursive:true,force:true}));
 const file=resolve(dir,'evidence.md');writeFileSync(file,'Existing filesystem compatibility');const past=new Date(Date.now()-10000);utimesSync(file,past,past);
 const m=resolve(root,'plugins/filesystem/guest/target/wasm32-unknown-unknown/release/llm_wiki_filesystem_plugin.wasm');
 const result=invoke(m,'scan',{version:1,settings:{},known:[]},dir);
 assert.equal(result.items[0].text,'Existing filesystem compatibility');const item=result.items[0];
 assert.equal(invoke(m,'ack',{externalId:item.externalId,receipt:item.receipt}).disposition,'archive');
 assert.equal(existsSync(file),true);
});
