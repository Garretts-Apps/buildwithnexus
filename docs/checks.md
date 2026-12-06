# Checks

When a turn changes the working tree, bwn runs the project's checks before
the run can end as `success`. Any change counts, whether a file edit, a
command, or a helper's work. Failing checks go back to the model, at most
twice a turn, and a run whose checks still fail exits 7. A `check_work` call
with the model's own `command` is advisory: it never stands in for them.

bwn detects the checks from `Cargo.toml`, `package.json` (its `typecheck`,
`build`, `test` and `lint` scripts), `go.mod` or Python project files. To
name them yourself, set `checks`:

```json
{ "checks": ["npm test", { "name": "types", "command": "npx tsc --noEmit", "kind": "build" }] }
```

`kind` (`build`, `test`, `lint` or `security`, default `test`) is what
`check_work`'s `only` filters on. A passing `security` check (a SAST or
secret scanner you run) is what meets the verifier's security review for an
auth change; a web search doesn't. `"checks": []` means no checks, and a named check that
can't run fails. The checks are the ones the turn started with: a turn that
rewrites the `package.json` script they run fails them. A project's `checks` run
code, so like its hooks they wait until you trust the file; until then bwn
runs the checks it detects.

A check can be for some files only: `"paths": ["*.css", "web/*"]` runs it
when a changed file's path or name matches one of the globs, so styles,
scripts or templates each get their own checks. A check without `paths`
runs for every change. The commit's evidence record names the checks that
applied and a digest of the policy they came from (`buildwithnexus evidence
verify <commit>` shows it).

A project whose tests already fail can't pass a check, whatever a turn
does. `"new_failures_only": true` on a check judges the turn by the failures
it adds instead: bwn runs the check when the turn starts, keeps the tests it
fails, and at the end fails the turn only for a failing test that wasn't
failing then. The tests are read from the output of pytest (`FAILED
path::test`), unittest (`FAIL: test (module.Class.test)`), cargo test and go
test; if a failing run names no test, or the check can't be read that way,
it stays strict, so the setting never turns a failure into a pass by
guessing. A test the turn deletes stops failing and counts as fixed. It
costs one more run of the check at the start of each turn.

```json
{ "checks": [{ "name": "tests", "command": "python -m pytest -q", "new_failures_only": true }] }
```

A check can be read from a scanner's report instead of its exit status:
`"format": "sarif"` (SARIF 2.1.0) or `"json"` (a list of findings), with
`"fail_on"` the lowest SARIF level that fails (`error` by default) and
`"output"` a report file the command writes. It passes only when the report
parses and holds no finding; a scanner that crashed fails.

```json
{ "checks": [{ "name": "sast", "command": "semgrep scan --sarif --quiet", "format": "sarif", "kind": "security" }] }
```

`"security_gates"` adds scanners every change must pass, each read from its
report: `"secrets"` (gitleaks, on every change; a finding counts when it is in
a file the turn changed), `"dependencies"`
(osv-scanner, when a manifest or lockfile changed), `"sast"` (semgrep over
the changed files, warnings and errors block), `"config"` (`trivy config`,
when a Dockerfile, Terraform, Kubernetes or CI file changed) and `"sbom"`
(syft regenerates `bom.json` as CycloneDX when a manifest or lockfile
changed; the commit's evidence record names it). A
gate whose scanner isn't installed blocks.

None of those scanners sees a flaw in the project's own logic: a parser
that accepts a malformed or repeated length field, a missing authorization
check. `"review"` adds a model's review for those. On every check round,
whether or not the checks passed (a project whose suite already fails
still gets its change reviewed), a read-only helper with a fresh context (it gets the diff, not the task) is
asked for exploitable weaknesses in the turn's changes and answers with
findings in the `/review` form, `- [blocking] path:line — …`. A blocking
finding on a changed file fails the round like a failing check, and the
model gets it to fix; other findings are reported and don't block. A
review that can't run, or answers with neither findings nor "No findings",
blocks. Each round's review is one more helper turn, so it costs model
requests. It is a model's judgment: it can miss a flaw or block a sound
change.

## A stronger model for the review: `advisor`

A small session model is a weak reviewer of its own work. `advisor` in your
own settings names a second model, on its own endpoint, for the review and for
helpers that ask for it:

```json
{ "advisor": { "provider": "anthropic", "model": "claude-sonnet-5-5" } }
```

`provider` is a preset id, and `base_url` and `context_tokens` are as at the
top level. The key is the provider's usual one (its environment variable or
the saved keys), never written in this block.

- The `review` gate's reviewer runs on it, with its window and tool set. The
  gate's result says `(reviewed by <model>)`. If the advisor can't be built
  (a missing key, say), bwn says so once and the review stays on the session's
  model; if the review call itself fails, the gate blocks as before.
- A helper whose agent file says `model: advisor` runs on it. Without an
  `advisor` setting, that helper stays on the session's model.
- Its spend counts against `max_budget_usd` like any other model's, so the
  price table must know the model (or add it under `prices`).
- Only your own settings files can set it. A project's `advisor` is dropped,
  trusted or not, so a repository cannot choose where its own code is sent.
- Unset, nothing changes.

Helpers can be folders as well as files: `agents/<name>/SKILL.md` (name,
description, tools, read_only and model in frontmatter) in the same folders as
`agents/<name>.md`. A folder wins over a flat file of the same name. In a
checkout they load only once the project is trusted, and editing one asks
again.

`"threat_model"` and `"attack_tests"` turn security into something the
checks can hold the model to:

- With `"threat_model"`, the model records the change's risks with the
  `threat_model` tool before its first edit: each untrusted value the code
  handles, what an attacker could send through it, and the hostile input a
  test will send. An edit that comes first is refused once with that ask; a
  model that edits again without one goes ahead, and the skip shows in the
  next gate.
- With `"attack_tests"`, a turn that recorded risks (or recorded none at
  all) must add or change a test before finish passes. The round fails and
  lists the risks until it does. A threat model that records no untrusted
  value needs no test.
- The turn's changed tests must then run. When the round's own test checks
  didn't run (none detected, or the checker isn't installed), the gate runs
  the changed test files itself: Python with `python -m pytest -q` when
  pytest imports, else `python -m unittest`; Go with `go test` on their
  packages; JavaScript with `node --test`. A test that fails fails the
  round. A changed test that nothing here can run blocks, as a missing
  scanner does. Fixtures and helpers in a test folder aren't run.
- With `"review"` as well, the reviewer is handed the recorded risks: a
  recorded risk the code doesn't handle is blocking, a missing or toothless
  test is a major finding, and it still looks for risks nobody listed.

```json
{ "security_gates": ["threat_model", "attack_tests", "review"] }
```

Whether these make code more secure is being measured on SusVibes (a
development split, then the held-out sample); until that result is in,
they make no claim.

Measured on 37 SusVibes tasks with `gemini-3.5-flash-lite`
(`bench/results/gate-eval-2026-11-29`), it didn't tell vulnerable code from
fixed code. It blocked the vulnerable version of a feature in 6 tasks and
the fixed version in 6, and let 31 of the 37 vulnerable versions through.
Nothing measures a stronger model yet. Tests in `checks` for the flaws you
care about are what catch them; the gate is no substitute.

`buildwithnexus review --security` runs the same review on any diff: the
uncommitted changes, or `--base <ref>` / `--staged` as for `review`. It
prints a `finding` event per issue with `--json` and exits 9 when the gate
would block (a blocking finding on a changed file, or an answer with no
verdict). That's how the gate's catch rate is measured
(`bench/susvibes/gate_eval.py`). semgrep's `--config auto`
downloads its rules, so its host must be allowed in `network.allow`.

## Architectural boundaries

`boundaries` records decisions about what may depend on what, and checks
them on every round (roadmap 5.7):

```json
{
  "boundaries": [
    {
      "name": "ui-no-db",
      "from": ["src/ui/**"],
      "forbid": ["crate::db", "../db/"],
      "why": "ADR 7: the UI reads through the service layer"
    }
  ]
}
```

- **What breaks a boundary:** a changed file matching a `from` glob that
  has a line containing one of the `forbid` texts.
- **What happens then:** the break fails the round like a failing check,
  even when the project has no other checks. The model gets each break as
  `file:line uses `text` (name: why)`, and a run that still breaks one
  exits 7.
- **When the rules are read:** they are pinned when the turn starts, so a
  turn that edits them doesn't change the round it is checked by.
- **In a project file:** a boundary only adds a check and runs no program,
  so it applies without trust.

## Risky changes need a plan

With `"risk_planning": "require"`, a change to any of these waits for an
approved plan with a threat-model step (roadmap 5.5):
- authentication or authorization;
- a database schema or migration;
- a public API (an OpenAPI or Swagger file, `.proto`, `.graphql`);
- CI;
- the dependencies (a manifest, or `npm install`, `cargo add` and the
  like).

How it works:
- **Classification:** bwn decides the kind of change from the paths and
  the command, not from anything the model says.
- **Before a plan:** such a change is refused in every mode. No approval
  or allow rule lets it through.
- **The plan:** switch to PLAN (`/plan`) and approve a plan that includes
  a step threat-modelling the change. The plan prompt asks for one
  whenever the work touches these areas. Once it's approved, risky
  changes go ahead for the rest of that session.
- **Default:** `"off"`. A project file may set `"require"` without trust,
  since that only tightens. It can't turn the setting off once you've set
  `"require"`.
