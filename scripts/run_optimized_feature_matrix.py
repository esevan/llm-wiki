#!/usr/bin/env python3
"""Run 26 frozen native feature cases under one explicitly selected profile.

Requires an already built, separately pinned feature test binary; does not build,
score, retry failed cases, or change the selected provider. Synthetic inputs only.
BENCH_PROVIDER_KEY is inherited from the invoking process, never written.
"""
import argparse
import hashlib
import json
import os
from pathlib import Path
import subprocess
import sys
import time

ROOT = Path(__file__).resolve().parent.parent
WORKFLOWS = (
    "reference_aware_preview", "refinement_turn", "reference_aware_investigation",
    "knowledge_draft", "report_generation",
)
NOTE_REPORT = ("notepad_organization", "report_cleanup")
ADDITIONAL = (
    "capture_intake", "task_conflict_review", "work_log_localization", "image_summary",
    "task_history_distillation", "knowledge_revision",
)


def sha(path):
    digest = hashlib.sha256()
    with path.open("rb") as stream:
        for block in iter(lambda: stream.read(1024 * 1024), b""):
            digest.update(block)
    return digest.hexdigest()


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("--binary", type=Path, required=True)
    p.add_argument("--binary-sha256", required=True)
    p.add_argument("--source-ref", required=True)
    p.add_argument("--provider", required=True)
    p.add_argument("--model", required=True)
    p.add_argument("--profile", default="optimized", choices=("optimized", "default"))
    p.add_argument("--output", type=Path, required=True)
    args = p.parse_args()
    binary = args.binary.resolve()
    head = subprocess.check_output(["git", "-C", str(ROOT), "rev-parse", "HEAD"], text=True).strip()
    tracked_changes = subprocess.run(["git", "-C", str(ROOT), "diff", "--quiet", "HEAD", "--"]).returncode
    if head != args.source_ref or tracked_changes or sha(binary) != args.binary_sha256:
        p.error("checkout/binary does not match clean exact source and pinned executable")
    output = args.output.resolve()
    output.mkdir(parents=True, exist_ok=False)
    bridge = ROOT / "scripts/benchmark_native_workflows.py"
    cases = [(v, feature, group) for v in ("v1", "v2")
             for group, features in (("workflow", WORKFLOWS), ("note_report", NOTE_REPORT), ("additional", ADDITIONAL))
             for feature in features]
    # Run expensive knowledge generation/revision last: a stalled request should
    # not contaminate earlier unrelated feature latencies. Same serial policy as
    # previous benchmark; no retries or concurrency changes.
    cases.sort(key=lambda row: row[1] in ("knowledge_draft", "knowledge_revision"))
    manifest = {"sourceRef": head, "binarySha256": args.binary_sha256,
                "bridgeSha256": sha(bridge), "model": args.model, "profile": args.profile,
                "corpusSha256": {f.name: sha(f) for f in (ROOT / "tests/evals").glob("*complex*.json*")},
                "requestedCases": [f"{v}/{feature}" for v, feature, _ in cases]}
    (output / "run.json").write_text(json.dumps(manifest, indent=2) + "\n")
    invalid = []
    for version, feature, group in cases:
        test_name = "live_complex_additional_feature_benchmark" if group == "additional" else (
            "live_feature_workflow_v2_benchmark" if version == "v2" else (
                "live_feature_note_report_benchmark" if group == "note_report" else "live_complex_workflow_benchmark"))
        env = os.environ.copy()
        env.pop("BENCH_FEATURE_CORPUS", None)
        env.update(BENCH_SOURCE_REF=head, BENCH_FEATURE_PROFILE=args.profile)
        if group == "additional" and version == "v2":
            env["BENCH_FEATURE_CORPUS"] = "v2"
        log = output / version / f"{args.profile}-{feature}.log"
        result = subprocess.run([sys.executable, str(bridge), "--binary", str(binary),
                                 "--provider", args.provider, "--model", args.model,
                                 "--test-name", test_name, "--profiles", args.profile,
                                 "--cases", feature, "--capture-io", "--timeout", "180",
                                 "--output", str(log)], env=env, cwd=ROOT)
        rows = []
        if log.is_file():
            for line in log.read_text().splitlines():
                for marker in ("FEATUREBENCH ", "WORKBENCH "):
                    if marker in line:
                        rows.append(json.loads(line.split(marker, 1)[1]))
                        break
        valid = (result.returncode == 0 and len(rows) == 1 and
                 rows[0].get("profile") == args.profile and rows[0].get("sourceRef") == head and
                 rows[0].get("featureId", rows[0].get("workflow")) == feature)
        if not valid:
            invalid.append(f"{version}/{feature}")
        print(json.dumps({"version": version, "feature": feature, "harnessValid": valid,
                          "exitCode": result.returncode, "nativeStatus": rows[0].get("status") if rows else None,
                          "elapsedMs": rows[0].get("elapsedMs") if rows else None}), flush=True)
        trace = log.with_suffix(".http.jsonl")
        transport_problem = trace.is_file() and any(json.loads(line).get("httpStatus") == 599 for line in trace.read_text().splitlines())
        # Same 30-second guard after an upstream transport error as historical
        # runs; it isn't part of the measured native feature elapsed time.
        time.sleep(30 if transport_problem else 3)
    (output / "completion.json").write_text(json.dumps({"harnessInvalid": invalid, "expectedCases": len(cases)}, indent=2) + "\n")
    return int(bool(invalid))


if __name__ == "__main__":
    raise SystemExit(main())
