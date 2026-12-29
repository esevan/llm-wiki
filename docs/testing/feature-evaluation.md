# Feature-level evaluation

The primary quality and latency unit is a user-facing feature contract:
one action and its final observable result, not the number of model agents
or their internal stages. The held-out
[feature corpus v1](../../tests/evals/feature-complex-v1.json) defines 13
contracts, precise input scenarios, expected facts, critical constraints, and
observable output boundaries. Every case uses synthetic data. It does not train
or tune a model.

Five cases refer to executable [native workflow fixtures](native-workflow-benchmark.md):
refinement draft, refinement turn, reference investigation, Knowledge draft,
and final report generation. Eight additional cases run independent synthetic inputs through actual native
features. Runner availability is not a measured pass. Check individual run
evidence before assigning a quality or latency figure. The
image fixture is a fixed synthetic PNG; its presence alone is not a measured multimodal result.

Each stable `featureId` maps to a versioned `caseId`, exact source corpus and
case ID, public native entrypoint, profile list, independent expected facts,
critical constraints and observable final output. The agent route and internal
agents are diagnostic metadata for the initial architecture, not part of the
feature identity. Future configurations may select a single agent or a
multi-agent workflow through `agents.conf` while retaining the same feature
contract. Current native guarded handlers still constrain arbitrary agent
substitution. Do not claim a configuration supports optional-stage removal
until native execution actually validates that route.

For example, compare a full report generated with and without eligible
verification/polish only when both runs use the same report request and
evidence snapshot. Score the final saved candidate, preserve non-LLM safety
checks and measure end-to-end latency and provider calls. Nested task writer/verifier stages are not headline feature quality
measurements.

Use the 100-point rubric already pinned in the native workflow corpus:
groundedness 30, completeness 20, constraints 20, operation fit 15, clarity 10,
format 5. Native errors, blocked output, unsupported execution/approval or
timeouts remain visible. Record source revision, model, profile, case ID,
elapsed time and calls; distinguish unmeasured, failed and successful runs.
Never silently substitute atomic timings for feature timings.

See [native workflow benchmark](native-workflow-benchmark.md) for executing the corpus.

The additional features use an opt-in native test executable and the same local
provider bridge:

```sh
cargo test --manifest-path src-tauri/Cargo.toml --lib live_complex_additional_feature_benchmark --no-run
python3 scripts/benchmark_native_workflows.py \
  --binary /path/to/copied-test-binary \
  --provider http://127.0.0.1:11435/v1 --model gemma4:latest \
  --test-name live_complex_additional_feature_benchmark \
  --profiles default \
  --cases capture_intake,task_conflict_review,work_log_localization,image_summary,knowledge_revision,task_history_distillation \
  --output .tmp/additional-features.log
```

The six cases call the same native action, persistence and result projection
used by the app. History starts from a synthetic persisted terminal Run and
uses its actual repair action; it measures distillation, not executing the
external coding session itself. Image summary uses the pinned synthetic PNG;
elapsed currently includes draining the automatically queued translation
before the next case. Report cleanup and Notepad use their separate native
runner. Provider-call logs distinguish background costs.

### Promoted Fast routes

Historical Optimized results belong to source `0325c2628c62d2300d210eb6e8d3285b6b2f22de`
and remain recorded with that source/profile. The current built-in `fast` profile
selects exactly its six feature bindings; the other seven inherit Default. To
measure the current source, use `--profiles fast` for the workflow harnesses
and `BENCH_FEATURE_PROFILE=fast` for the additional-feature and note/report
harnesses. The old `optimized` key is only valid on the historical experimental
checkout. Never relabel historical measurements as a new Fast run.
