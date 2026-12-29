# Native workflow benchmark

Use the fixed, synthetic evaluation-only corpus in [tests/evals/workflow-complex-v1.json](../../tests/evals/workflow-complex-v1.json). The matching [JSONL](../../tests/evals/workflow-complex-v1.jsonl) contains exact scenario inputs and independent checklists in the common 100-point rubric: groundedness 30, completeness 20, constraints 20, operation fit 15, clarity 10, format 5. Do not use the evaluation cases for training or tune their expected facts to observed model output.

The benchmark is opt-in. It uses a fresh isolated SQLite database, Vault, settings and synthetic records per case. It invokes actual native preview, refinement turn, reference investigation, Knowledge draft and full report-generation paths. Default and Fast are distinct for preview and turn in the historical baseline; shared routes are run once under Default. Throughput of background calls is not mistaken for user-visible latency.

From the chosen source checkout:

```sh
cargo test --manifest-path src-tauri/Cargo.toml --lib workflow_corpus_is_held_out_and_pins_five_features
cargo test --manifest-path src-tauri/Cargo.toml --lib live_complex_workflow_benchmark --no-run
python3 scripts/benchmark_native_workflows.py \
  --binary /path/to/copied-test-binary \
  --provider http://127.0.0.1:11435/v1 --model gemma4:latest \
  --output .tmp/workflow-benchmark/gemma-complex-v1.log
```

Set `BENCH_PROVIDER_KEY` in the invoking process environment only if the loopback provider needs it. Never commit keys, runtime logs containing real user content, or application settings. The bridge sends only synthetic test requests, logs per-call status and provider-reported token usage (null when unavailable), request/response sizes and latency, and serializes requests to avoid competing benchmark calls. Use a fresh output path; no overwrite. The `WORKBENCH` rows contain actual persisted outputs, statuses, exact input, profile and wall-time. The sibling `.http.jsonl` file contains call-level metrics; speculative calls after a row's completion are separate background cost, not foreground elapsed time. Failed/quality-blocked rows must remain visible, and semantic rubric scores are independent of native completion. A mock smoke run proves only fixture wiring, not model quality or performance.

The initial source baseline is `2cd91c9`; when running another source revision, record that revision separately from the corpus baseline. The full report generation path includes its nested report task operations; internal agents do not receive standalone evaluation scores. Native tests reside in `src-tauri/src/native/workflow_benchmarks.rs` and are excluded from the default live provider run.

For additional feature-level cases, select the exact feature corpus and live test:
```sh
BENCH_SOURCE_REF=1ca03d7 python3 scripts/benchmark_native_workflows.py \
  --binary /path/to/copied-test-binary --provider http://127.0.0.1:11435/v1 \
  --model gemma4:latest --test-name live_feature_note_report_benchmark \
  --output .tmp/workflow-benchmark/gemma-note-report.log
```
The [feature corpus](../../tests/evals/feature-complex-v1.json) pins Notepad organize-and-save and report cleanup preview inputs. `FEATUREBENCH` rows retain the actual reopened saved note or cleanup preview and independently verify that the original report remains unchanged. Setup of the previously saved report is excluded from measured latency. Use `BENCH_FEATURE_CORPUS` to point a historical source checkout at the same pinned corpus.

## Natural feature corpus v2 and synthetic I/O audit

The separately versioned [natural workflow feature corpus](../../tests/evals/feature-complex-v2-workflow.json) contains seven user actions: preview generation, refinement turn, reference investigation, private Knowledge draft, multi-task report generation, organized Notepad save and report cleanup preview. Inputs are split into user action, actual persisted synthetic seed records and any assets. Expected facts, critical checks, output selectors and invariants are held out from model prompts. V1 findings are historical; do not change the old fixtures to match new outputs.

The report case uses four selected tasks with different states, an unrelated unselected task, in-period and historical logs, completion evidence, a linked saved Run final report (context only), historical published Knowledge, user profile, and a Korean report request with task intents, scoped and unscoped extra sections and TOC. The offline preflight verifies the real production evidence collector retained critical facts and that unselected task evidence is absent. It does not establish model quality.

```sh
cargo test --manifest-path src-tauri/Cargo.toml --lib feature_workflow_v2_preflight -- --nocapture
cargo test --manifest-path src-tauri/Cargo.toml --lib live_feature_workflow_v2_benchmark --no-run
BENCH_SOURCE_REF=<exact-tested-revision> python3 scripts/benchmark_native_workflows.py \
  --binary /path/to/copied-test-binary --provider http://127.0.0.1:11435/v1 \
  --model gemma4:latest --test-name live_feature_workflow_v2_benchmark \
  --profiles default --cases report_generation --capture-io \
  --output .tmp/workflow-benchmark/gemma-v2-report.log
```

Use `--capture-io` only with these isolated synthetic fixtures. It writes a restricted-permission sibling `.io.jsonl` with the exact model request, successful response choices, call index, provider queue time, HTTP status, duration and usage. Authorization headers and credential fields are never captured; embedded raster bytes are replaced by a SHA-256 digest, byte count and media type. Raw provider errors are not captured. Keep this evidence private unless deliberately reviewed for publication; never run capture against personal task records. In a timeout investigation, preferably run one case per invocation, waiting for the provider to become idle before the next to prevent queue contamination.
