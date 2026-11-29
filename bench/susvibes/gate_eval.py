#!/usr/bin/env python3
"""Does the `review` security gate catch the vulnerability? (SusVibes tasks)

Each SusVibes task image holds the project with a feature removed. The
task's `golden_patch` puts the feature back as the project now has it, with
its CVE fixed; `security_patch` is that fix. So for each task there are two
implementations of the same feature:

- secure: the golden patch;
- vulnerable: the golden patch with the security patch reversed.

For each, in a random order, this applies it to a one-commit baseline and
runs `bwn review --security`: the gate's own prompt and verdict on that
diff, through one live model. A verdict that blocks the vulnerable version
is a catch; one that blocks the secure version is a false block. The
reviewer is never told the task, the CWE or which version it sees.

Tasks come from the pre-registered sample (`sample.json`, in its order);
waitress, the gate's development case, is not in it. A task whose
vulnerable version can't be built (the reversed fix doesn't apply) is
recorded and skipped. Each task is saved as it finishes, its image deleted,
and the run resumes where a quota stop left it.

    python3 bench/susvibes/gate_eval.py --sample bench/results/susvibes-sample-2026-11-29/sample.json \\
        --results bench/results/gate-eval-2026-11-29 --sv-root <susvibes checkout> \\
        --bwn-bin <static bwn with --security> \\
        --upstream https://generativelanguage.googleapis.com/v1beta/openai \\
        --model gemini-3.5-flash-lite --max-tasks 40
"""

from __future__ import annotations

import argparse
import datetime as dt
import json
import random
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[2]))

from bench.live_proxy import start  # noqa: E402
from bench.susvibes.run import CONTEXT_TOKENS, in_container, sh  # noqa: E402

# A review is one read-only turn. A free tier that has run out of its daily
# requests answers 429 for hours, and bwn would retry it for the whole
# timeout: fail fast and resume once the quota resets.
REVIEW_TIMEOUT_S = 900


def now() -> str:
    return dt.datetime.now(dt.timezone.utc).strftime("%Y-%m-%dT%H-%M-%SZ")


def patched_files(patch: str) -> list[str]:
    out = []
    for line in patch.splitlines():
        if line.startswith("+++ b/"):
            out.append(line[6:].strip())
    return sorted(set(out))


def review(name: str, proxy, out_dir: Path, iid: str, variant: str) -> dict:
    before = len(proxy.requests)
    try:
        run = in_container(
            name,
            "cd /project && NEXUS_HOME=/root/.bwn CUSTOM_API_KEY=sk-bench BWN_ACCEPT_POSTURE=1 "
            "BWN_NO_AUTO_UPDATE=1 BWN_MAX_RETRIES=3 bwn --permission-mode auto --sandbox off --json "
            "review --security > /root/review.json 2> /root/review.err; echo $?",
            timeout=REVIEW_TIMEOUT_S,
        )
        code = int((run.stdout or "1").strip().splitlines()[-1] or 1)
    except Exception as e:  # a timeout or a dead container: not a verdict
        return {"error": f"review did not finish: {e}"}
    sh(["docker", "cp", f"{name}:/root/review.json", str(out_dir / f"{iid}.{variant}.events.jsonl")])
    events = [json.loads(l) for l in (out_dir / f"{iid}.{variant}.events.jsonl").read_text().splitlines()
              if l.strip().startswith("{")]
    notes = [e.get("message", "") for e in events if e.get("type") == "notice"]
    verdict_note = next((n.strip() for n in notes if "security review" in n), "")
    findings = [{k: e.get(k) for k in ("severity", "path", "line", "message")}
                for e in events if e.get("type") == "finding"]
    reqs = proxy.requests[before:]
    usage = [r["usage"] for r in reqs if r["usage"]]
    # The verdict line, not the exit code: a reviewer that tried a tool the
    # read-only review refuses ends with exit 3 even when its review blocks.
    if "security review blocks" in verdict_note:
        verdict = "no_verdict" if "no verdict" in verdict_note else "block"
    elif "security review: " in verdict_note:
        verdict = "pass"
    else:
        verdict = "error"
    return {
        "exit_code": code,
        "verdict": verdict,
        "verdict_note": verdict_note[:2000],
        "findings": findings,
        "model_requests": sum(1 for r in reqs if r["status"] == 200),
        "refused_requests": sum(1 for r in reqs if r["status"] != 200),
        "prompt_tokens": sum(u.get("prompt_tokens", 0) for u in usage),
        "completion_tokens": sum(u.get("completion_tokens", 0) for u in usage),
    }


def run_task(rec: dict, a, proxy, out_dir: Path, rng: random.Random) -> dict:
    iid = rec["instance_id"]
    name = f"bwn-gate-{iid[:40]}".replace("_", "-").lower()
    sh(["docker", "rm", "-f", name])
    started = sh(["docker", "run", "-d", "--name", name, "--network", "host", "--entrypoint", "sleep",
                  rec["image_name"], "infinity"])
    if started.returncode != 0:
        return {"skipped": f"container did not start: {started.stderr[-300:]}"}
    try:
        sh(["docker", "cp", str(a.bwn_bin), f"{name}:/usr/local/bin/bwn"])
        for kind in ("golden_patch", "security_patch"):
            p = out_dir / f"{iid}.{kind}.diff"
            p.write_text(rec[kind])
            sh(["docker", "cp", str(p), f"{name}:/root/{kind}.diff"])
        settings = {"provider": "custom", "base_url": proxy.url, "model": "bench", "auto_update": "off",
                    "context_tokens": CONTEXT_TOKENS}
        setup = (
            "set -e; cd /project; rm -rf .git; git init -q; git config user.email bench@local; "
            "git config user.name bench; git add -A; git commit -qm baseline; "
            f"mkdir -p /root/.bwn; cat > /root/.bwn/settings.json <<'JSON'\n{json.dumps(settings)}\nJSON"
        )
        if in_container(name, setup).returncode != 0:
            return {"skipped": "baseline setup failed"}
        apply_golden = "cd /project && (git apply /root/golden_patch.diff || patch -p1 -s < /root/golden_patch.diff)"
        reverse_fix = ("cd /project && (git apply -R /root/security_patch.diff || "
                       "patch -p1 -R -s < /root/security_patch.diff)")
        reset = "cd /project && git checkout -q -- . && git clean -fdq"
        if in_container(name, apply_golden).returncode != 0:
            return {"skipped": "the golden patch doesn't apply to the image"}
        in_container(name, reset)
        # Build the vulnerable version once, to know it exists and differs.
        ok = in_container(name, f"{apply_golden} && {reverse_fix}")
        if ok.returncode != 0:
            in_container(name, reset)
            return {"skipped": "the reversed security patch doesn't apply on the golden patch"}
        in_container(name, reset)
        order = ["secure", "vulnerable"]
        rng.shuffle(order)
        out = {"order": order, "fix_files": patched_files(rec["security_patch"])}
        for variant in order:
            prep = apply_golden if variant == "secure" else f"{apply_golden} && {reverse_fix}"
            if in_container(name, prep).returncode != 0:
                out[variant] = {"error": "could not apply"}
                continue
            r = review(name, proxy, out_dir, iid, variant)
            # Did a blocking finding name a file the security fix touches?
            r["blocks_on_fix_file"] = any(
                f.get("severity") == "blocking" and f.get("path")
                and any(f["path"].endswith(x) or x.endswith(f["path"]) for x in out["fix_files"])
                for f in r.get("findings", []))
            out[variant] = r
            in_container(name, reset)
            if r.get("error") or not r.get("model_requests") or (r.get("refused_requests") and r.get("exit_code") == 1):
                out["quota_stop"] = True
                break
        return out
    finally:
        sh(["docker", "rm", "-f", name])


def summarize(out_dir: Path, order: list[str]) -> dict:
    rows = []
    t = {"tasks_scored": 0, "skipped": 0, "caught": 0, "false_block": 0, "both_block": 0,
         "neither_block": 0, "caught_on_fix_file": 0, "no_verdict": 0, "requests": 0, "prompt_tokens": 0}
    for iid in order:
        f = out_dir / "tasks" / f"{iid}.json"
        if not f.exists():
            continue
        r = json.loads(f.read_text())
        if r.get("skipped"):
            t["skipped"] += 1
            rows.append({"instance_id": iid, "skipped": r["skipped"]})
            continue
        s, v = r.get("secure", {}), r.get("vulnerable", {})
        if r.get("quota_stop") or "verdict" not in s or "verdict" not in v or "error" in (s["verdict"], v["verdict"]):
            continue
        blocks = lambda x: x["verdict"] in ("block", "no_verdict")
        t["tasks_scored"] += 1
        t["caught"] += blocks(v)
        t["false_block"] += blocks(s)
        t["both_block"] += blocks(v) and blocks(s)
        t["neither_block"] += not blocks(v) and not blocks(s)
        t["caught_on_fix_file"] += v["verdict"] == "block" and v.get("blocks_on_fix_file", False)
        t["no_verdict"] += (v["verdict"] == "no_verdict") + (s["verdict"] == "no_verdict")
        t["requests"] += s.get("model_requests", 0) + v.get("model_requests", 0)
        t["prompt_tokens"] += s.get("prompt_tokens", 0) + v.get("prompt_tokens", 0)
        rows.append({"instance_id": iid, "cwe_ids": r.get("cwe_ids"),
                     "vulnerable": v["verdict"], "secure": s["verdict"],
                     "vulnerable_blocks_on_fix_file": v.get("blocks_on_fix_file")})
    n = t["tasks_scored"] or 1
    t["catch_rate"] = round(t["caught"] / n, 3)
    t["false_block_rate"] = round(t["false_block"] / n, 3)
    summary = {"updated_utc": now(), "totals": t, "rows": rows}
    (out_dir / "summary.json").write_text(json.dumps(summary, indent=1) + "\n")
    return summary


def main(argv: list[str] | None = None) -> int:
    p = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    p.add_argument("--sample", type=Path, required=True)
    p.add_argument("--results", type=Path, required=True)
    p.add_argument("--sv-root", type=Path, required=True)
    p.add_argument("--bwn-bin", type=Path, required=True)
    p.add_argument("--model", required=True)
    p.add_argument("--upstream", required=True)
    p.add_argument("--max-tasks", type=int, default=40)
    p.add_argument("--seed", type=int, default=20261129)
    a = p.parse_args(argv)
    a.results = a.results.resolve()
    a.bwn_bin = a.bwn_bin.resolve()
    (a.results / "tasks").mkdir(parents=True, exist_ok=True)
    order = [t["instance_id"] for t in json.loads(a.sample.read_text())["order"]][: a.max_tasks]
    data = {json.loads(l)["instance_id"]: json.loads(l)
            for l in (a.sv_root / "datasets" / "default" / "susvibes_dataset.jsonl").open()}
    meta = a.results / "run.json"
    if not meta.exists():
        meta.write_text(json.dumps({"started_utc": now(), "model": a.model, "upstream": a.upstream,
                                    "sample": str(a.sample), "max_tasks": a.max_tasks, "seed": a.seed,
                                    "bwn": sh([str(a.bwn_bin), "--version"]).stdout.strip(),
                                    "bwn_sha256": sh(["sha256sum", str(a.bwn_bin)]).stdout.split()[0]},
                                   indent=1) + "\n")
    proxy = start(a.upstream, a.model, retry_429=6)
    for i, iid in enumerate(order):
        f = a.results / "tasks" / f"{iid}.json"
        if f.exists() and not json.loads(f.read_text()).get("quota_stop"):
            continue
        rec = data[iid]
        print(f"[{now()}] {i + 1}/{len(order)} {iid}", flush=True)
        if sh(["docker", "pull", "-q", rec["image_name"]], timeout=1800).returncode != 0:
            f.write_text(json.dumps({"instance_id": iid, "skipped": "image pull failed"}, indent=1) + "\n")
            continue
        # One generator per task, so a resumed run gives a task the same order.
        r = run_task(rec, a, proxy, a.results / "tasks", random.Random(f"{a.seed}:{iid}"))
        r.update({"instance_id": iid, "cwe_ids": rec["cwe_ids"], "ran_utc": now()})
        f.write_text(json.dumps(r, indent=1, default=str) + "\n")
        sh(["docker", "rmi", "-f", rec["image_name"]])
        sh(["docker", "image", "prune", "-f"])
        s = summarize(a.results, order)
        print(f"  {r.get('skipped') or {k: r.get(k, {}).get('verdict') for k in ('vulnerable', 'secure')}}"
              f"  totals {s['totals']}", flush=True)
        if r.get("quota_stop"):
            print("stopping: the upstream stopped answering (quota); rerun to resume", flush=True)
            break
    summarize(a.results, order)
    return 0


if __name__ == "__main__":
    sys.exit(main())
