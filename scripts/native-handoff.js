'use strict';
// After the npm launcher has a checksum-verified binary, copy it onto PATH
// and point the npm `bwn` shim at that file. The next `bwn` is the native
// executable: Node is not started. This run is still the Node process that
// noticed the shim.
//
// Only what npm or this file wrote is ever changed:
// - a shim is rewritten only when it resolves to this package's own
//   bin/buildwithnexus.js (npm's symlink on Unix; on Windows the .cmd and
//   .ps1 files npm writes, which name that file relative to themselves).
//   A Homebrew link, a user's wrapper or another package's bwn stays.
// - the native copy goes to ~/.local/bin (%LOCALAPPDATA%\Programs\bwn on
//   Windows), which install.sh and install.ps1 also use. A file there is
//   replaced only when MARKER, next to it, says this code wrote it and its
//   hash still matches, and never with an older version. Anything else is
//   someone else's install: nothing is copied and no shim is touched.
const crypto = require('crypto');
const fs = require('fs');
const os = require('os');
const path = require('path');

// Next to the copy; harness/src/update.rs can read it to tell where the copy
// came from.
const MARKER = '.buildwithnexus-npm-handoff.json';
const SOURCE = 'npm-handoff';
const OWN_LAUNCHER = path.join(__dirname, '..', 'bin', 'buildwithnexus.js');

function homeOf(env) {
  if (env.NEXUS_HOME && path.isAbsolute(env.NEXUS_HOME)) return env.NEXUS_HOME;
  return path.join(env.HOME || env.USERPROFILE || os.homedir(), '.buildwithnexus');
}

function nativeDir(env = process.env, platform = process.platform) {
  if (env.BWN_NATIVE_BIN) return env.BWN_NATIVE_BIN;
  const home = env.HOME || env.USERPROFILE || os.homedir();
  if (platform === 'win32') {
    const base = env.LOCALAPPDATA || path.join(home, 'AppData', 'Local');
    return path.join(base, 'Programs', 'bwn');
  }
  return path.join(home, '.local', 'bin');
}

function sha256(file) {
  try {
    return crypto.createHash('sha256').update(fs.readFileSync(file)).digest('hex');
  } catch {
    return null;
  }
}

function exists(file) {
  try { fs.lstatSync(file); return true; } catch { return false; }
}

function readMarker(dir) {
  try {
    const m = JSON.parse(fs.readFileSync(path.join(dir, MARKER), 'utf8'));
    return m && m.source === SOURCE ? m : null;
  } catch {
    return null;
  }
}

// Whether `file` holds what the marker says this code wrote. `previous` covers
// a run that wrote the marker and stopped before its copy landed.
function markedOurs(file, marker) {
  if (!marker) return false;
  const sum = sha256(file);
  return sum !== null && (sum === marker.sha256 || sum === marker.previous);
}

// x.y.z, prerelease ignored. Positive when a is newer.
function compareVersions(a, b) {
  const pa = String(a || '').split('-')[0].split('.').map((n) => parseInt(n, 10) || 0);
  const pb = String(b || '').split('-')[0].split('.').map((n) => parseInt(n, 10) || 0);
  for (let i = 0; i < 3; i++) {
    if ((pa[i] || 0) !== (pb[i] || 0)) return (pa[i] || 0) - (pb[i] || 0);
  }
  return 0;
}

function writeAtomic(src, dest) {
  const tmp = `${dest}.${process.pid}.tmp`;
  try {
    fs.copyFileSync(src, tmp);
    try { fs.chmodSync(tmp, 0o755); } catch {}
    fs.renameSync(tmp, dest);
  } finally {
    try { fs.rmSync(tmp, { force: true }); } catch {}
  }
}

// Copies `bin` to <dir>/bwn unless something else owns that file. Returns
// { dest, copied, skipped }: skipped is 'foreign' (not written by this code,
// e.g. install.sh) or 'newer' (an npm handoff of a newer version).
function copyNative(bin, dir, { version = require('../package.json').version, platform = process.platform } = {}) {
  fs.mkdirSync(dir, { recursive: true });
  const ext = platform === 'win32' ? '.exe' : '';
  const dest = path.join(dir, 'bwn' + ext);
  const alias = path.join(dir, 'buildwithnexus' + ext);
  const marker = readMarker(dir);
  const sum = sha256(bin);
  if (sum === null) throw new Error(`cannot read ${bin}`);

  if (exists(dest)) {
    if (!markedOurs(dest, marker)) return { dest, copied: false, skipped: 'foreign' };
    if (compareVersions(marker.version, version) > 0) return { dest, copied: false, skipped: 'newer' };
  }
  const writeMarker = (previous) => fs.writeFileSync(path.join(dir, MARKER), JSON.stringify({
    source: SOURCE, version, sha256: sum, previous, file: path.basename(dest),
  }, null, 2) + '\n');
  const before = exists(dest) ? sha256(dest) : null;
  let copied = false;
  if (before !== sum) {
    // Marker first, naming both hashes, so a run stopped between the two
    // writes still finds a file it owns next time.
    writeMarker(before);
    writeAtomic(bin, dest);
    copied = true;
  }
  if (copied || !marker || marker.sha256 !== sum || marker.previous || marker.version !== version) {
    writeMarker(null);
  }

  // The `buildwithnexus` name, only where it is missing or ours.
  if (platform === 'win32') {
    const had = exists(alias);
    const was = had ? sha256(alias) : null;
    const ours = !had || (marker && was !== null && (was === marker.sha256 || was === marker.previous));
    if (ours && was !== sum) writeAtomic(dest, alias);
  } else if (!exists(alias)) {
    try { fs.symlinkSync('bwn', alias); } catch {}
  }
  return { dest, copied, skipped: null };
}

function sameFile(a, b, platform) {
  let ra;
  let rb;
  try { ra = fs.realpathSync(a); rb = fs.realpathSync(b); } catch { return false; }
  return platform === 'win32' ? ra.toLowerCase() === rb.toLowerCase() : ra === rb;
}

// npm links <prefix>/bin/bwn to the package's bin/buildwithnexus.js. Only a
// symlink that resolves to this package's launcher is ours; a regular file
// (a wrapper someone wrote) never is.
function rewriteUnixShim(shim, dest, launcher = OWN_LAUNCHER) {
  let st;
  try { st = fs.lstatSync(shim); } catch { return false; }
  if (!st.isSymbolicLink() || !sameFile(shim, launcher, 'linux')) return false;
  const tmp = `${shim}.${process.pid}.tmp`;
  try {
    fs.rmSync(tmp, { force: true });
    fs.symlinkSync(dest, tmp);
    fs.renameSync(tmp, shim);
  } catch {
    try { fs.rmSync(tmp, { force: true }); } catch {}
    return false;
  }
  return true;
}

// The script paths a Windows npm shim runs. npm's cmd-shim names them
// relative to the shim's own folder: "%dp0%\node_modules\...\x.js" in the
// .cmd and "$basedir/node_modules/.../x.js" in the .ps1.
function shimTargets(text, shimDir) {
  const out = [];
  const re = /"([^"\r\n]*?\.js)"/g;
  let m;
  while ((m = re.exec(text))) {
    let p = m[1];
    const rel = p.match(/^(?:%~?dp0%?|\$basedir)[\\/]?(.*)$/i);
    if (rel) p = path.join(shimDir, ...rel[1].split(/[\\/]+/).filter(Boolean));
    else if (!path.isAbsolute(p) && !path.win32.isAbsolute(p)) continue;
    out.push(p);
  }
  return out;
}

function isOurWindowsShim(shim, launcher) {
  let text = '';
  try { text = fs.readFileSync(shim, 'utf8'); } catch { return false; }
  const targets = shimTargets(text, path.dirname(shim));
  return targets.length > 0 && targets.every((t) => sameFile(t, launcher, 'win32'));
}

function rewriteCmd(shim, dest, launcher = OWN_LAUNCHER) {
  if (/["%\r\n]/.test(dest) || !isOurWindowsShim(shim, launcher)) return false;
  fs.writeFileSync(shim, `@echo off\r\n"${dest}" %*\r\n`);
  return true;
}

// PowerShell runs bwn.ps1 ahead of bwn.cmd, so it is rewritten too; left
// alone, every PowerShell launch would start Node and hand off again. Piped
// input is passed on the way npm's own .ps1 does it.
function rewritePs1(shim, dest, launcher = OWN_LAUNCHER) {
  if (/[\r\n]/.test(dest) || !isOurWindowsShim(shim, launcher)) return false;
  const quoted = `'${dest.replace(/'/g, "''")}'`;
  fs.writeFileSync(shim, [
    '#!/usr/bin/env pwsh',
    'if ($MyInvocation.ExpectingInput) {',
    `  $input | & ${quoted} $args`,
    '} else {',
    `  & ${quoted} $args`,
    '}',
    'exit $LASTEXITCODE',
    '',
  ].join('\r\n'));
  return true;
}

function candidateShims(env, platform) {
  const names = platform === 'win32'
    ? ['bwn.cmd', 'buildwithnexus.cmd', 'bwn.ps1', 'buildwithnexus.ps1']
    : ['bwn', 'buildwithnexus'];
  const dirs = [];
  const prefix = env.npm_config_prefix;
  if (prefix) dirs.push(platform === 'win32' ? prefix : path.join(prefix, 'bin'));
  dirs.push(...(env.PATH || env.Path || '').split(platform === 'win32' ? ';' : ':').filter(Boolean));
  const out = [];
  for (const dir of dirs) {
    for (const name of names) out.push(path.join(dir, name));
  }
  return out;
}

// Returns the native path, and whether an npm shim now points at it.
// opts: launcher (the bin/buildwithnexus.js npm shims must resolve to),
// version, platform. Tests set them; the launcher uses the defaults.
function handoff(bin, env = process.env, opts = {}) {
  const platform = opts.platform || process.platform;
  const launcher = opts.launcher || OWN_LAUNCHER;
  const version = opts.version || require('../package.json').version;
  const dir = nativeDir(env, platform);
  const copy = copyNative(bin, dir, { version, platform });
  const dest = copy.dest;
  let rewrote = false;
  if (!copy.skipped) {
    const seen = new Set();
    for (const shim of candidateShims(env, platform)) {
      const key = path.resolve(shim);
      if (seen.has(key) || path.resolve(dest) === key) continue;
      seen.add(key);
      try {
        let ok;
        if (platform !== 'win32') ok = rewriteUnixShim(shim, dest, launcher);
        else if (shim.toLowerCase().endsWith('.ps1')) ok = rewritePs1(shim, dest, launcher);
        else ok = rewriteCmd(shim, dest, launcher);
        if (ok) rewrote = true;
      } catch {
        // A shim we cannot replace stays the Node launcher until the next run.
      }
    }
  }
  // The one-time note promises a native next launch, so it is only spent
  // when a shim now points at the copy.
  let first = false;
  if (rewrote) {
    const tipFile = path.join(homeOf(env), 'native-handoff');
    try {
      fs.mkdirSync(path.dirname(tipFile), { recursive: true });
      fs.writeFileSync(tipFile, '1\n', { flag: 'wx' });
      first = true;
    } catch {}
  }
  return { dest, rewrote, first, copied: copy.copied, skipped: copy.skipped };
}

function tip(result) {
  if (!result.first || !result.rewrote) return '';
  const install = process.platform === 'win32'
    ? "irm https://github.com/Garretts-Apps/buildwithnexus/releases/latest/download/install.ps1 | iex"
    : 'curl -fsSL https://github.com/Garretts-Apps/buildwithnexus/releases/latest/download/install.sh | sh';
  return 'buildwithnexus: the next `bwn` starts the native binary, without Node.\n' +
    `  Native install: ${install}\n`;
}

module.exports = {
  MARKER, nativeDir, handoff, tip, copyNative, rewriteUnixShim, rewriteCmd, rewritePs1, shimTargets,
  compareVersions,
};
