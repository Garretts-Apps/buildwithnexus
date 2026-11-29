# Runs that were paid for but never scored

`jupyterhub__oauthenticator_5246b09675501b09fb6ed64022099b7644812f60-run1`: the
pilot's first run that reached the model (2026-11-29, 9:52 AM MST). bwn cost
$0.28 over 15 turns and ended `check_work_failed` after two check rounds, so the
review gate never ran (off and review patches are the same). The SusVibes
evaluator then failed on a missing Python module (`yaml`) in the scoring venv,
and the batch, which saved a task's record only after scoring, lost the record.
The batch now saves the record before it scores. This run is kept here for the
record; the task was run again and that run is the one scored in `tasks/`.

Not counted in the batch's own spent total: this run ($0.28) and the one-request
API check before the pilot ($0.036).
