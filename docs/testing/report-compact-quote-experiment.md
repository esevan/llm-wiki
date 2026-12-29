# Compact quotation report experiment

Use the unchanged frozen report-generation V1/V2 cases with the opt-in
`latency_compact_report` profile and the existing benchmark bridge. Compare
with `latency_batch` and corrected Default reports measured on the same
source-collection cohort. The actual pipeline restores every selected
quotation, source ID, task and locator before applying the existing native
report candidate checks. Preserve meaningful report prose and critical action
restrictions; a lower output-token count is not success if quality degrades.
Record exact commit, binary hash, chosen workflow/fallback, stage timing,
input/output tokens and both raw and adjusted Astra quality scores. No live
result is claimed yet.
