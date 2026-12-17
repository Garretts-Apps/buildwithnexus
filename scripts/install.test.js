'use strict';

const assert = require('node:assert/strict');
const { spawnSync } = require('node:child_process');
const crypto = require('node:crypto');
const fs = require('node:fs');
const os = require('node:os');
const path = require('node:path');
const test = require('node:test');
const { formula } = require('./update-install-manifests.js');
const native = require('./native-handoff.js');

const WIN = process.platform === 'win32';
const installSh = path.join(__dirname, 'install.sh');

function sha(file) {
  return crypto.createHash('sha256').update(fs.readFileSync(file)).digest('hex');
}

function tmp(tag) {
  return fs.mkdtempSync(path.join(os.tmpdir(), 'bwn-' + tag + '-'));
}

function toolPath(dir) {
  const bin = path.join(dir, 'tools');
  fs.mkdirSync(bin, { recursive: true });
  for (const name of ['sh', 'sha256sum', 'shasum', 'awk', 'mktemp', 'uname', 'cp', 'mkdir', 'chmod', 'ln', 'rm', 'cat', 'tr']) {
    if (fs.existsSync(path.join(bin, name))) continue;
    const found = ['/usr/bin', '/bin'].map((dir) => path.join(dir, name)).find((p) => fs.existsSync(p));
    if (found) fs.symlinkSync(found, path.join(bin, name));
  }
  return bin;
}

function posixEnv(dir, extra) {
  return Object.assign({
    PATH: toolPath(dir),
    HOME: dir,
    TMPDIR: dir,
    GH_LOG: path.join(dir, 'gh.log'),
  }, extra);
}

function writeGh(dir, mode) {
  const bin = path.join(dir, 'fake-bin');
  fs.mkdirSync(bin, { recursive: true });
  const gh = path.join(bin, 'gh');
  fs.writeFileSync(gh, `#!/bin/sh
printf '%s\\n' "$*" >> "$GH_LOG"
mode="$GH_MODE"
if [ "$mode" = unauth ]; then
  if [ "$1" = auth ] && [ "$2" = status ]; then
    echo "You are not logged into any GitHub hosts." >&2
    exit 1
  fi
  echo "unexpected: $*" >&2
  exit 99
fi
if [ "$mode" = old ]; then
  if [ "$1" = auth ] && [ "$2" = status ]; then exit 0; fi
  echo 'unknown command "attestation" for "gh"' >&2
  exit 1
fi
if [ "$mode" = offline ]; then
  if [ "$1" = auth ] && [ "$2" = status ]; then exit 0; fi
  if [ "$1" = attestation ] && [ "$3" = --help ]; then exit 0; fi
  echo "error creating Sigstore verifier: no valid Sigstore verifiers" >&2
  exit 1
fi
if [ "$mode" = reject ]; then
  if [ "$1" = auth ] && [ "$2" = status ]; then exit 0; fi
  if [ "$1" = attestation ] && [ "$3" = --help ]; then exit 0; fi
  echo "Error: HTTP 404: Not Found (https://api.github.com/repos/Garretts-Apps/buildwithnexus/attestations/sha256:dead)" >&2
  exit 1
fi
echo "unset GH_MODE: $*" >&2
exit 99
`);
  fs.chmodSync(gh, 0o755);
  return bin;
}

function installStub(dir) {
  const stub = path.join(dir, 'stub');
  fs.writeFileSync(stub, '#!/bin/sh\necho buildwithnexus test-stub\n');
  fs.chmodSync(stub, 0o755);
  return stub;
}

test('install.sh verifies the digest, installs, and uninstalls', { skip: WIN && 'POSIX installer' }, () => {
  const dir = tmp('inst');
  const stub = path.join(dir, 'stub');
  fs.writeFileSync(stub, '#!/bin/sh\necho buildwithnexus test-stub\n');
  fs.chmodSync(stub, 0o755);
  const prefix = path.join(dir, 'bin');
  const sum = sha(stub);
  const ok = spawnSync('sh', [installSh, '--file', stub, '--sha256', sum, '--prefix', prefix, '--no-attest'], { encoding: 'utf8' });
  assert.equal(ok.status, 0, ok.stderr + ok.stdout);
  assert.match(ok.stdout, /installed /);
  const listed = fs.readlinkSync(path.join(prefix, 'buildwithnexus'));
  assert.equal(listed, 'bwn');
  const bad = spawnSync('sh', [installSh, '--file', stub, '--sha256', '0'.repeat(64), '--prefix', prefix, '--no-attest'], { encoding: 'utf8' });
  assert.notEqual(bad.status, 0);
  assert.match(bad.stderr, /checksum mismatch/);
  assert.equal(fs.existsSync(path.join(prefix, 'bwn')), true);
  const gone = spawnSync('sh', [installSh, '--uninstall', '--prefix', prefix], { encoding: 'utf8' });
  assert.equal(gone.status, 0, gone.stderr);
  assert.equal(fs.existsSync(path.join(prefix, 'bwn')), false);
  assert.equal(fs.existsSync(path.join(prefix, 'buildwithnexus')), false);
});

test('install.sh still installs when gh is absent', { skip: WIN && 'POSIX installer' }, () => {
  const dir = tmp('no-gh');
  const stub = installStub(dir);
  const prefix = path.join(dir, 'bin');
  const ran = spawnSync('sh', [installSh, '--file', stub, '--sha256', sha(stub), '--prefix', prefix], {
    encoding: 'utf8',
    env: posixEnv(dir),
  });
  assert.equal(ran.status, 0, ran.stderr + ran.stdout);
  assert.match(ran.stderr, /gh is not installed/);
  assert.match(ran.stdout, /installed /);
  assert.equal(fs.existsSync(path.join(prefix, 'bwn')), true);
});

test('install.sh still installs when gh is not logged in', { skip: WIN && 'POSIX installer' }, () => {
  const dir = tmp('unauth');
  const stub = installStub(dir);
  const prefix = path.join(dir, 'bin');
  const fake = writeGh(dir, 'unauth');
  const ran = spawnSync('sh', [installSh, '--file', stub, '--sha256', sha(stub), '--prefix', prefix], {
    encoding: 'utf8',
    env: posixEnv(dir, { PATH: `${fake}:${toolPath(dir)}`, GH_MODE: 'unauth' }),
  });
  assert.equal(ran.status, 0, ran.stderr + ran.stdout);
  assert.match(ran.stderr, /not logged in/);
  assert.equal(fs.existsSync(path.join(prefix, 'bwn')), true);
  const log = fs.readFileSync(path.join(dir, 'gh.log'), 'utf8');
  assert.match(log, /^auth status$/m);
  assert.doesNotMatch(log, /attestation verify/);
});

test('install.sh refuses a checksum mismatch before it installs', { skip: WIN && 'POSIX installer' }, () => {
  const dir = tmp('badsum');
  const stub = installStub(dir);
  const prefix = path.join(dir, 'bin');
  const ran = spawnSync('sh', [installSh, '--file', stub, '--sha256', 'f'.repeat(64), '--prefix', prefix], {
    encoding: 'utf8',
    env: posixEnv(dir),
  });
  assert.notEqual(ran.status, 0);
  assert.match(ran.stderr, /checksum mismatch/);
  assert.equal(fs.existsSync(path.join(prefix, 'bwn')), false);
});

test('install.sh fails when attestation runs and rejects the file', { skip: WIN && 'POSIX installer' }, () => {
  const dir = tmp('reject');
  const stub = installStub(dir);
  const prefix = path.join(dir, 'bin');
  const fake = writeGh(dir, 'reject');
  const ran = spawnSync('sh', [installSh, '--file', stub, '--sha256', sha(stub), '--prefix', prefix], {
    encoding: 'utf8',
    env: posixEnv(dir, { PATH: `${fake}:${toolPath(dir)}`, GH_MODE: 'reject' }),
  });
  assert.notEqual(ran.status, 0);
  assert.match(ran.stderr, /rejected this binary/);
  assert.equal(fs.existsSync(path.join(prefix, 'bwn')), false);
});

test('install.sh warns and continues when gh cannot attest', { skip: WIN && 'POSIX installer' }, () => {
  for (const mode of ['old', 'offline']) {
    const dir = tmp(mode);
    const stub = installStub(dir);
    const prefix = path.join(dir, 'bin');
    const fake = writeGh(dir, mode);
    const ran = spawnSync('sh', [installSh, '--file', stub, '--sha256', sha(stub), '--prefix', prefix], {
      encoding: 'utf8',
      env: posixEnv(dir, { PATH: `${fake}:${toolPath(dir)}`, GH_MODE: mode }),
    });
    assert.equal(ran.status, 0, mode + '\n' + ran.stderr + ran.stdout);
    assert.match(ran.stderr, /was not checked/);
    assert.equal(fs.existsSync(path.join(prefix, 'bwn')), true);
  }
});

test('install.sh --require-attest fails closed and --no-attest skips gh', { skip: WIN && 'POSIX installer' }, () => {
  const dir = tmp('strict');
  const stub = installStub(dir);
  const prefix = path.join(dir, 'strict-bin');
  const missing = spawnSync('sh', [installSh, '--file', stub, '--sha256', sha(stub), '--prefix', prefix, '--require-attest'], {
    encoding: 'utf8',
    env: posixEnv(dir),
  });
  assert.notEqual(missing.status, 0);
  assert.match(missing.stderr, /--require-attest/);
  assert.equal(fs.existsSync(path.join(prefix, 'bwn')), false);

  const fake = writeGh(dir, 'unauth');
  const loggedOut = spawnSync('sh', [installSh, '--file', stub, '--sha256', sha(stub), '--prefix', prefix, '--require-attest'], {
    encoding: 'utf8',
    env: posixEnv(dir, { PATH: `${fake}:${toolPath(dir)}`, GH_MODE: 'unauth' }),
  });
  assert.notEqual(loggedOut.status, 0);
  assert.match(loggedOut.stderr, /not logged in/);
  assert.equal(fs.existsSync(path.join(prefix, 'bwn')), false);

  const skip = path.join(dir, 'skip-bin');
  fs.writeFileSync(path.join(dir, 'gh.log'), '');
  const quiet = spawnSync('sh', [installSh, '--file', stub, '--sha256', sha(stub), '--prefix', skip, '--no-attest'], {
    encoding: 'utf8',
    env: posixEnv(dir, { PATH: `${fake}:${toolPath(dir)}`, GH_MODE: 'reject' }),
  });
  assert.equal(quiet.status, 0, quiet.stderr + quiet.stdout);
  assert.equal(fs.readFileSync(path.join(dir, 'gh.log'), 'utf8').trim(), '');
  assert.equal(fs.existsSync(path.join(skip, 'bwn')), true);
});

// Fakes for what install.sh asks the system: uname, getconf, ldd, sysctl and
// curl. curl logs each URL and "downloads" the stub and its digest.
function writeSystem(dir, stub) {
  const bin = path.join(dir, 'sys-bin');
  fs.mkdirSync(bin, { recursive: true });
  const put = (name, body) => {
    fs.writeFileSync(path.join(bin, name), '#!/bin/sh\n' + body);
    fs.chmodSync(path.join(bin, name), 0o755);
  };
  put('uname', 'case "$1" in -s) echo "$FAKE_OS" ;; -m) echo "$FAKE_ARCH" ;; esac\n');
  put('getconf', '[ -n "$FAKE_GLIBC" ] && [ "$1" = GNU_LIBC_VERSION ] && { echo "glibc $FAKE_GLIBC"; exit 0; }\nexit 1\n');
  put('ldd', '[ -n "$FAKE_MUSL" ] && { echo "musl libc (x86_64)" >&2; exit 1; }\necho "ldd (GNU libc) $FAKE_GLIBC"\n');
  put('sysctl', '[ "$2" = sysctl.proc_translated ] && [ -n "$FAKE_ROSETTA" ] && { echo "$FAKE_ROSETTA"; exit 0; }\nexit 1\n');
  put('curl', `url=""; out=""
while [ $# -gt 0 ]; do
  case "$1" in -o) out=$2; shift 2 ;; -*) shift ;; *) url=$1; shift ;; esac
done
echo "$url" >> "$CURL_LOG"
case "$url" in
  *"$FAKE_MISSING"*) [ -n "$FAKE_MISSING" ] && { echo "curl: (22) The requested URL returned error: 404" >&2; exit 22; } ;;
esac
case "$url" in
  *.sha256) echo "${sha(stub)}  asset" > "$out" ;;
  *) cp "${stub}" "$out" ;;
esac
`);
  const grep = ['/usr/bin/grep', '/bin/grep'].find((g) => fs.existsSync(g));
  if (grep) fs.symlinkSync(grep, path.join(bin, 'grep'));
  return bin;
}

function download(dir, facts, args = []) {
  const stub = installStub(dir);
  const sys = writeSystem(dir, stub);
  const log = path.join(dir, 'curl.log');
  fs.writeFileSync(log, '');
  const prefix = path.join(dir, 'bin');
  const r = spawnSync('sh', [installSh, '--prefix', prefix, '--no-attest', ...args], {
    encoding: 'utf8',
    env: posixEnv(dir, Object.assign({ PATH: `${sys}:${toolPath(dir)}`, CURL_LOG: log }, facts)),
  });
  return { r, urls: fs.readFileSync(log, 'utf8'), installed: fs.existsSync(path.join(prefix, 'bwn')) };
}

test('install.sh takes the static binary on musl and on a glibc below the floor', { skip: WIN && 'POSIX installer' }, () => {
  const supported = download(tmp('libc-ok'), { FAKE_OS: 'Linux', FAKE_ARCH: 'x86_64', FAKE_GLIBC: '2.35' });
  assert.equal(supported.r.status, 0, supported.r.stderr);
  assert.match(supported.urls, /buildwithnexus-x86_64-unknown-linux-gnu\n/);

  const alpine = download(tmp('libc-musl'), { FAKE_OS: 'Linux', FAKE_ARCH: 'x86_64', FAKE_MUSL: '1' });
  assert.equal(alpine.r.status, 0, alpine.r.stderr);
  assert.match(alpine.urls, /buildwithnexus-x86_64-unknown-linux-musl\n/);
  assert.doesNotMatch(alpine.urls, /linux-gnu/);

  const old = download(tmp('libc-old'), { FAKE_OS: 'Linux', FAKE_ARCH: 'x86_64', FAKE_GLIBC: '2.28' });
  assert.equal(old.r.status, 0, old.r.stderr);
  assert.match(old.urls, /buildwithnexus-x86_64-unknown-linux-musl\n/);

  const floor = download(tmp('libc-floor'), { FAKE_OS: 'Linux', FAKE_ARCH: 'x86_64', FAKE_GLIBC: '2.34' });
  assert.match(floor.urls, /linux-gnu\n/);
  const two = download(tmp('libc-210'), { FAKE_OS: 'Linux', FAKE_ARCH: 'x86_64', FAKE_GLIBC: '2.4' });
  assert.match(two.urls, /linux-musl\n/, '2.4 is older than 2.34');
});

test('install.sh says why when a release has no static binary, and installs nothing', { skip: WIN && 'POSIX installer' }, () => {
  const none = download(tmp('libc-none'),
    { FAKE_OS: 'Linux', FAKE_ARCH: 'x86_64', FAKE_GLIBC: '2.28', FAKE_MISSING: 'linux-musl' }, ['--version', '0.22.0']);
  assert.equal(none.r.status, 1);
  assert.match(none.r.stderr, /glibc 2\.28, older than the 2\.34/);
  assert.match(none.r.stderr, /cargo install buildwithnexus --locked/);
  assert.equal(none.installed, false);
  assert.doesNotMatch(none.r.stdout, /installed/);

  const arm = download(tmp('libc-arm'), { FAKE_OS: 'Linux', FAKE_ARCH: 'aarch64', FAKE_MUSL: '1' });
  assert.equal(arm.r.status, 1);
  assert.match(arm.r.stderr, /musl libc.*no static binary for aarch64/);
  assert.equal(arm.urls, '');
});

test('install.sh takes the arm64 binary in a Rosetta shell', { skip: WIN && 'POSIX installer' }, () => {
  const rosetta = download(tmp('mac-ros'), { FAKE_OS: 'Darwin', FAKE_ARCH: 'x86_64', FAKE_ROSETTA: '1' });
  assert.equal(rosetta.r.status, 0, rosetta.r.stderr);
  assert.match(rosetta.urls, /buildwithnexus-aarch64-apple-darwin\n/);
  const intel = download(tmp('mac-intel'), { FAKE_OS: 'Darwin', FAKE_ARCH: 'x86_64', FAKE_ROSETTA: '0' });
  assert.match(intel.urls, /buildwithnexus-x86_64-apple-darwin\n/);
  const none = download(tmp('mac-none'), { FAKE_OS: 'Darwin', FAKE_ARCH: 'x86_64' });
  assert.match(none.urls, /buildwithnexus-x86_64-apple-darwin\n/);
});

test('install.sh and the launcher state the same glibc floor', () => {
  const floor = fs.readFileSync(installSh, 'utf8').match(/^GLIBC_FLOOR=(\S+)$/m);
  assert.equal(floor && floor[1], require('./diagnose.js').GLIBC_FLOOR);
});

test('a rewritten shim is the native file, not Node', () => {
  const dir = tmp('hand');
  const bin = path.join(dir, 'payload');
  fs.writeFileSync(bin, WIN ? '@echo off\r\necho native-ok\r\n' : '#!/bin/sh\necho native-ok\n');
  if (!WIN) fs.chmodSync(bin, 0o755);
  const destDir = path.join(dir, 'native');
  const shimDir = path.join(dir, 'shims');
  fs.mkdirSync(shimDir, { recursive: true });
  const js = path.join(dir, 'buildwithnexus.js');
  fs.writeFileSync(js, 'console.log("node")\n');
  if (WIN) {
    const shim = path.join(shimDir, 'bwn.cmd');
    fs.writeFileSync(shim, `@echo off\r\nnode "${js}" %*\r\n`);
    const result = native.handoff(bin, {
      BWN_NATIVE_BIN: destDir,
      PATH: shimDir,
      NEXUS_HOME: path.join(dir, 'home'),
      npm_config_prefix: '',
    }, { launcher: js });
    assert.equal(fs.existsSync(result.dest), true);
    const cmd = fs.readFileSync(shim, 'utf8');
    assert.match(cmd, /bwn\.exe/);
    assert.doesNotMatch(cmd, /node /);
  } else {
    const shim = path.join(shimDir, 'bwn');
    fs.symlinkSync(js, shim);
    const result = native.handoff(bin, {
      BWN_NATIVE_BIN: destDir,
      PATH: shimDir,
      NEXUS_HOME: path.join(dir, 'home'),
      npm_config_prefix: '',
    }, { launcher: js });
    const ran = spawnSync(shim, [], { encoding: 'utf8' });
    assert.equal(ran.status, 0, ran.stderr);
    assert.match(ran.stdout, /native-ok/);
    assert.equal(result.rewrote, true);
    assert.equal(fs.readlinkSync(shim), result.dest);
  }
});

// A package layout for the handoff tests: the payload npm downloaded, the
// package's launcher, a shim folder on PATH and the native folder.
function handoffCell(tag) {
  const dir = tmp(tag);
  const bin = path.join(dir, 'payload');
  fs.writeFileSync(bin, '#!/bin/sh\necho native-new\n');
  fs.chmodSync(bin, 0o755);
  const launcher = path.join(dir, 'lib', 'node_modules', 'buildwithnexus', 'bin', 'buildwithnexus.js');
  fs.mkdirSync(path.dirname(launcher), { recursive: true });
  fs.writeFileSync(launcher, 'console.log("node")\n');
  const shims = path.join(dir, 'shims');
  const nativeBin = path.join(dir, 'native');
  fs.mkdirSync(shims, { recursive: true });
  const env = { BWN_NATIVE_BIN: nativeBin, PATH: shims, NEXUS_HOME: path.join(dir, 'home'), npm_config_prefix: '' };
  return { dir, bin, launcher, shims, nativeBin, env };
}

test('only npm shims that resolve to this package are rewritten', { skip: WIN && 'symlinks' }, () => {
  const c = handoffCell('hand-own');
  const brewDir = path.join(c.dir, 'Cellar', 'buildwithnexus', '9.9.9', 'bin');
  fs.mkdirSync(brewDir, { recursive: true });
  fs.writeFileSync(path.join(brewDir, 'bwn'), '#!/bin/sh\necho brew\n');
  const otherDir = path.join(c.dir, 'other');
  fs.mkdirSync(otherDir);
  fs.symlinkSync(path.join(brewDir, 'bwn'), path.join(otherDir, 'bwn'));
  const wrapper = path.join(otherDir, 'buildwithnexus');
  const wrapperText = '#!/bin/sh\n# wraps buildwithnexus\nexec bwn --profile work "$@"\n';
  fs.writeFileSync(wrapper, wrapperText);
  fs.symlinkSync(c.launcher, path.join(c.shims, 'bwn'));
  const r = native.handoff(c.bin, { ...c.env, PATH: [otherDir, c.shims].join(path.delimiter) }, { launcher: c.launcher });
  assert.equal(r.rewrote, true);
  assert.equal(fs.readlinkSync(path.join(c.shims, 'bwn')), r.dest);
  assert.equal(fs.readlinkSync(path.join(otherDir, 'bwn')), path.join(brewDir, 'bwn'));
  assert.equal(fs.readFileSync(wrapper, 'utf8'), wrapperText);
});

test('a native copy this code did not write is left alone, shims included', { skip: WIN && 'symlinks' }, () => {
  const c = handoffCell('hand-foreign');
  fs.mkdirSync(c.nativeBin);
  fs.writeFileSync(path.join(c.nativeBin, 'bwn'), '#!/bin/sh\necho installsh\n');
  fs.symlinkSync(c.launcher, path.join(c.shims, 'bwn'));
  const r = native.handoff(c.bin, c.env, { launcher: c.launcher });
  assert.equal(r.skipped, 'foreign');
  assert.equal(r.rewrote, false);
  assert.equal(native.tip(r), '');
  assert.equal(fs.readFileSync(path.join(c.nativeBin, 'bwn'), 'utf8'), '#!/bin/sh\necho installsh\n');
  assert.equal(fs.readlinkSync(path.join(c.shims, 'bwn')), c.launcher);
  // Still foreign once install.sh replaces a copy the handoff wrote.
  const d = handoffCell('hand-overwritten');
  native.handoff(d.bin, d.env, { launcher: d.launcher });
  fs.writeFileSync(path.join(d.nativeBin, 'bwn'), '#!/bin/sh\necho installsh\n');
  assert.equal(native.handoff(d.bin, d.env, { launcher: d.launcher }).skipped, 'foreign');
  assert.equal(fs.readFileSync(path.join(d.nativeBin, 'bwn'), 'utf8'), '#!/bin/sh\necho installsh\n');
});

test('an older package never replaces a newer handoff copy, and an unchanged one is not copied again', () => {
  const c = handoffCell('hand-version');
  const first = native.handoff(c.bin, c.env, { launcher: c.launcher, version: '0.30.0' });
  assert.equal(first.copied, true);
  const marker = JSON.parse(fs.readFileSync(path.join(c.nativeBin, native.MARKER), 'utf8'));
  assert.equal(marker.source, 'npm-handoff');
  assert.equal(marker.version, '0.30.0');
  const again = native.handoff(c.bin, c.env, { launcher: c.launcher, version: '0.30.0' });
  assert.equal(again.copied, false);
  assert.equal(again.skipped, null);
  const old = path.join(c.dir, 'old-payload');
  fs.writeFileSync(old, '#!/bin/sh\necho native-old\n');
  const down = native.handoff(old, c.env, { launcher: c.launcher, version: '0.23.0' });
  assert.equal(down.skipped, 'newer');
  assert.equal(fs.readFileSync(first.dest, 'utf8'), '#!/bin/sh\necho native-new\n');
  const up = path.join(c.dir, 'new-payload');
  fs.writeFileSync(up, '#!/bin/sh\necho native-newer\n');
  assert.equal(native.handoff(up, c.env, { launcher: c.launcher, version: '0.31.0' }).copied, true);
  assert.equal(fs.readFileSync(first.dest, 'utf8'), '#!/bin/sh\necho native-newer\n');
});

// The .cmd and .ps1 that npm's cmd-shim (npm 10, Node 22) writes for this
// package's bin, verbatim; they name the script relative to themselves.
test('Windows: npm .cmd and .ps1 shims for this package are rewritten, others are not', () => {
  const c = handoffCell('hand-win');
  const prefix = path.join(c.dir, 'lib');
  const fixtures = path.join(__dirname, 'test-fixtures', 'npm-shims');
  const cmd = fs.readFileSync(path.join(fixtures, 'bwn.cmd'), 'utf8');
  const ps1 = fs.readFileSync(path.join(fixtures, 'bwn.ps1'), 'utf8');
  assert.match(cmd, /"%dp0%\\node_modules\\buildwithnexus\\bin\\buildwithnexus\.js" %\*/);
  assert.match(ps1, /"\$basedir\/node_modules\/buildwithnexus\/bin\/buildwithnexus\.js" \$args/);
  fs.writeFileSync(path.join(prefix, 'bwn.cmd'), cmd);
  fs.writeFileSync(path.join(prefix, 'bwn.ps1'), ps1);
  // Another package's shims, with "buildwithnexus" in their text.
  const other = path.join(c.dir, 'other');
  fs.mkdirSync(other);
  const fork = (t) => t.replace(/buildwithnexus([\\/])bin/g, 'buildwithnexus-fork$1bin');
  fs.writeFileSync(path.join(other, 'buildwithnexus.cmd'), fork(cmd));
  fs.writeFileSync(path.join(other, 'buildwithnexus.ps1'), fork(ps1));
  const r = native.handoff(c.bin, { ...c.env, PATH: [other, prefix].join(';') },
    { launcher: c.launcher, platform: 'win32' });
  assert.equal(r.rewrote, true);
  assert.equal(path.basename(r.dest), 'bwn.exe');
  assert.equal(fs.readFileSync(path.join(prefix, 'bwn.cmd'), 'utf8'), `@echo off\r\n"${r.dest}" %*\r\n`);
  const q = `'${r.dest}'`;
  assert.equal(fs.readFileSync(path.join(prefix, 'bwn.ps1'), 'utf8'), [
    '#!/usr/bin/env pwsh',
    'if ($MyInvocation.ExpectingInput) {',
    `  $input | & ${q} $args`,
    '} else {',
    `  & ${q} $args`,
    '}',
    'exit $LASTEXITCODE',
    '',
  ].join('\r\n'));
  assert.equal(fs.readFileSync(path.join(other, 'buildwithnexus.cmd'), 'utf8'), fork(cmd));
  assert.equal(fs.readFileSync(path.join(other, 'buildwithnexus.ps1'), 'utf8'), fork(ps1));
  // Both names exist as copies of the same file.
  assert.equal(fs.readFileSync(path.join(c.nativeBin, 'buildwithnexus.exe'), 'utf8'), fs.readFileSync(r.dest, 'utf8'));
  // A second launch finds nothing left to rewrite and copies nothing.
  const again = native.handoff(c.bin, { ...c.env, PATH: [other, prefix].join(';') },
    { launcher: c.launcher, platform: 'win32' });
  assert.equal(again.rewrote, false);
  assert.equal(again.copied, false);
});

test('the formula names this package version', () => {
  const ver = require('../package.json').version;
  const text = formula('9.9.9', {
    'buildwithnexus-aarch64-apple-darwin': 'a'.repeat(64),
    'buildwithnexus-x86_64-apple-darwin': 'b'.repeat(64),
    'buildwithnexus-aarch64-unknown-linux-gnu': 'c'.repeat(64),
    'buildwithnexus-x86_64-unknown-linux-gnu': 'd'.repeat(64),
  });
  assert.match(text, /version "9\.9\.9"/);
  assert.match(text, new RegExp('a'.repeat(64)));
  // The committed formula names the last published release: release.yml's
  // `manifests` job rewrites it (with the new binaries' checksums) once a
  // release is public, so a version bump on main runs ahead of it until
  // then. It must be self-consistent, and never ahead of package.json.
  const committed = fs.readFileSync(path.join(__dirname, '..', 'Formula', 'buildwithnexus.rb'), 'utf8');
  const named = committed.match(/version "([0-9]+\.[0-9]+\.[0-9]+)"/);
  assert.ok(named, 'the committed formula names a version');
  const fv = named[1];
  const urls = committed.match(/releases\/download\/v[0-9.]+\//g) || [];
  assert.ok(urls.length > 0, 'the committed formula names its release URLs');
  for (const u of urls) assert.equal(u, `releases/download/v${fv}/`);
  const n = (v) => v.split('.').map(Number);
  const [a, b] = [n(fv), n(ver)];
  const cmp = a[0] - b[0] || a[1] - b[1] || a[2] - b[2];
  assert.ok(cmp <= 0, `the formula's ${fv} is ahead of package.json's ${ver}`);
});
