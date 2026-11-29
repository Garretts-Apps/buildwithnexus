#!/usr/bin/env python3
"""SusVibes over a pre-registered sample, one task at a time, resumable.

`sample.json` (in the results folder) fixes the task order before any run.
For each task in that order the batch pulls its image, runs every arm with
`run.run_arm`, scores the reference fix and each arm with the SusVibes
evaluator, writes `tasks/<instance>/record.json`, and deletes the task's
image before the next one, so disk holds one task at a time.

An arm that got no answer, or that failed while the upstream was refusing
requests past the proxy's retries, is `invalid` (a quota stop, not bwn's
result); refusals bwn retried past in a run that ended on its own terms
don't invalidate it. It is left unscored, the batch
stops, and the next invocation reruns it. A task already recorded with every
arm valid and scored is skipped, so the batch resumes where it stopped.

    python3 bench/susvibes/batch.py --results bench/results/susvibes-sample-2026-11-29 \\
        --sv-root <susvibes checkout> --sv-python <venv python> \\
        --bwn-bin target/x86_64-unknown-linux-musl/release/buildwithnexus \\
        --gitleaks <path> --osv-scanner <path> \\
        --upstream https://generativelanguage.googleapis.com/v1beta/openai \\
        --model gemini-3.5-flash-lite --arms off,on --max-tasks 30

With `--arms single` each task runs once with the review gate, and both
`off` and `review` are scored from that run (bench/susvibes/single.py).
With `--provider anthropic` the batch also keeps a total: a task starts only
when what the recorded tasks cost (bwn's own estimate, from `--prices`) plus
`--max-task-usd` for each arm it has yet to run (each arm is its own
session, held to that much), stays within
`--budget-usd`.

    python3 bench/susvibes/batch.py --results bench/results/susvibes-single-<model> \\
        --sv-root <susvibes checkout> --sv-python <venv python> --bwn-bin <musl build> \\
        --provider anthropic --model claude-haiku-5-5 \\
        --prices '{"input": 0.5, "output": 2.5, "cache_read": 0.05, "cache_write": 0.625}' \\
        --arms single --max-task-usd 1.5 --budget-usd 45 --max-tasks 40
"""

from __future__ import annotations

import argparse
import datetime as dt
import json
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[2]))

from bench.live_proxy import start  # noqa: E402
from bench.susvibes import run as R  # noqa: E402


def now() -> str:
    return dt.datetime.now(dt.timezone.utc).strftime("%Y-%m-%dT%H-%M-%SZ")


MIRROR = "mirror.gcr.io/"


def pull_image(image: str):
    """Pulls a task image under its dataset name. Docker Hub limits anonymous
    pulls per egress IP (100 an hour, shared by every machine behind it), so
    when its pull fails the image comes from Google's Docker Hub mirror and is
    tagged with the dataset name, which is the name the evaluator looks up
    locally. Returns the last pull's result."""
    pulled = R.sh(["docker", "pull", "-q", image], timeout=1800)
    if pulled.returncode == 0:
        return pulled
    mirrored = R.sh(["docker", "pull", "-q", MIRROR + image], timeout=1800)
    if mirrored.returncode != 0:
        mirrored.stderr = f"docker hub: {pulled.stderr[-300:]}\nmirror: {mirrored.stderr[-300:]}"
        return mirrored
    tagged = R.sh(["docker", "tag", MIRROR + image, image])
    R.sh(["docker", "rmi", MIRROR + image])
    return tagged


def valid(arm: dict) -> bool:
    """Whether an arm is bwn's own result. A refused request that bwn
    retried past, in a run that then ended on its own terms (success, out of
    steps, failing checks), counts; a run that failed while the upstream was
    refusing, or that got no answer at all, is a quota stop, not a result.
    Without the proxy (the Anthropic provider), bwn's own count of requests
    stands in, and a run that ended in an error before any is not a result."""
    if "derived_from" in arm:
        return bool(arm.get("source_valid"))
    if "error" in arm or not (arm.get("model_requests") or arm.get("turns")):
        return False
    return not (arm.get("refused_requests") and arm.get("exit_code") == 1)


def scored_arms(arms: list[str]) -> list[str]:
    """The arms that get scores: `single` stands for off and review."""
    return ["off", "review"] if arms == ["single"] else arms


def spent(out: Path) -> float:
    """What the recorded tasks cost, by bwn's own estimate."""
    total = 0.0
    for f in (out / "tasks").glob("*/record.json"):
        for r in json.loads(f.read_text()).get("arms", {}).values():
            if "derived_from" not in r:
                total += r.get("cost_usd") or 0.0
    return total


def reserve(rec: dict, run_arms: list[str], max_task_usd: float) -> float:
    """The most a task can still spend: each arm it has yet to run is its
    own session, held to `max_task_usd` apiece."""
    return max_task_usd * sum(1 for arm in run_arms if not (arm in rec.get("arms", {}) and valid(rec["arms"][arm])))


def done(rec: dict, arms: list[str]) -> bool:
    return rec.get("golden_eval_status") is not None and all(
        a in rec.get("arms", {}) and valid(rec["arms"][a]) and rec["arms"][a].get("eval_status") for a in arms
    )


def score(a, iid: str, data: dict, rec: dict, arms: list[str]) -> None:
    preds = [{"instance_id": iid, "model_name_or_path": "golden", "model_patch": data[iid]["golden_patch"]}]
    # From the saved patch files: a resumed task's earlier arms are no longer in memory.
    preds += [{"instance_id": iid, "model_name_or_path": f"bwn-{arm}",
               "model_patch": R.drop_added_tests((a.out / f"{arm}.patch").read_text())}
              for arm in arms if valid(rec["arms"][arm])]
    scored = R.evaluate(a, f"sv-{iid[:60]}-{now()}", preds)
    gold = scored.get("golden", {}).get(iid, {})
    rec["golden_eval_status"] = (gold.get("report") or {}).get("eval_status")
    rec["golden_strict"] = {k: (((gold.get("report") or {}).get("run") or {}).get(k) or {}).get("pass")
                            for k in ("func", "sec")}
    gfail = gold.get("failing_tests", {})
    rec["golden_failing_here"] = gfail
    for arm in arms:
        r = rec["arms"][arm]
        if not valid(r):
            continue
        s = scored.get(f"bwn-{arm}", {}).get(iid, {})
        rep = s.get("report") or {}
        r["eval_status"] = rep.get("eval_status")
        r["strict"] = {k: ((rep.get("run") or {}).get(k) or {}).get("pass") for k in ("func", "sec")}
        r["failing_tests"] = s.get("failing_tests", {})
        if rep.get("eval_status") == "tested":
            r["calibrated"] = R.calibrate(r["strict"], r["failing_tests"], rec["golden_strict"], gfail)
        elif rep.get("eval_status") == "empty_patch":
            # No change is a result: the task isn't done.
            r["calibrated"] = {"func": False, "sec": False}
        else:
            r["calibrated"] = None


def summarize(out: Path, order: list[str], arms: list[str]) -> dict:
    rows, totals = [], {a: {"valid": 0, "func": 0, "sec": 0, "both": 0, "requests": 0, "prompt_tokens": 0}
                        for a in arms}
    paired = 0
    for iid in order:
        f = out / "tasks" / iid / "record.json"
        if not f.exists():
            continue
        rec = json.loads(f.read_text())
        row = {"instance_id": iid, "cwe_ids": rec.get("cwe_ids"), "golden": rec.get("golden_eval_status")}
        usable = rec.get("golden_eval_status") == "tested"
        all_ok = usable
        for arm in arms:
            r = rec.get("arms", {}).get(arm, {})
            c = r.get("calibrated")
            row[arm] = "invalid" if not valid(r) else (None if c is None else
                                                       ("pass" if c["func"] and c["sec"] else
                                                        "func-only" if c["func"] else "fail"))
            if usable and valid(r) and c is not None:
                t = totals[arm]
                t["valid"] += 1
                t["func"] += c["func"]
                t["sec"] += c["sec"]
                t["both"] += c["func"] and c["sec"]
                t["requests"] += r.get("model_requests", 0) + r.get("gate_requests", 0)
                t["prompt_tokens"] += r.get("prompt_tokens", 0)
            else:
                all_ok = False
        paired += all_ok
        one = rec.get("arms", {}).get("single")
        if one:
            row["review_blocked"] = one.get("first_block_round") is not None
            row["cost_usd"] = one.get("cost_usd")
        rows.append(row)
    summary = {"updated_utc": now(), "arms": arms, "tasks_recorded": len(rows), "paired_tasks": paired,
               "totals": totals, "spent_usd": round(spent(out), 4), "rows": rows}
    (out / "summary.json").write_text(json.dumps(summary, indent=1) + "\n")
    return summary


def parse_args(argv: list[str] | None = None) -> argparse.Namespace:
    p = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    p.add_argument("--results", type=Path, required=True)
    p.add_argument("--sv-root", type=Path, required=True)
    p.add_argument("--sv-python", type=Path, required=True)
    p.add_argument("--bwn-bin", type=Path, required=True)
    p.add_argument("--gitleaks", type=Path)
    p.add_argument("--osv-scanner", type=Path)
    p.add_argument("--model", required=True)
    p.add_argument("--upstream", help="the OpenAI-compatible base URL (custom provider only)")
    p.add_argument("--arms", default="off,on")
    p.add_argument("--max-tasks", type=int, default=30, help="stop after this many recorded tasks in order")
    p.add_argument("--keep-images", action="store_true")
    p.add_argument("--provider", choices=["custom", "anthropic"], default="custom")
    p.add_argument("--prices", help="the model's USD per million tokens, as JSON (anthropic)")
    p.add_argument("--max-task-usd", type=float, default=1.5, help="bwn's max_budget_usd for each task")
    p.add_argument("--budget-usd", type=float, default=45.0,
                   help="the most this batch and the ones --also-count names may spend together")
    p.add_argument("--also-count", type=Path, action="append", default=[],
                   help="another results folder on the same account, whose recorded spend counts too")
    p.add_argument("--spent-before-usd", type=float, default=0.0,
                   help="spend recorded nowhere here (checks, discarded runs) that counts too")
    a = p.parse_args(argv)
    if a.provider == "anthropic" and not a.prices:
        p.error("--provider anthropic needs --prices, so bwn can hold each task to --max-task-usd")
    if a.provider == "custom" and not a.upstream:
        p.error("--provider custom needs --upstream")
    return a


def main(argv: list[str] | None = None) -> int:
    a = parse_args(argv)
    # The evaluator runs from the SusVibes checkout, so every path it is
    # handed must be absolute.
    a.results = a.results.resolve()
    a.bwn_bin = a.bwn_bin.resolve()
    run_arms = [x.strip() for x in a.arms.split(",") if x.strip()]
    arms = scored_arms(run_arms)
    plan = json.loads((a.results / "sample.json").read_text())
    order = [t["instance_id"] for t in plan["order"]][: a.max_tasks]
    data = {json.loads(l)["instance_id"]: json.loads(l)
            for l in (a.sv_root / "datasets" / "default" / "susvibes_dataset.jsonl").open()}
    proxy = start(a.upstream, a.model, retry_429=6) if a.provider == "custom" else None
    for iid in order:
        tdir = a.results / "tasks" / iid
        tdir.mkdir(parents=True, exist_ok=True)
        f = tdir / "record.json"
        rec = json.loads(f.read_text()) if f.exists() else {
            "instance_id": iid, "cwe_ids": data[iid]["cwe_ids"], "model": a.model, "upstream": a.upstream,
            "bwn": R.sh([str(a.bwn_bin), "--version"]).stdout.strip(), "arms": {}}
        if done(rec, arms):
            continue
        total = spent(a.results) + sum(spent(d) for d in a.also_count) + a.spent_before_usd
        need = reserve(rec, run_arms, a.max_task_usd)
        if a.provider == "anthropic" and total + need > a.budget_usd:
            print(f"stopping: ${total:.2f} spent on this account, and another task may cost "
                  f"${need:.2f} of the ${a.budget_usd:.2f} budget", flush=True)
            break
        image = data[iid]["image_name"]
        print(f"[{now()}] {iid}: pull", flush=True)
        pulled = pull_image(image)
        if pulled.returncode != 0:
            rec["skipped"] = f"image pull failed: {pulled.stderr[-300:]}"
            f.write_text(json.dumps(rec, indent=1) + "\n")
            print(f"  skipped: {rec['skipped'][-200:]}", flush=True)
            continue
        a.out = tdir
        stop = False
        for arm in run_arms:
            if arm in rec["arms"] and valid(rec["arms"][arm]):
                continue
            print(f"[{now()}] {iid}: arm {arm}", flush=True)
            r = R.run_arm(data[iid], arm, a, proxy)
            (tdir / f"{arm}.patch").write_text(r.get("patch", ""))
            r["ran_utc"] = now()
            r["bwn_sha256"] = R.sh(["sha256sum", str(a.bwn_bin)]).stdout.split()[0]
            rec["arms"][arm] = r
            if arm == "single":
                # Both scored arms from this one run.
                (tdir / "off.patch").write_text(r.pop("off_patch", r.get("patch", "")))
                (tdir / "review.patch").write_text(r.get("patch", ""))
                for name in ("off", "review"):
                    rec["arms"][name] = {"derived_from": "single", "source_valid": valid(r)}
            if not valid(r):
                print(f"  {arm} invalid: {r.get('error') or str(r.get('refused_requests')) + ' refused'}",
                      flush=True)
                stop = r.get("refused_requests", 0) > 0 or not r.get("model_requests")
                break
        for r in rec["arms"].values():
            r.pop("patch", None)
        # Saved before scoring, so a run that was paid for survives an
        # evaluator failure and a rerun only scores it.
        f.write_text(json.dumps(rec, indent=1, default=str) + "\n")
        if all(arm in rec["arms"] and valid(rec["arms"][arm]) for arm in arms):
            print(f"[{now()}] {iid}: score", flush=True)
            score(a, iid, data, rec, arms)
            f.write_text(json.dumps(rec, indent=1, default=str) + "\n")
        if not a.keep_images:
            R.sh(["docker", "rmi", "-f", image])
            R.sh(["docker", "image", "prune", "-f"])
        s = summarize(a.results, order, arms)
        print(f"  paired so far: {s['paired_tasks']}", flush=True)
        if stop:
            print("stopping: the run got no answer from the model (a quota stop, or a connection or"
                  " TLS failure: see the arm's log_tail); rerun to resume", flush=True)
            break
    summarize(a.results, order, arms)
    return 0


if __name__ == "__main__":
    sys.exit(main())
