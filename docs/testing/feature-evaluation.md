# Feature-level evaluation

The primary quality and latency unit is a user-facing feature contract:
one action and its final observable result, not the number of model agents
or their internal stages. The held-out
[feature corpus v1](../../tests/evals/feature-complex-v1.json) defines 14
contracts, precise input scenarios, expected facts, critical constraints, and
observable output boundaries. Every case uses synthetic data. It does not train
or tune a model.

Five cases refer to executable [native workflow fixtures](native-workflow-benchmark.md):
refinement draft, refinement turn, reference investigation, Knowledge draft,
and final report generation. Nine additional cases define independent
functional inputs and acceptance criteria; `planned_native_fixture` means a
native fixture/run is not yet established, **not** a measured pass. Check
individual run evidence before assigning a quality or latency figure. The
image fixture is a fixed synthetic rendering specification, not a supplied
PNG or a measured multimodal result.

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
checks and measure end-to-end latency and provider calls. Nested task
writer/verifier measurements and the [44 atomic operation cases](operation-benchmark.md)
are diagnostics; they are not headline feature quality measurements.

Use the 100-point rubric already pinned in the native workflow corpus:
groundedness 30, completeness 20, constraints 20, operation fit 15, clarity 10,
format 5. Native errors, blocked output, unsupported execution/approval or
timeouts remain visible. Record source revision, model, profile, case ID,
elapsed time and calls; distinguish unmeasured, failed and successful runs.
Never silently substitute atomic timings for feature timings.

Validate manifest integrity:

```sh
python3 tests/evals/test_feature_corpus.py
```
