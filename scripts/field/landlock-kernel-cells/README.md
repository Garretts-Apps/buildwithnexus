# Landlock old-kernel conformance cells

Landlock's filesystem rights arrived over several kernel ABIs, and bwn's
guarantees change below ABI 3 (truncation is seccomp's, not Landlock's) and
ABI 4 (no network limiting). The capability table in
`harness/src/capabilities.rs` says "Confirmed on 5.15 and 6.1"; this harness
is what confirms it. It boots two cloud images in QEMU and runs the Landlock
and `invariant_m2` / `invariant_m5` / `invariant_m8c` tests inside each:

- Ubuntu 22.04 — kernel 5.15, Landlock ABI 1
- Debian 12 — kernel 6.1, Landlock ABI 2
- Ubuntu 24.04 — kernel 6.8, Landlock ABI 4. After the root tests,
  `kit/userns-probe.sh` runs as an unprivileged user with AppArmor's
  user-namespace restriction at its default. It reports whether bwn's
  namespace backend, bubblewrap and a joined holder namespace work there.

CI runs each cell weekly, and on demand, in `.github/workflows/kernel-cells.yml`,
one job per cell, so an image that rotated upstream fails only its own cell.
It doesn't run per pull request: a TCG run is about 10 minutes per cell.
Once the images are cached a cell needs no network, except the 24.04 cell,
which installs bubblewrap with `apt`. Nested KVM makes a cell fast where
`/dev/kvm` is writable. CI runs the cells under TCG: with KVM on a hosted runner, the 22.04 and
24.04 guests began an orderly shutdown 15 to 20 seconds after boot, partway through the probe,
and neither the serial log nor QEMU's log said why. The same cells pass under TCG.

The Ubuntu images are pinned to dated builds. Debian's `latest` rotates: when
its digest changes, the bookworm cell fails and prints the new digest to
verify and record in `images.txt`.

## Run

```sh
scripts/field/landlock-kernel-cells/run.sh
```

`CELLS="noble"` (or `"jammy bookworm"`) runs only the named cells.

Needs `qemu-system-x86_64`, `genisoimage` (or `xorriso`), `cloud-localds`
(from `cloud-image-utils`), and the `x86_64-unknown-linux-musl` Rust target
(`rustup target add x86_64-unknown-linux-musl`). It builds a static test
binary, so the cells need no toolchain. Images are cached under `$WORK`
(default: a temp dir; set `WORK=...` to keep them). Each image is verified
against the sha256 in `images.txt`; if upstream has rotated the "release"
build, the run stops and prints the new digest to record.

A cell passes when its serial log shows every `test ... ok` and no
`panicked` in its root tests. The 24.04 cell's unprivileged probe is a
report, not a pass/fail check: there it is expected to show `FAILED` lines and
"unavailable", because AppArmor's default restriction blocks the namespaces. The run prints the `=== PROBE START/END` section per cell and
exits non-zero if either cell did not reach `PROBE END`.
