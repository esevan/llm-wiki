# Experimental optimized feature matrix

The `optimized` profile changes six of the thirteen public feature bindings; the other seven use Default. All thirteen are explicit in `agents.conf`. The compiled native source checks, approval boundaries and persistence rules are unchanged from the integrated experiment.

- Report: compact exact quote catalog and writer-grounded report (one call on both measured fixtures). Separate historical native source correction preserved non-goals; explicit prospective no-order/no-pay language survived in the new measured outputs.
- Knowledge revision: bounded compact patch, strict base and evidence checks; transport errors do not request a second queued call. Review remains mandatory.
- Investigation: exact request-local aliases, canonical identity restored before native validation.
- Knowledge draft: choose the previously measured compact metadata path, not the slower article-block experiment. Both preserved valid outputs and no automatic publish; compact was faster on both V1 and V2. This is one feature-wide binding, not per-case selection.
- Refinement turn: fused reply and preview with exact context/native guard; its measured implementation requires the guarded fast preview route. Standalone fast preview was not consistently faster than Default; the complete cohort measures that tradeoff explicitly, not as an inferred improvement.
- The remaining public feature slots keep their Default workflow.

This is a **candidate**, not a measured composite or production default. A single exact-source full V1+V2 matrix with independently scored outputs is required before claiming quality retention or latency improvement. The 10-second end-to-end target is not yet demonstrated across all cases.

`run_optimized_feature_matrix.py` runs all 26 frozen feature cases serially, requiring an exact clean tracked checkout and pinned compiled binary SHA-256. The bridge writes raw synthetic input/output, per-call HTTP time/status/tokens and source/model provenance. Native terminal failures remain reported; harness failures are separately recorded. Existing V1/V2 corpus files and benchmark timing boundaries are unchanged. A 30-second isolation guard follows an upstream transport error. No automatic benchmark retries or changed provider concurrency.

After compilation and scoped regression tests, from the candidate checkout:

```sh
# BENCH_PROVIDER_KEY is loaded securely into the current process, not logged.
python3 scripts/run_optimized_feature_matrix.py \
  --source-ref <exact-tested-source> --binary <pinned-native-feature-test> \
  --binary-sha256 <verified-executable-hash> \
  --provider http://127.0.0.1:8317/v1 --model gpt-6.3-astra \
  --profile optimized --output <new-result-directory>
```

Evaluate both corpora separately and together with the frozen rubric, reporting raw and adjusted score, critical checks, native success, end-to-end elapsed time, provider calls and tokens. Repeated measurements and any concurrency experiment are separate cohorts. Never infer quality from schema success, average away critical failures, or substitute historical candidate scores for this composite.
