#!/usr/bin/env python3
"""Render one actual feature-evaluation report for a chosen corpus/model.

Reads normalized evaluator scores and optional synthetic wire-audit files only;
never calls a model or recomputes scores. Historical and final-source results
must be separate inputs. Raw prompt/response evidence remains in the wire log.
"""
import argparse
import collections
import json
import pathlib
import statistics

DIMS=('groundedness','completeness','constraints','operationFit','clarity','format')

def rows(path):
    return [json.loads(line) for line in path.read_text().splitlines() if line.strip()]

def esc(v):
    if v is None:return '—'
    return str(v).replace('|','\\|').replace('\n',' ').replace('\r',' ')

def mean(v):return f'{statistics.mean(v):.2f}' if v else '—'
def part(n,d):return f'{n}/{d} ({n/d:.1%})' if d else '—'
def status(r):
    raw=r.get('rawStatus') or r.get('status'); normalized=r.get('status')
    result=normalized if raw==normalized else f'{raw} → {normalized}'
    if r.get('failureKind'):result+=f' [{r["failureKind"]}]'
    if r.get('raw_score') is not None and not r.get('critical_pass'):result+=' [critical failure]'
    return result

def wire_counts(r):
    w=r.get('wireSummary') or {};c=w.get('contractStatuses',{})
    if not c:return '—' if not w else '0 calls'
    strict=c.get('strict_wire_schema_pass',0);prompt=c.get('prompt_declared_schema_pass',0);objects=c.get('json_object_only_pass',0)
    failed=sum(v for k,v in c.items() if k not in ('strict_wire_schema_pass','prompt_declared_schema_pass','json_object_only_pass'))
    return f'{strict} strict / {prompt} prompt-schema / {objects} object-only / {failed} other'

def product_adjusted(r):
    # Native no-provider failure affects product availability, not model quality.
    if not r.get('model_attempted',True) and not r.get('contract_ok',False):return 0
    return r.get('adjusted_score')

def summarize(v):
    model=[r for r in v if r.get('model_attempted',True)];usable=[r for r in model if r.get('contract_ok')];judged=[r for r in usable if r.get('raw_score') is not None];passed=[r for r in judged if r.get('critical_pass')];known=[r for r in model if r.get('adjusted_score') is not None]
    feature_usable=sum(r.get('contract_ok',False) for r in v)
    feature_scores=[product_adjusted(r) for r in v]
    latency=[r['latency_ms']/1000 for r in v if isinstance(r.get('latency_ms'),(float,int))]
    ok_latency=[r['latency_ms']/1000 for r in usable if isinstance(r.get('latency_ms'),(float,int))]
    total_known=[(r.get('token_counts') or {}).get('total') for r in v];total_known=[x for x in total_known if isinstance(x,int)]
    return [str(len(v)),part(len(model),len(v)),part(feature_usable,len(v)),part(len(passed),len(model)),mean([r['raw_score'] for r in judged]),mean([r['adjusted_score'] for r in known]) if len(known)==len(model) else 'pending / incomplete',mean(feature_scores) if all(x is not None for x in feature_scores) else 'pending / incomplete',mean(latency),mean(ok_latency),f'{sum(total_known):,} known ({len(total_known)}/{len(v)} rows)' if total_known else '—']

def main():
    p=argparse.ArgumentParser(description=__doc__);p.add_argument('--scores',type=pathlib.Path,action='append',required=True);p.add_argument('--wire-audit',type=pathlib.Path,action='append',default=[]);p.add_argument('--model',required=True);p.add_argument('--version',required=True);p.add_argument('--cohort-label',required=True,help='e.g. final native source, or historical pre-change (never mix them)');p.add_argument('--expected-source-ref',help='known pinned full SHA; validates exact or >=7-character observed prefix without relabeling raw sourceRef');p.add_argument('--out',type=pathlib.Path,required=True);args=p.parse_args()
    data=[r for src in args.scores for r in rows(src) if r.get('model')==args.model]
    if not data:raise ValueError('no actual scores for requested model')
    if any(r.get('evaluationOnly') is not True for r in data):raise ValueError('non-evaluation rows not allowed')
    keys=[(r['caseId'],r['profile'],r.get('sourceRef'),r.get('inputRevision',0),r.get('round',1)) for r in data]
    if len(set(keys))!=len(keys):raise ValueError('duplicate observations; do not silently choose a result')
    refs=sorted({r.get('sourceRef') or r.get('baseline') for r in data})
    if args.expected_source_ref and any(not isinstance(ref,str) or len(ref)<7 or not args.expected_source_ref.startswith(ref) for ref in refs):raise ValueError('observed source does not match explicit pinned full SHA')
    rubrics=sorted({r['rubric'] for r in data})
    if len(rubrics)!=1:raise ValueError('mixed evaluation rubric versions; separate reports required')
    evidence={}
    for f in args.wire_audit:
        for r in rows(f):
            if r.get('model')!=args.model:continue
            key=(r['caseId'],r['profile'],r.get('sourceRef'));evidence[key]=str(pathlib.Path(f.parent.name)/f.name)
    lines=[f'# {args.version} · {args.model} — feature evaluation',f'\nCohort: {args.cohort_label}',f'\nRubric: `{rubrics[0]}`. Tested sourceRefs (as recorded): '+', '.join(f'`{r}`' for r in refs)]
    if args.expected_source_ref:lines.append(f'\nVerified pinned full source: `{args.expected_source_ref}`. Short sourceRef values remain as observed in each row.')
    lines+=['\n**Basis:** '+('actual synthetic native wire request messages, actual per-call response_format contracts, original passed data and hash-matched image assets; final user-visible native artifacts. Stage schema compliance is mechanical, not a second quality score.' if any(r.get('wireSummary') for r in data) else 'Historical frozen fixture + actual native output artifacts. Actual wire context not available for this historical cohort; do not compare as identical rubric to wire-context evaluation.'),'\nQuality dimensions: groundedness 30, completeness 20, constraints 20, operation fit 15, clarity 10, format 5. Raw quality conditional on actual usable output; reliability-adjusted quality counts critical failures and native/model failures as zero when a model attempt was made. Native failure without a provider call has no model quality score; it contributes zero only to product/feature reliability across all evaluated cases. Report model-attempt reliability and product reliability separately. This is not a model violation. Provider latency includes native pipeline and any queue; no intrinsic model throughput claim. Missing token usage is not zero.','\n## Summary by configuration','\n| Config | Features | Model attempted | Feature usable | Critical pass / model attempts | Raw quality (usable + judged) | Adjusted (model attempts) | Product adjusted (all features) | Wall s all | Wall s usable | Total tokens, known rows only |','|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|']
    groups=collections.defaultdict(list)
    for r in data:groups[r['profile']].append(r)
    for profile,v in sorted(groups.items(),key=lambda kv:(kv[0]!='default',kv[0])):
        lines.append('| '+' | '.join([profile]+summarize(v))+' |')
    lines+=['\n## Per-case outcomes','\n| Feature / case | Config | Tested source | Status (raw → normalized) | G/C/Constraints/Fit/Clarity/Fmt | Raw | Model adjusted | Product adjusted | Native wall s | Prompt / completion / total tokens | Calls | Wire compliance |','|---|---|---|---|---|---:|---:|---:|---:|---|---:|---|']
    ordered=sorted(data,key=lambda r:(r['caseId'],r['profile']!='default',r['profile'],r.get('sourceRef','')))
    for r in ordered:
        t=r.get('token_counts') or {};dims=r.get('dimensions');vector='/'.join(str(dims[k]) for k in DIMS) if dims else '—'
        lat=f'{r["latency_ms"]/1000:.3f}' if isinstance(r.get('latency_ms'),(float,int)) else '—'
        cells=[f'{r["operation"]} / `{r["caseId"]}`',r['profile'],r.get('sourceRef') or r.get('baseline'),status(r),vector,r.get('raw_score'),r.get('adjusted_score'),product_adjusted(r),lat,' / '.join(esc(t.get(v)) for v in ('prompt','completion','total')),t.get('providerCalls'),wire_counts(r)]
        lines.append('| '+' | '.join(esc(x) for x in cells)+' |')
    lines+=['\n## Evidence and failure details','\nFull exact synthetic request/response_schema/assistant content is retained in the corresponding wire audit artifact, not repeated in this summary. Prompt, schema and output hashes identify the actual inputs and outputs. No provider headers, private reasoning, or credentials are part of this report.']
    for r in ordered:
        lines.append(f'\n### {r["operation"]} · {r["profile"]} · `{r["caseId"]}`')
        lines.append(f'- **Result:** {status(r)}. {r.get("rationale") or "No judge result."}')
        if r.get('statusNormalization'):lines.append('- Native status correction: '+r['statusNormalization'])
        if r.get('failureEvidence'):lines.append('- Native diagnostic: '+'; '.join(r['failureEvidence'])[:500])
        gaps=r.get('unavailable_context_checks') or []
        if gaps:lines.append('- Unavailable actual input context (not treated as supplied model evidence): '+'; '.join(gaps))
        bad=[x for x in (r.get('critical_checks') or []) if x.get('applicable',True) and not x.get('pass')]
        if bad:lines.append('- Critical failures: '+'; '.join(x['id']+': '+x['evidence'] for x in bad))
        t=r.get('token_counts') or {}; w=r.get('wireSummary') or {}
        if w:
            lines.append(f'- Wire: {wire_counts(r)}; actual foreground calls {w.get("foregroundCalls")}; known provider queue total {esc(w.get("queueMsKnownTotal"))} ms; prompt set hash `{w.get("wirePromptSetHash")}`; contract set hash `{w.get("wireContractSetHash")}`.')
            if w.get("nativeBindingStatuses"):lines.append("- Mechanical native binding checks (where applicable): "+str(w["nativeBindingStatuses"])+".")
            if w.get("canonicalInputStatuses"):lines.append("- Actual rendered input contract check: "+str(w["canonicalInputStatuses"])+".")
            if w.get("canonicalContractMatches"):lines.append("- Selected canonical operation schema comparison: "+str(w["canonicalContractMatches"])+". Request-scoped schema differences recorded, not silently exact.")
            if w.get('harnessRefs'):lines.append('- Harness commit(s): '+', '.join(f'`{x}`' for x in w['harnessRefs'])+'; script SHA256: '+', '.join(f'`{x}`' for x in w.get('harnessFileSha256s',[]))+'; binary SHA256: '+', '.join(f'`{x}`' for x in w.get('binarySha256s',[])))
            if w.get('wireImageDigests'):lines.append('- Actual passed synthetic image hashes: '+', '.join(f'`{d}`' for d in w['wireImageDigests']))
        ef=evidence.get((r['caseId'],r['profile'],r.get('sourceRef')))
        if ef:lines.append(f'- Exact synthetic I/O audit: `{ef}` (matching caseId/config/sourceRef).')
        lines.append(f'- Pinned fixture input hash `{r.get("input_sha256")}`; observed artifact hash `{r.get("output_sha256") or "none"}`; usage complete: {esc(t.get("usageComplete"))}.')
    args.out.parent.mkdir(parents=True,exist_ok=True);args.out.write_text('\n'.join(lines)+'\n');print(f'{len(data)} actual score rows -> {args.out}')
if __name__=='__main__':main()
