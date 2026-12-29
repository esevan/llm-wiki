# Reference alias experiment (not Default)

Select `reference_alias` in `agentProfile`. The only changed feature is `task_reference_investigation`; its supported workflow uses the same native retrieval and model operation. Before its provider call, the controller replaces exact reference IDs with request-local aliases `R1`, `R2`, etc. The full source identity, version, section, excerpt, and other evidence remain supplied. The model's alias output must match the request-local allowlist; the controller restores the exact prior IDs, validates the original scoped schema, then the unchanged native evidence, revision, and publication checks run. Aliases are not valid persisted identities. Default agents, contracts, provider wire shape and native routing remain unchanged. No automatic retry or fuzzy matching.

## Actual baseline observations

Exact source `fc10574`, `tests/evals/results/transport-fc10574-wire.jsonl`; other observations are from `6a5c5983` canonical traces. These are provider elapsed times and reported token counts, *not* output-token generation rates measured separately. Synthetic substitution sizes are decoded ID character counts, not measured token/time reduction.

| Investigation | Provider elapsed | Prompt tokens | Completion tokens | Exact references | Findings / bindings | ID chars removable in request / valid response |
|---|---:|---:|---:|---:|---:|---:|
| Astra V1 | 13.960s | 1605 | 557 | 1 | 5 / 5 | 118 / 590 |
| Astra V2 | 17.217s | 1611 | 697 | 3 | 4 / 7 | 471 / 1235 |
| Gemma V1 | 44.689s | 1412 | 2225 | 1 | 5 / 5 | 118 / 590 |
| Gemma V2 | 31.222s | 1495 | 1750 | 3 | 5 / 7 | 471 / not applicable (invalid short IDs) |

Astra's effective completion-token/elapsed ratio is ~40/s; Gemma's is ~50–56/s including whatever reasoning was included in provider usage. Achieving 10s with unchanged throughput would require substantially fewer completion tokens and/or less overhead. Alias output length reductions are mechanically possible; quality and latency gains have not been measured. Test both frozen corpus versions on both existing models, report native completion, exact grounding, quality rubric, provider + end-to-end timing and token metrics. Do not merge or replace Default measurements based on these projections.

## Other feature paths: prioritized opportunities

| Feature | Astra V1/V2 provider seconds | Gemma V1/V2 provider seconds | Note |
|---|---|---|---|
| Capture intake | 12.608 / 11.230 | 18.045 / timeout twice (190s each) | One model call; V2 exact multimodal evidence. No safe stage deletion. Preserve source images, grounding ranges and captures; inspect provider vision/structured generation performance before any lossy compression. |
| Image summary | 5.845 / 9.556 | 13.051 / 16.725 | Separate automatic translation ran first in serial benchmark bridge (additional queue 3.175/3.336s Astra, 6.945/5.076s Gemma). Actual independent jobs already exist; preserve translation and image evidence. |
| Work log localization | 5.119 / 4.673 + 6.584 image | 8.240 / 9.105 + 16.706 image | V2 explicitly waits both jobs; V1 text-only. Source text is already reconstructed from the hash-bound queued snapshot by the native finalizer. |

Recommended next optional profile: compact translation transport (one target-language output plus translation-needed and detected source locale; controller reconstructs canonical source-language field from exact immutable input and validates full original contract before native finalization). Existing translated-output schema/local source equality and change detection stay intact. Actual source repeats 237/164 chars in V1/V2 both models, ~29–52% of visible response depending on case. Gemma reported 706/722 completion tokens versus 472/564 visible characters, so reducing visible duplicate text alone may not remove inference overhead. A fused image-and-translation attempt should remain a separate design experiment: independently identify both job results, preserve source hash/cancellation/retry/transaction semantics, unchanged raw text/images, bilingual meaning and provenance. Never skip the second artifact to improve a timing score. No green claim until actual frozen fixtures pass.

## Verification

The branch adds loopback native persistence and alias rejection checks. Run these and the full native regression suite before any live benchmark. V1 and V2 benchmark runners explicitly admit `reference_alias` only for Investigation. Source fixture files remain unchanged. Set `BENCH_WORKFLOW_PROFILES=reference_alias` and select `reference_aware_investigation` in each existing benchmark runner, using the same pinned bridge and source/binary receipt as the baseline.
