import json, os, subprocess, sys
p = json.load(sys.stdin)
if p.get("tool_name") != "check_work":
    sys.exit(0)
out = sys.argv[1]
os.makedirs(out, exist_ok=True)
n = len([f for f in os.listdir(out) if f.endswith(".json")])
env = dict(os.environ, GIT_INDEX_FILE=os.path.join(out, ".index"))
cwd = p.get("cwd") or "."
subprocess.run(["git", "read-tree", "HEAD"], cwd=cwd, env=env, check=True)
subprocess.run(["git", "add", "-A"], cwd=cwd, env=env, check=True)
d = subprocess.run(["git", "diff", "--cached", "--binary", "HEAD"], cwd=cwd, env=env,
                   capture_output=True, check=True).stdout
open(os.path.join(out, "%03d.diff" % n), "wb").write(d)
r = p.get("tool_response") or {}
json.dump({"is_error": bool(r.get("is_error")), "content": r.get("content", "")},
          open(os.path.join(out, "%03d.json" % n), "w"))
