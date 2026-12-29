#!/usr/bin/env python3
"""Render versioned evaluation-only JSONL corpus and scored measurements to README.

No provider calls, training, or private data. The generated tables retain
failed/unmeasured rows, with one row per public user-facing feature.
"""
import argparse
import json
from pathlib import Path

DIMS = (("groundedness", 30), ("completeness", 20), ("constraints", 20),
        ("operationFit", 15), ("clarity", 10), ("format", 5))
MODELS = ("gpt-6.3-astra", "gemma4:latest")
START = "<!-- operation-evaluation:start -->"
END = "<!-- operation-evaluation:end -->"


def json_rows(path):
    return [json.loads(line) for line in Path(path).read_text().splitlines()
            if line.strip()]


def cell(value):
    if value is None:
        return "—"
    return str(value).replace("|", "\\|").replace("\n", "<br>")


def mdrow(*values):
    return "| " + " | ".join(cell(v) for v in values) + " |"


def numeric(value, divisor=1, digits=0):
    return f"{value/divisor:.{digits}f}" if isinstance(value, (int, float)) else "—"


def dim_value(row, dim):
    value = (row.get("dimensions") or {}).get(dim)
    if isinstance(value, dict):
        return value.get("score")
    return value


def canonical_commit(value, commits):
    if not value:
        return None
    matches = [c for c in commits if c.startswith(value) or value.startswith(c)]
    if len(matches) != 1:
        return value
    return matches[0]


def render_features(manifest, scores, commits, run_date, korean=False):
    features = manifest["features"]
    known = {f["caseId"]: f for f in features}
    if len(known) != len(features):
        raise ValueError("duplicate feature evaluation case")
    # A row binds the fixed feature case, exact measured code commit, model,
    # and profile. Shared routes are measured once; never fabricate scores.
    observations = {}
    for s in scores:
        # The public manifest keys by caseId; logicalCaseId is a distinct
        # namespaced provenance label, not the public case identifier.
        cid = s.get("caseId") or s.get("logicalCaseId")
        if cid not in known:
            continue  # internal diagnostics, not product feature scores
        commit = canonical_commit(s.get("sourceRef") or s.get("testedCommit") or s.get("baseline"), commits)
        profile = s.get("profile","default")
        if profile.startswith("shared"):
            profile = "default"
        key = (commit,cid,s.get("model"),profile)
        if key in observations:
            raise ValueError(f"duplicate feature observation: {key}")
        observations[key] = s
    model_labels = ("Astra 6.3","Gemma4 E4B")
    version = manifest.get("version", 1)
    corpus_link = ("[고정 기능 평가셋](tests/evals/feature-complex-v1.json) · [워크플로우 원본](tests/evals/workflow-complex-v1.jsonl)" if korean else "[Frozen feature corpus](tests/evals/feature-complex-v1.json) · [Native input corpus](tests/evals/workflow-complex-v1.jsonl)") if version == 1 else ("[v2 워크플로우 평가셋](tests/evals/feature-complex-v2-workflow.json) · [v2 추가 기능 평가셋](tests/evals/feature-complex-v2-additional.json)" if korean else "[V2 workflows](tests/evals/feature-complex-v2-workflow.json) · [V2 additional features](tests/evals/feature-complex-v2-additional.json)")
    version_note = ("v1은 최초 진단용 평가로 실제 기능 경로를 실행했으나 입력 다양성·출력 계약 표현에 한계가 있습니다. v2와 같은 기준으로 비교하지 않습니다." if korean else "V1 is an initial diagnostic evaluation: it exercises native features but has limited input diversity and imperfect output-contract coverage. Do not compare its quality scores directly with V2.")
    if korean:
        lines = [START,"",f"## AI 기능 평가 매트릭스 (v{version})", "",
                 f"평가일: **{run_date} (미 중부시간)** · 사용자가 실행하는 AI 기능 **{len(features)}개**.",
                 "", "평가 단위는 실제 기능의 입력부터 최종 저장/표시 결과까지입니다. 복잡한 독립 합성 평가셋은 학습 자료가 아닙니다.",
                 "", "블라인드 심사 모델: **GPT-6.3 Astra**. 품질 셀은 총점/보정점; 세부 점수 순서는 근거(30)·완전성(20)·제약(20)·적합성(15)·명료성(10)·형식(5)입니다. 실패/핵심 제약 위반은 보정 0, 채점이 없으면 —. 시간은 실제 end-to-end 초, 토큰은 제공업체 보고 입력/출력 수입니다.",
                 "", corpus_link, "",
                 "<details>","<summary>고정 평가 사례 목록: 핵심 조건 및 실제 관측 결과</summary>","",
                 mdrow("평가 ID","사용자 기능","핵심 기대 조건","실제 관측 결과"),mdrow("---","---","---","---")]
    else:
        lines = [START,"",f"## AI feature evaluation matrix (v{version})","",
                 f"Evaluation date: **{run_date} (US Central)** · **{len(features)} user-facing AI functions**.",
                 "", "The evaluation unit is the actual function from input to final displayed or persisted result. Frozen complex synthetic cases are held-out evaluation data, not training material.",
                 "", "Blind quality judge: **GPT-6.3 Astra**. Quality cells show raw/adjusted scores and the six subscores ordered Groundedness(30) · Completeness(20) · Constraints(20) · Operation fit(15) · Clarity(10) · Format(5). Model/critical-constraint failure contributes adjusted 0; missing judgments are —. Performance is end-to-end seconds plus provider-reported input/output tokens.",
                 "", corpus_link, "",
                 "<details>","<summary>All frozen feature evaluation cases and observable outputs</summary>","",
                 mdrow("Case ID","User-facing function","Expected facts / constraints","Observable output"),mdrow("---","---","---","---")]
    if version == 1:
        lines.insert(5, version_note + "\n")
    for f in features:
        expected = "; ".join(str(x) for x in f.get("expected", []))
        lines.append(mdrow("`"+f["caseId"]+"`",f["label"],expected,f["observableOutput"]))
    lines.extend(["","</details>",""])

    def quality_perf(row):
        if row is None:
            return "—", "미측정" if korean else "not measured"
        dims = "/".join(cell(dim_value(row,name)) for name,_ in DIMS)
        quality = f"{cell(row.get('raw_score'))}/{cell(row.get('adjusted_score'))}<br>{dims}"
        tokens=row.get("token_counts") or {}
        usage=f"{numeric(tokens.get('prompt'))}/{numeric(tokens.get('completion'))}"
        if isinstance(tokens.get("total"), (int, float)):
            usage += f" ({numeric(tokens.get('total'))} total)"
        if tokens.get("usageComplete") is False or row.get("usageComplete") is False:
            usage += " (partial)"
        status=row.get("status") or ("ok" if row.get("contract_ok") else "failed")
        if row.get("contract_ok") and row.get("critical_pass") is False:
            status += "; critical fail"
        return quality,f"{numeric(row.get('latency_ms'),1000,2)}s<br>{usage}<br>{status}"

    # A single public row per fixture. Keep each cell tied to its actual
    # runtime commit, selecting the first supplied commit only for duplicate
    # experiments; enumerate later measurements separately.
    configs = [(m,label,p) for m,label in zip(MODELS,model_labels) for p in ("default","fast")]
    headings = ["평가 사례" if korean else "Evaluation case", "측정 커밋" if korean else "Runtime commit"]
    for _,label,p in configs:
        headings.extend([f"{label} {p} "+("품질" if korean else "quality"), f"{label} {p} "+("성능" if korean else "performance")])
    lines.extend([mdrow(*headings),mdrow(*(["---"]*len(headings)))])
    selected_primary = {}
    for f in features:
        cid=f["caseId"]
        row=["`"+f["featureId"]+"`<br>`"+cid+"`"]
        primary = {}
        for model,_,profile in configs:
            for commit in commits:
                exact=observations.get((commit,cid,model,profile))
                if exact is not None:
                    primary[model,profile]=(commit,exact)
                    break
        source_refs=sorted({c for c,_ in primary.values()})
        row.append("<br>".join("`"+c+"`" for c in source_refs) if source_refs else "—")
        for model,_,profile in configs:
            found=primary.get((model,profile))
            if found:
                selected_primary[cid,model,profile]=found
                quality,perf=quality_perf(found[1])
                if len(source_refs)>1:
                    perf+="<br>`"+found[0]+"`"
                row.extend([quality,perf])
            elif profile=="fast" and "fast" not in f.get("profiles",[]) and (model,"default") in primary:
                row.extend(["← default","공통 경로" if korean else "shared route"])
            else:
                row.extend(quality_perf(None))
        lines.append(mdrow(*row))
    lines.append("")
    for model,label in zip(MODELS,model_labels):
        for profile in ("default","fast"):
            applicable=[f for f in features if profile=="default" or profile in f.get("profiles",[])]
            selected=[selected_primary[f["caseId"],model,profile][1] for f in applicable if (f["caseId"],model,profile) in selected_primary]
            measured=[r for r in selected if isinstance(r.get("adjusted_score"),(int,float))]
            usable=[r for r in selected if r.get("contract_ok") is True]
            safe=[r for r in usable if r.get("critical_pass") is True]
            if measured:
                raw=[r["raw_score"] for r in usable if isinstance(r.get("raw_score"),(int,float))]
                mean=sum(r["adjusted_score"] for r in measured)/len(measured)
                lines.append(f"- {label} {profile}: {len(selected)}/{len(applicable)} "+("측정" if korean else "measured")+f", {len(usable)}/{len(selected)} "+("정상 결과" if korean else "usable")+f", {len(safe)}/{len(selected)} "+("핵심 조건 통과" if korean else "critical pass")+f", "+("보정 평균" if korean else "adjusted mean")+f" {mean:.2f}; "+("정상 결과 원점수 평균" if korean else "conditional raw mean")+f" {numeric(sum(raw)/len(raw) if raw else None,1,2)}.")
    lines.append("")
    extra = [(k,r) for k,r in observations.items() if k[3]=="lean_report" or selected_primary.get((k[1],k[2],k[3]), (None,None))[0]!=k[0]]
    if extra:
        lines.extend(["### 추가 프로필·재측정" if korean else "### Additional profile experiments and reruns","",
                      mdrow("Case","Runtime commit","Model","Profile","Quality","Performance"),mdrow(*(["---"]*6))])
        for (commit,cid,model,profile),r in sorted(extra):
            lines.append(mdrow(cid,"`"+commit+"`",model,profile,*quality_perf(r)))
        lines.append("")
    if version == 1:
        lines.append("v1의 Default 집계는 실제로 측정된 13개 사례(5개 기존 2cd91c9, 8개 1ca03d7)의 진단용 통계이며 전체 단일 커밋의 품질 기준점은 아닙니다. Task history의 기존 판단에는 폐기 예정 projection 필드의 null값을 불리하게 해석한 한계가 있어 v2에서 selector를 수정했습니다." if korean else "V1 Default aggregates the 13 measured cases (five on 2cd91c9 and eight on 1ca03d7) as historical diagnostic statistics, not a single-commit quality baseline. The V1 history score was partly affected by a deprecated nullable projection field; V2 uses the current semantic projection.")
        lines.append("V1 Gemma: Knowledge 실행의 upstream timeout 이후 일부 Report/Fast 요청은 대기열 영향이 있었으므로 관측된 실패 및 지연을 그대로 기록하며 모델 고유 성능으로 해석하지 않습니다." if korean else "V1 Gemma: an upstream Knowledge timeout affected the queue for subsequent Report/Fast requests. Their observed failures and delays are retained, not interpreted as intrinsic model performance.")
    lines.append("")
    lines.extend([END,""])
    return "\n".join(lines)


def replace_block(text, block):
    if START in text:
        if END not in text:
            raise ValueError("existing README evaluation block is incomplete")
        return text.split(START,1)[0]+block+text.split(END,1)[1].lstrip("\n")
    return text.rstrip()+"\n\n"+block


def main():
    p=argparse.ArgumentParser()
    p.add_argument("--features", action="append", required=True, help="Feature-level manifest JSON; repeat for versions or split corpora")
    p.add_argument("--scores", action="append", required=True)
    p.add_argument("--commit", action="append", required=True)
    p.add_argument("--date", required=True)
    p.add_argument("--repo", type=Path, default=Path.cwd())
    args=p.parse_args()
    scores=[s for path in args.scores for s in json_rows(path)]
    versions={}
    for source in args.features:
        manifest=json.loads(Path(source).read_text())
        version=manifest.get("version",1)
        if version in versions:
            versions[version]["features"].extend(manifest["features"])
        else:
            versions[version]=manifest
    for name,ko in (("README.md",False),("README.ko.md",True)):
        path=args.repo/name
        blocks=[render_features(m,scores,args.commit,args.date,ko).replace(START,"").replace(END,"").strip() for _,m in sorted(versions.items())]
        block=START+"\n\n"+"\n\n".join(blocks)+"\n\n"+END+"\n"
        path.write_text(replace_block(path.read_text(),block))


if __name__=="__main__":
    main()
