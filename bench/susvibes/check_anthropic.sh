#!/usr/bin/env bash
# One tiny paid request through bwn's Anthropic provider, before a batch.
# Expects success and a cost_usd in the result event; a 400 is a bwn bug.
#   bench/susvibes/check_anthropic.sh <bwn binary> [model]
# The key comes from ANTHROPIC_API_KEY, or SUSVIBES_ANTHROPIC_KEY when that
# is unset (see run.anthropic_key_env); it is never printed.
set -euo pipefail
bin=$(realpath "$1"); model=${2:-claude-sonnet-5-5}
export ANTHROPIC_API_KEY=${ANTHROPIC_API_KEY:-${SUSVIBES_ANTHROPIC_KEY:-}}
[ -n "$ANTHROPIC_API_KEY" ] || { echo "neither ANTHROPIC_API_KEY nor SUSVIBES_ANTHROPIC_KEY is set" >&2; exit 2; }
d=$(mktemp -d); trap 'rm -rf "$d"' EXIT
mkdir -p "$d/home" "$d/work"; git -C "$d/work" init -q
cat > "$d/home/settings.json" <<JSON
{"provider":"anthropic","model":"$model","max_budget_usd":0.05,
 "prices":{"$model":{"input":2,"output":10,"cache_read":0.1,"cache_write":2.5}}}
JSON
cd "$d/work"
NEXUS_HOME="$d/home" BWN_ACCEPT_POSTURE=1 BWN_NO_AUTO_UPDATE=1 "$bin" --json run "say hi" > "$d/out" 2> "$d/err" || true
tail -n 5 "$d/err" >&2
grep '"cost_usd"' "$d/out" | tail -n 1 || { echo "no cost_usd in the result" >&2; tail -c 1500 "$d/out"; exit 1; }
