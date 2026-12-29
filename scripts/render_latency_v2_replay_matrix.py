#!/usr/bin/env python3
"""Summarize deterministic paired native request/response counts and historic Astra scores.
No current model timing/quality is calculated. Only frozen synthetic artifacts.
"""
import json,pathlib,sys,statistics
p,k,u,h=map(pathlib.Path,sys.argv[1:5]);scores={(r['caseId'].rsplit('.',1)[-1],r['operation']):r for r in (json.loads(l) for l in h.read_text().splitlines())}; rows=[]
features=('reference_aware_preview','refinement_turn','reference_aware_investigation','report_generation','notepad_organization','report_cleanup','capture_intake','task_conflict_review','work_log_localization','image_summary','task_history_distillation','knowledge_draft','knowledge_revision')
for v in ('v1','v2'):
 for f in features:
  a=[]
  for profile in ('fast','latency_v2'):
   if f=='reference_aware_preview':
    logs=p/f'{v}-{profile}.log';calls=json.loads((p/f'{v}-{profile}.requests.json').read_text());calls=[{'requestBytes':x['bytes'],'responseBytes':x.get('responseBytes')} for x in calls]
   elif f in ('knowledge_draft','task_history_distillation'):
    logs=k/f'{v}-{profile}-{f}.log';calls=json.loads((k/f'{v}-{profile}-{f}.requests.json').read_text())
   else:
    logs=u/f'{v}-{profile}-{f}.log';transport=json.loads((u/f'{v}-{profile}-{f}.transport.json').read_text());calls=transport['calls'];assert not transport['errors'] and not transport['unconsumedHistoricalResponses'] and all(x['historicalWireSchemaEqual'] for x in calls)
   row=next(json.loads(l.split('BENCH ',1)[1]) for l in logs.read_text().splitlines() if 'BENCH ' in l)
   a.append((row['status'],len(calls),sum(x['requestBytes'] for x in calls),sum(x['responseBytes'] for x in calls) if all(x.get('responseBytes') is not None for x in calls) else None))
  assert a[0][0]==a[1][0]
  sc=scores[v,f];rows.append((v,f,a[0],a[1],sc['latency_ms']/1000,sc['product_adjusted_score']))
print('| Corpus | Feature | Calls Fast→candidate | Request bytes Fast→candidate | Response bytes Fast→candidate | Native replay status | Historical Astra sec / quality |')
print('|---|---|---:|---:|---:|---|---:|')
for v,f,a,b,t,s in rows:
 print(f'| {v} | {f} | {a[1]}→{b[1]} | {a[2]:,}→{b[2]:,} | {a[3] if a[3] is not None else "—"}→{b[3] if b[3] is not None else "—"} | {a[0]} | {t:.3f} / {s} |')
print(f'\nTotal cases: {len(rows)}; historical mean: {statistics.mean(r[4] for r in rows):.4f}s, {sum(r[4]<=10 for r in rows)}/{len(rows)} ≤10s. Native replay calls: {sum(r[2][1] for r in rows)}→{sum(r[3][1] for r in rows)}. Request bytes: {sum(r[2][2] for r in rows):,}→{sum(r[3][2] for r in rows):,}.')
