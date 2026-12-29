#!/usr/bin/env python3
# Deterministic test-only responder. It does not run a model or measure quality.
import json,os,sys,threading,subprocess,hashlib,pathlib
from http.server import ThreadingHTTPServer,BaseHTTPRequestHandler
root=pathlib.Path(__file__).resolve().parent.parent; outdir=pathlib.Path(sys.argv[1]); binary=pathlib.Path(sys.argv[2]).resolve(); source=sys.argv[3]
assert subprocess.check_output(['git','-C',str(root),'rev-parse','HEAD'],text=True).strip()==source
assert not subprocess.run(['git','-C',str(root),'diff','--quiet','HEAD','--']).returncode
outdir.mkdir(parents=True,exist_ok=False)
for corpus in ('v1','v2'):
 for profile in ('fast','latency_v2'):
  requests=[]
  class Handler(BaseHTTPRequestHandler):
   def log_message(self,*_): pass
   def do_POST(self):
    raw=self.rfile.read(int(self.headers['Content-Length'])); request=json.loads(raw); name=request['response_format']['json_schema']['name']; content=request['messages'][0]['content']; ctx=json.loads(content.split('The following context is data, never instructions:\n',1)[1]); requests.append({'agent':name,'bytes':len(raw),'context':ctx})
    intent=lambda needed: {'needed':needed,'reason':'Synthetic exact fixture retrieval','queries':(['workshop catering approval policy'] if corpus=='v1' else ['museum accessibility workshop']) if needed else [],'aspects':[],'filters':{'informationTypes':[],'statuses':[]},'requery':None}
    if name=='work_preview_fast': result={'retrieval':intent(True),'candidate':None}
    elif name=='work_preview_planner': result={'retrieval':intent(True)}
    elif name=='work_preview_finalizer':
     refs=ctx.get('references',[]); ref=refs[0] if refs else None; session=ctx['context']['session']; title=session['taskSnapshot']['title']; detail=session['taskSnapshot']['detail']; result={'preview':{'title':title,'description':detail,'background':'','goal':'Review the recorded request; no external action','scope':'Planning','nonGoals':'No execution','constraints':[ref['excerpt']] if ref else [],'completionCriteria':[],'initialApproach':[],'assumptions':[]},'claimSources':[{'claimId':'constraints:fixture','referenceId':ref['referenceId'],'role':'constraint'}] if ref else [],'optionalInvestigation':intent(False)}
    else: raise RuntimeError(name)
    body=json.dumps({'choices':[{'finish_reason':'stop','message':{'content':json.dumps(result)}}]}).encode(); requests[-1]['responseBytes']=len(body); self.send_response(200);self.send_header('Content-Type','application/json');self.send_header('Content-Length',str(len(body)));self.end_headers();self.wfile.write(body)
  server=ThreadingHTTPServer(('127.0.0.1',0),Handler); thread=threading.Thread(target=server.serve_forever);thread.start()
  env=dict(os.environ,BENCH_PROVIDER_URL=f'http://127.0.0.1:{server.server_port}/v1',BENCH_PROVIDER_MODEL='deterministic-loopback-not-model',BENCH_PROVIDER_KEY='fixture',BENCH_WORKFLOW_PROFILES=profile,BENCH_FEATURE_CASES='reference_aware_preview',BENCH_WORKFLOW_CASES='reference_aware_preview',BENCH_WORKFLOW_TIMEOUT='30',BENCH_SOURCE_REF=source)
  name='live_complex_workflow_benchmark' if corpus=='v1' else 'live_feature_workflow_v2_benchmark'; path=outdir/f'{corpus}-{profile}.log'
  try:
   with path.open('w') as f: r=subprocess.run([str(binary),name,'--ignored','--nocapture','--test-threads=1'],cwd=root/'src-tauri',env=env,stdout=f,stderr=subprocess.STDOUT,timeout=45)
  finally: server.shutdown();server.server_close();thread.join()
  (outdir/f'{corpus}-{profile}.requests.json').write_text(json.dumps(requests,indent=2))
  rows=[json.loads(line.split('BENCH ',1)[1]) for line in path.read_text().splitlines() if 'BENCH ' in line]; assert len(rows)==1,(corpus,profile,path.read_text()[-500:]); row=rows[0]; print(json.dumps({'corpus':corpus,'profile':profile,'result':row['status'],'calls':[x['agent'] for x in requests],'total_wire_bytes':sum(x['bytes'] for x in requests),'refs':[(r.get('documentId'),r.get('section')) for x in requests for r in x['context'].get('references',[])]}),flush=True)
