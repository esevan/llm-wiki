#!/usr/bin/env python3
"""Compare actual frozen-feature evaluation rows offline; never call a model.

Supply exact runtime source commits and scored JSONL files. Missing or different
inputs stay visible rather than being imputed from the baseline. This script
reports per-feature wall latency, quality/reliability and stage-call evidence.
"""
import argparse
import json
import re
from pathlib import Path
from statistics import mean


def read_rows(path, sha, model, profile, operations=None):
    if not re.fullmatch(r"[0-9a-f]{40}", sha):
        raise ValueError("Use a full 40-character measured runtime source SHA")
    out = {}
    for line in Path(path).read_text().splitlines():
        if not line.strip():
            continue
        row = json.loads(line)
        if (row.get("scope") not in ("feature", "workflow")
                or row.get("model") != model or row.get("profile") != profile
                or (operations is not None and row.get("operation") not in operations)):
            continue
        if row.get("sourceRef") != sha:
            raise ValueError(f"Unexpected sourceRef for {row.get('caseId')}: {row.get('sourceRef')}")
        case = row["caseId"]
        if case in out:
            raise ValueError(f"Duplicate measured case: {case}; choose an exact round")
        out[case] = row
    return out


def summarize(row):
    if row is None:
        return None
    calls = row.get("token_counts") or {}
    wire = row.get("wireSummary") or {}
    return {
        "sourceRef": row["sourceRef"],
        "caseId": row["caseId"],
        "scope": row.get("scope"),
        "operation": row.get("operation"),
        "model": row.get("model"),
        "profile": row.get("profile"),
        "inputSha256": row.get("input_sha256"),
        "manifestSha256": row.get("manifestSha256"),
        "inputRevision": row.get("inputRevision"),
        "outputSha256": row.get("output_sha256"),
        "rubric": row.get("rubric"),
        "judgeModel": (row.get("judge") or {}).get("model_reported"),
        "status": row.get("status"),
        "modelAttempted": row.get("model_attempted"),
        "contractOk": row.get("contract_ok"),
        "criticalPass": row.get("critical_pass"),
        "rawQuality": row.get("raw_score"),
        "adjustedQuality": row.get("adjusted_score"),
        "qualityDimensions": row.get("dimensions"),
        "criticalChecks": row.get("critical_checks"),
        "wallMs": row.get("latency_ms"),
        "providerCalls": calls.get("providerCalls"),
        "promptTokens": calls.get("prompt"),
        "completionTokens": calls.get("completion"),
        "stages": calls.get("providerStages"),
        "binarySha256s": wire.get("binarySha256s"),
        "harnessRefs": wire.get("harnessRefs"),
        "wireContractSetHash": wire.get("wireContractSetHash"),
    }


def comparable(a, b):
    keys = ("caseId", "scope", "operation", "model", "inputSha256", "inputRevision", "rubric")
    if not all(a.get(k) is not None and a.get(k) == b.get(k) for k in keys):
        return False
    left, right = a["manifestSha256"], b["manifestSha256"]
    if left is not None or right is not None:
        return left is not None and left == right
    # Frozen legacy V1 rows have no manifest digest in the judge output.
    # Do not invent one: an exact input digest and same V1 rubric/case can
    # still establish an input-level comparison, flagged in the result.
    return a["scope"] == "workflow" and "-v1-" in a["rubric"]


def quality_retained(a, b):
    if not b["contractOk"] or not b["criticalPass"]:
        return False
    if b["judgeModel"] != "gpt-6.3-astra":
        return None
    if not isinstance(b["adjustedQuality"], (int, float)):
        return None
    if not isinstance(a["adjustedQuality"], (int, float)):
        # A baseline with no model result is a product failure, not a score to
        # invent. Record the recovered usable output, but do not claim parity.
        return None
    if a["judgeModel"] != b["judgeModel"]:
        return None
    return b["adjustedQuality"] >= a["adjustedQuality"]


def compare(baseline, experiment, target_ms, expected_count):
    rows = []
    for case in sorted(set(baseline) | set(experiment)):
        a, b = summarize(baseline.get(case)), summarize(experiment.get(case))
        matched = a is not None and b is not None and comparable(a, b)
        wall_ok = matched and isinstance(b["wallMs"], (int, float))
        rows.append({
            "caseId": case, "baseline": a, "experiment": b,
            "comparable": bool(matched),
            "manifestDigestAvailable": bool(matched and a["manifestSha256"] is not None),
            "wallDeltaMs": b["wallMs"] - a["wallMs"] if wall_ok and
                isinstance(a["wallMs"], (int, float)) else None,
            "targetMet": b["wallMs"] <= target_ms if wall_ok else None,
            "qualityRetained": quality_retained(a, b) if matched else None,
        })
    paired = [r for r in rows if r["comparable"]]
    complete = (len(rows) == expected_count and len(paired) == expected_count
                and all(r["targetMet"] is not None for r in paired))
    return {
        "targetMsPerFeature": target_ms,
        "expectedFeatures": expected_count,
        "baselineRows": len(baseline), "experimentRows": len(experiment),
        "comparableRows": len(paired), "coverageComplete": complete,
        "allFeaturesMeetLatencyAndQuality": complete and all(
            r["targetMet"] is True and r["qualityRetained"] is True for r in paired
        ),
        "pairedMeanBaselineWallMs": mean([r["baseline"]["wallMs"] for r in paired])
            if paired and all(isinstance(r["baseline"]["wallMs"], (int, float)) for r in paired) else None,
        "pairedMeanExperimentWallMs": mean([r["experiment"]["wallMs"] for r in paired])
            if paired and all(isinstance(r["experiment"]["wallMs"], (int, float)) for r in paired) else None,
        "cases": rows,
    }


def markdown(result, a_sha, b_sha):
    lines = [
        "# Measured latency experiment comparison", "",
        f"- Baseline runtime: `{a_sha}`",
        f"- Experiment runtime: `{b_sha}`",
        f"- Per-feature wall target: {result['targetMsPerFeature']/1000:g}s",
        f"- Comparable cases: {result['comparableRows']}/{result['expectedFeatures']}",
        "- Missing/different cases are not measured improvements. Quality must use the same Astra judge and frozen input.",
        "",
        "| Case | Baseline wall s | Experiment wall s | Raw baseline / experiment | Adjusted baseline / experiment | Critical pass baseline / experiment | Calls baseline / experiment | Input tokens baseline / experiment | Output tokens baseline / experiment | Target | Quality retained | Manifest digest |",
        "|---|---:|---:|---:|---:|---|---:|---:|---:|---|---|---|",
    ]

    def value(row, key, scale=1):
        v = row.get(key) if row else None
        return f"{v/scale:.3f}" if isinstance(v, (int, float)) and scale != 1 else (str(v) if v is not None else "—")

    for r in result["cases"]:
        a, b = r["baseline"], r["experiment"]
        flag = lambda x: "yes" if x is True else ("no" if x is False else "unmeasured")
        lines.append(f"| {r['caseId']} | {value(a,'wallMs',1000)} | {value(b,'wallMs',1000)} | "
                     f"{value(a,'rawQuality')} / {value(b,'rawQuality')} | "
                     f"{value(a,'adjustedQuality')} / {value(b,'adjustedQuality')} | "
                     f"{flag(a.get('criticalPass') if a else None)} / {flag(b.get('criticalPass') if b else None)} | "
                     f"{value(a,'providerCalls')} / {value(b,'providerCalls')} | "
                     f"{value(a,'promptTokens')} / {value(b,'promptTokens')} | "
                     f"{value(a,'completionTokens')} / {value(b,'completionTokens')} | "
                     f"{flag(r['targetMet'])} | {flag(r['qualityRetained'])} | "
                     f"{'matched' if r['manifestDigestAvailable'] else 'unavailable'} |")
    lines.extend(["", f"Full target + quality gate: {'PASS' if result['allFeaturesMeetLatencyAndQuality'] else 'NOT MET OR INCOMPLETE'}."])
    return "\n".join(lines) + "\n"


def main():
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument("--baseline", required=True, action="append")
    ap.add_argument("--experiment", required=True, action="append")
    ap.add_argument("--baseline-sha", required=True, action="append")
    ap.add_argument("--experiment-sha", required=True, action="append")
    ap.add_argument("--operations", help="Comma-separated feature names; defaults to all")
    ap.add_argument("--model", required=True)
    ap.add_argument("--baseline-profile", default="default")
    ap.add_argument("--experiment-profile", default="latency")
    ap.add_argument("--target-ms", type=int, default=10000)
    ap.add_argument("--expected-features", type=int, default=13)
    ap.add_argument("--json-out")
    args = ap.parse_args()
    operations = set(args.operations.split(",")) if args.operations else None
    def merged(paths, shas, profile):
        if len(paths) != len(shas):
            ap.error("Supply one exact source SHA per input file in the same order")
        rows = {}
        for path, sha in zip(paths, shas):
            subset = read_rows(path, sha, args.model, profile, operations)
            if set(subset) & set(rows):
                ap.error("Duplicate cases across inputs; select a single measured baseline per case")
            rows.update(subset)
        return rows
    a = merged(args.baseline, args.baseline_sha, args.baseline_profile)
    b = merged(args.experiment, args.experiment_sha, args.experiment_profile)
    result = compare(a, b, args.target_ms, args.expected_features)
    result["baselineSourceRefs"] = args.baseline_sha
    result["experimentSourceRefs"] = args.experiment_sha
    if args.json_out:
        Path(args.json_out).write_text(json.dumps(result, indent=2) + "\n")
    print(markdown(result, ", ".join(args.baseline_sha), ", ".join(args.experiment_sha)), end="")


if __name__ == "__main__":
    main()
