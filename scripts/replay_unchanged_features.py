#!/usr/bin/env python3
"""Deterministic native replay of the ten unchanged Fast routes (20 frozen cases).
Uses only previously recorded synthetic fixture provider responses. No model or
live data. No current model quality or latency claims. Outputs raw native rows
and actual HTTP request/response sizes; schema/response rejection stays visible.
"""
import json,os,pathlib,subprocess,sys,threading,collections
from http.server import ThreadingHTTPServer,BaseHTTPRequestHandler
root=pathlib.Path(__file__).resolve().parent.parent
out=pathlib.Path(sys.argv[1]);binary=pathlib.Path(sys.argv[2]).resolve();source=sys.argv[3];historical=pathlib.Path(sys.argv[4]);out.mkdir(parents=True,exist_ok=False)
assert subprocess.check_output(['git','-C',str(root),'rev-parse','HEAD'],text=True).strip()==source
workflows=('refinement_turn','reference_aware_investigation','report_generation');notes=('notepad_organization','report_cleanup');additional=('capture_intake','task_conflict_review','image_summary','work_log_localization','knowledge_revision')
for version in ('v1','v2'):
 for feature in (*workflows,*notes,*additional):
  previous=historical/version/f'optimized-{feature}.io.jsonl'; traces=sorted((json.loads(l) for l in previous.read_text().splitlines()),key=lambda r:r['callIndex']); assert all(t['httpStatus']==200 and t.get('responseChoices') for t in traces)
  for profile in ('fast','latency_v2'):
   calls=[]; errors=[]; pool=collections.defaultdict(collections.deque); lock=threading.Lock()
   def agent_key(request):
    fmt=request['response_format']; return fmt.get('json_schema',{}).get('name') or fmt['type']
   for t in traces: pool[agent_key(t['request'])].append(t)
   class Handler(BaseHTTPRequestHandler):
    def log_message(self,*_):pass
    def do_POST(self):
     raw=self.rfile.read(int(self.headers['Content-Length'])); req=json.loads(raw);schema=req['response_format'];name=agent_key(req); status=200;equal=False
     with lock:
      if pool[name]:
       prior=pool[name].popleft();equal=schema==prior['request']['response_format'];body=json.dumps({'choices':prior['responseChoices']},ensure_ascii=False,separators=(',',':')).encode()
      else:
       status=422;body=b'{}';errors.append('unexpected additional or different agent call: '+name)
      calls.append({'agent':name,'requestBytes':len(raw),'responseBytes':len(body),'historicalWireSchemaEqual':equal,'status':status})
     self.send_response(status);self.send_header('Content-Type','application/json');self.send_header('Content-Length',str(len(body)));self.end_headers();self.wfile.write(body)
   server=ThreadingHTTPServer(('127.0.0.1',0),Handler);thread=threading.Thread(target=server.serve_forever);thread.start()
   env=dict(os.environ,BENCH_PROVIDER_URL=f'http://127.0.0.1:{server.server_port}/v1',BENCH_PROVIDER_MODEL='deterministic-historical-fixture-replay',BENCH_PROVIDER_KEY='fixture',BENCH_WORKFLOW_PROFILES=profile,BENCH_FEATURE_PROFILE=profile,BENCH_FEATURE_CASES=feature,BENCH_WORKFLOW_CASES=feature,BENCH_WORKFLOW_TIMEOUT='30',BENCH_SOURCE_REF=source);env.pop('BENCH_FEATURE_CORPUS',None)
   if feature in additional:
    test='live_complex_additional_feature_benchmark'
    if version=='v2':env['BENCH_FEATURE_CORPUS']='v2'
   else:test='live_feature_workflow_v2_benchmark' if version=='v2' else ('live_feature_note_report_benchmark' if feature in notes else 'live_complex_workflow_benchmark')
   path=out/f'{version}-{profile}-{feature}.log'
   try:
    with path.open('w') as f:r=subprocess.run([str(binary),test,'--ignored','--nocapture','--test-threads=1'],cwd=root/'src-tauri',env=env,stdout=f,stderr=subprocess.STDOUT,timeout=45)
   finally:server.shutdown();server.server_close();thread.join()
   rows=[json.loads(l.split('BENCH ',1)[1]) for l in path.read_text().splitlines() if 'BENCH ' in l]; row=rows[0] if len(rows)==1 else {}; remaining=sum(len(v) for v in pool.values());summary={'version':version,'profile':profile,'feature':feature,'nativeStatus':row.get('status'),'exitCode':r.returncode,'calls':calls,'unconsumedHistoricalResponses':remaining,'errors':errors};(out/f'{version}-{profile}-{feature}.transport.json').write_text(json.dumps(summary,indent=2));print(json.dumps(summary),flush=True)
