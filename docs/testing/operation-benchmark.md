# Operation contract and local-model benchmark

The synthetic matrix covers every atomic LLM operation in the embedded default
catalog: native strict JSON-schema operations, generic JSON-object operations,
and streaming-text operations. It uses real AgentController request construction
and response parsing/validation (native schema, required fields, generic array
or string shape, and SSE completion/nonempty text). Synthetic positive and
malformed results run without a provider. These are atomic provider-interface
tests; they do not exercise complete native workflows, database persistence,
user approval, provenance, full report semantic validators, or every contextual
schema branch. Those boundaries remain covered by the corresponding native
operation tests; a schema pass is not a quality pass.

## Run

From a task worktree:

```sh
cargo test --manifest-path src-tauri/Cargo.toml --lib \
  every_operation_contract_constructs_and_rejects_invalid_response -- --nocapture
```

The live model test is ignored by default. Start a local Ollama instance and
download the intended model first; do not use a cloud-enabled model. Example:

```sh
BENCH_OLLAMA_URL=http://127.0.0.1:11435/v1 \
BENCH_OLLAMA_MODEL=gemma4:latest BENCH_REPEATS=1 \
cargo test --manifest-path src-tauri/Cargo.toml --lib \
  live_operation_contract_benchmark -- --ignored --nocapture --test-threads=1
```

- Set `BENCH_OPERATIONS` to comma-separated exact operation IDs to select a
  subset; omit for the complete matrix. `BENCH_REPEATS` accepts 1–10
  measurements per operation. `BENCH_TIMEOUT_SECS` bounds each call (default
  180 seconds, allowed range 10–600). Warm the model explicitly before
  steady-state measurements and record server version, model digest,
  accelerator, context length, and machine configuration separately.
- The live benchmark accepts only HTTP on 127.0.0.1, disallows redirects, and
  does not read application settings, user records, API keys, or a real Vault.
  All inputs, including its image, are synthetic.
- Each `OPBENCH` JSONL row gives operation, model, round, elapsed wall time,
  first content token time for streams, serialized request bytes, HTTP status,
  exact reported usage (null when absent), contract result/error category,
  and synthetic input/output for independent quality review. A final
  `OPBENCH_SUMMARY` counts successes and failures. Failures are retained rather
  than hiding later operations by aborting at the first failure.
- Compare like-for-like results under the same local server and model. Atomic
  operations unchanged by a profile have a shared baseline, not separate
  fabricated Fast and Default measurements. Whole-DAG timing and effects must
  be measured through the actual workflow entry point.
- Assess groundedness, completeness, adherence to user constraints, readability,
  and operation-specific checks independently of schema conformance; avoid
  passing an empty but valid array as evidence of useful output.

## Held-out evaluation corpus

`tests/fixtures/operation-evaluation/complex-v2-atomic.jsonl` pins 44
operation-specific synthetic inputs, response contracts, independent semantic
checks and graded rubric. Its manifest provides the exact baseline and SHA256.
`complex-v2` is the default live corpus; `BENCH_CORPUS=smoke-v1` selects the
smaller fixture. The finalizer case alone has input revision 1 (canonical
reference identities); all other cases remain revision 0. The export test
`export_operation_evaluation_corpus` emits reproducible `EVALCASE` rows.
These fixtures and measured results are evaluation-only, not training data.
The optional `BENCH_PROVIDER_KEY` environment variable supports an authorized
loopback API proxy; do not log or commit it. The model ID and backend must be
recorded separately from the fixture; changing the model is not a corpus change.

The current declarative architecture test also validates six native workflow
registrations and their DAG manifests, for 50 operation mappings in total.
It does not execute those six workflows; the separate native benchmark does.
`complex-v2-atomic-latest-1ca03d7.jsonl` records the new contract and prompt
fingerprints while keeping all 44 baseline inputs and rubrics identical.
Live rows preserve the atomic agent ID as `operation` for long-term matching
and additionally identify `logicalOperation`, `agent`, and `contractVersion`.
