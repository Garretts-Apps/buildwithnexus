Runs kept for the record and not counted in the results, with their spend
(bwn's own estimate, at the price recorded with them) passed to later
batches as `--spent-before-usd`.

- `build1-full/`: the `full` arm of the tensorflow task on the first build,
  before the attack-test gate ran the turn's changed tests ($0.178037, at
  the over-100K Haiku prices). The task's `full` arm was rerun on the fixed
  build. Its `off` and `prompted` arms stand: the fix changes only the
  attack-test gate's code, which those arms don't run.
- `before-allow-rule/`: tensorflow (off and prompted on build 1, full on
  build 2) and starlette (all three arms on build 2), $0.418479 in all.
  Five of their seven runs ended `approval_blocked`: headless auto mode
  asked before a command, with no one to answer. The round was restarted
  with `"permissions": {"allow": ["run_command"]}` in every arm's settings
  and the review gate running on every check round, all arms on one build.
