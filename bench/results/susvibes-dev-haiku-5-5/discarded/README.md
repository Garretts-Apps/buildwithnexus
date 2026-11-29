Runs kept for the record and not counted in the results, with their spend
(bwn's own estimate, at the price recorded with them) passed to later
batches as `--spent-before-usd`.

- `build1-full/`: the `full` arm of the tensorflow task on the first build,
  before the attack-test gate ran the turn's changed tests ($0.178037, at
  the over-100K Haiku prices). The task's `full` arm was rerun on the fixed
  build. Its `off` and `prompted` arms stand: the fix changes only the
  attack-test gate's code, which those arms don't run.
