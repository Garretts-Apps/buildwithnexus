#!/bin/sh
# Runs inside the cell, writing to the serial console. The kit ISO carries
# the static test binary (bwn-tests) and the bwn binary it execs under
# bubblewrap (BWN_TEST_CONFINE_EXE).
#
# Every write opens the serial port again. serial-getty starts on ttyS0 while
# this runs and hangs the line up, which makes a descriptor opened before
# that fail on every later write: the bookworm cell printed PROBE START and
# the lsm line, ran the tests unseen, and powered off without PROBE END.
TTY=/dev/ttyS0
say() { echo "$*" > "$TTY" 2>/dev/null || { sleep 1; echo "$*" > "$TTY"; }; }
show() { cat "$1" > "$TTY" 2>/dev/null || { sleep 1; cat "$1" > "$TTY"; }; }
say "=== PROBE START $(uname -r)"
say "lsm: $(cat /sys/kernel/security/lsm 2>/dev/null)"
K=$(dirname "$0")
cp "$K/bwn-tests" /root/bwn-tests
cp "$K/bwn" /root/buildwithnexus
chmod +x /root/bwn-tests /root/buildwithnexus
cd /root
for t in landlock:: invariant_m2 invariant_m5 invariant_m8c invariant_sec1 invariant_userns invariant_netns sandbox::tests::landlock; do
  say "--- $t"
  BWN_TEST_SANDBOX_BACKEND=landlock BWN_TEST_CONFINE_EXE=/root/buildwithnexus \
    ./bwn-tests --test-threads=1 --nocapture "$t" 2>&1 \
    | grep -E "^test |panicked|ABI|test result|truncated|ruleset" | head -60 > /root/out.txt
  show /root/out.txt
  # A named filter that matches no test is a lost test, not a pass.
  grep -q "test result: ok. 0 passed" /root/out.txt && say "EMPTY FILTER: $t"
done
. /etc/os-release
if [ "$VERSION_ID" = "24.04" ]; then
  sh "$K/userns-probe.sh" > /root/userns.txt 2>&1
  show /root/userns.txt
fi
say "=== PROBE END"
poweroff
