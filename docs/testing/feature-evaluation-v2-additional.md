# Feature evaluation v2: additional native actions

The [held-out v2 additional corpus](../../tests/evals/feature-complex-v2-additional.json)
defines six independent realistic user actions. V1 inputs and observations are
unchanged. Each input contains the user action payload, synthetic persisted
source records and assets. The independent `expected`, `critical`, output
selectors and invariants are evaluator-only and are never submitted to the
application's model. In particular, no reference answer is injected into a
request.

- **Capture intake:** an authored note and two dated PNG documents disagree.
  The final Capture projection must preserve current and superseded facts.
- **Conflict review:** an actual task revision, historical work and decisions,
  plus dated Vault documents. Only retrieved evidence may support a finding.
  The invariant reports which documents were retrieved; raw excerpts do not
  count as generated findings.
- **Image summary:** the actual attachment image is the model's visual input;
  the authored adjacent work-log note is not included in the image prompt.
  The foreground timer ends after the image result is visible. Automatic
  translation is drained separately after the result row.
- **Work-log localization:** a Korean/English work-log note and an independent
  quotation image trigger text translation and image summarization
  separately. Both jobs must reach terminal state; judge the bilingual
  body and image summary independently, not as one input to a translator.
- **History distillation:** a fixed durable terminal Run, actual task
  definition/decision and completed Run item provide model context. Native
  repairs persist a work-log and semantic Journey projection. Recorded
  historical events remain a mechanical chronology check, not AI-generated
  claim credit; the old null Journey field is not a functional failure.
- **Knowledge revision:** immutable v1/v2 draft articles, actual source work
  records and completed comparison provide review context. The proposed
  article and applicable status are evaluated without applying/publishing.
  Existing V1 showed an invalid severity could block a plausible proposal;
  this fixture does not change the production schema or validator.

All four PNG assets are synthetic, visually reviewed and byte-hash pinned.
`assets/v2-additional/render.swift` is the Mac rendering source; the committed
PNG bytes, not any re-render, are the evaluation inputs.

Preflight the exact fixtures without a provider invocation, using a compiled
test binary or Cargo. This verifies fixture preparation only and emits
`PREFLIGHT`, not quality/latency rows:

```sh
BENCH_FEATURE_CORPUS=v2 BENCH_PREFLIGHT_ONLY=1 \
BENCH_PROVIDER_URL=http://127.0.0.1:9/v1 BENCH_PROVIDER_MODEL=fixture-only \
cargo test --manifest-path src-tauri/Cargo.toml --lib \
  live_complex_additional_feature_benchmark -- --ignored --nocapture
```

For actual evaluation, unset preflight and pass `BENCH_FEATURE_CORPUS=v2`
to the [native benchmark bridge](native-workflow-benchmark.md) with
`--test-name live_complex_additional_feature_benchmark`. Use
`--cases` to select the stable feature IDs. Actual rows record the exact
manifest input, model, source revision, final persisted/visible output,
native job states, and elapsed time excluding fixture preparation. Never
combine v1/v2 quality or timing observations as if their inputs were identical.
