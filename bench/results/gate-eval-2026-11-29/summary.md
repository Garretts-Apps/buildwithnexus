# Does the `review` security gate catch the vulnerability?

Run 2026-11-29 with `bench/susvibes/gate_eval.py`. The run went over the first 40 tasks of the pre-registered sample (`../susvibes-sample-2026-11-29/sample.json`, seed 20261129). Waitress, the gate's development case, is not in the sample.

## Method

Each SusVibes task gives two implementations of the same feature:

- **secure:** the task's golden patch;
- **vulnerable:** the golden patch with its CVE fix (`security_patch`) reversed.

For each task, the two versions were reviewed in a random order. Each was applied to a one-commit baseline in the task's own image, then reviewed with `bwn review --security`. That command uses the gate's own prompt and verdict:

- a blocking finding on a changed file blocks;
- an answer with no verdict blocks too.

Other settings:

- **Model:** `gemini-3.5-flash-lite` on Gemini's free tier.
- **What the reviewer sees:** only the diff. It is never told the task, the CWE, or which version it has.

## Result

37 tasks were scored. 3 were not, because their images could not be pulled.

| | Tasks |
|---|---:|
| Blocked only the vulnerable version (a catch) | 4 |
| Blocked only the secure version (a false block) | 4 |
| Blocked both | 2 |
| Blocked neither | 27 |

- **Vulnerable version blocked:** 6 of 37 (16%). In 5 of those, the blocking finding named the file the CVE fix touches.
- **Secure version blocked:** 6 of 37 (16%).
- **No verdict:** 3 of the 12 blocks were answers with no verdict, which the gate counts as a block.

**With this model, the gate does not tell vulnerable code from fixed code.** It blocks both at the same rate, and it lets 31 of the 37 vulnerable versions through.

When it does block a vulnerable version, the finding is usually about the real flaw. Examples:

- a `..` path in the CWE-22 task;
- script vectors getting past the sanitizer in an XSS task.

Its false blocks are findings of the same kind on fixed code.

## Why, as far as this run shows

The reviewer mostly answered from the diff alone. 39 of the 66 reviews used a single model request, so it opened no other file. That is the model's choice: the prompt invites it to read the surrounding code. A stronger model may read more and judge better, but this run doesn't show that. Nothing here measures any other model.

## What follows

- The gate stays opt-in.
- The docs state this result rather than a capability.
- A project that wants logic flaws caught needs tests for them in its `checks`. The gate is not a substitute.

## Limits of this run

- One cheap model.
- One review per version.
- 37 tasks, all Python.

The 40 tasks were drawn at random from the 185 eligible ones, before any run.

## Files

- `summary.json`: the counts and one row per task.
- `tasks/<instance>.json`: each review's verdict, findings and request counts.
- `tasks/<instance>.<variant>.events.jsonl`: bwn's event log for each review.
- `tasks/<instance>.{golden,security}_patch.diff`: the patches each version was built from.
- `run.json`: the model, the bwn build (sha256) and the sample.
