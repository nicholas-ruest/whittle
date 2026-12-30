# Preregistration (written before the benchmark was run)

**Question.** Does syntax-aware, diagnostic-anchored search produce smaller
reproducers than line-based delta debugging on programs it was not tuned on?

**Arms.** `Lines` (baseline), `Syntax` (no dependency ordering), `Anchored`.
Each arm and case gets a fresh compiler oracle, cache and working directory.

**Data.** Generated single-file programs. The development split uses four error
templates (E0308, E0425, E0599, E0382). The held-out split uses six different
templates (E0502, E0499, E0277, E0384, E0061, E0505), four sizes each, 24 cases.
Held-out results are not used to change the algorithm.

**Primary threshold.** Median held-out final size of `Anchored` is at least 25%
smaller than `Lines`, and every arm output preserves the strict signature.

**Ablation threshold.** `Anchored` uses at least 10% fewer total compilations
than `Syntax`. Failing this means dependency ordering is not shown to help.

**Non-claims.** Synthetic programs do not represent real compiler bug reports.
No comparison with C-Reduce, Perses, treereduce or cargo-minimize was run.

**Amendment (after the development split, before held-out).** Demo outputs
showed reductions adding new errors. The signature now refuses any error absent
from the original, for every arm. Thresholds are unchanged.

## Experiment 2: nomination gate (written before any run of its data)

**Method.** Adaptation of trace-guided pruning (arXiv 2612.45127, submitted
2026-12-28) from microservice logs to compiler diagnostics: diagnostic spans and
quoted names nominate items; they and their dependency neighbours are kept and
the rest are deleted in one compile before delta debugging. It is not a
replication of that paper.

**Baseline.** `Anchored` (the best arm of experiment 1).
**Data.** `corpus::connected()`: six error codes used in neither earlier split,
four sizes, 24 cases, with filler that forms reference chains.
**Threshold.** Median compilations at least 20% fewer with median final size no
larger. Run once; the method is not tuned afterwards on these cases.
