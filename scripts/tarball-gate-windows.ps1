# Install an npm tarball of buildwithnexus on Windows and run bwn through
# the npm shim against a given exe: `bwn version` must name package.json's
# version, and `bwn doctor` must produce its report. release.yml runs it on
# the release's tarball and exe before anything is published; ci.yml runs
# it on every pull request with a freshly built exe, so a mistake in this
# check shows up before a release, not during one.
#
#   powershell -File scripts/tarball-gate-windows.ps1 -Tarball dist\x.tgz -Exe target\debug\buildwithnexus.exe
param(
  [Parameter(Mandatory = $true)][string]$Tarball,
  [Parameter(Mandatory = $true)][string]$Exe
)
$ErrorActionPreference = 'Stop'
if (-not (Test-Path $Tarball)) { throw "no npm tarball at $Tarball" }
if (-not (Test-Path $Exe)) { throw "no exe at $Exe" }
# npm.cmd, not npm.ps1: the ps1 shim needs an execution policy.
& npm.cmd install -g (Resolve-Path $Tarball).Path
if ($LASTEXITCODE -ne 0) { throw "npm install -g failed with exit $LASTEXITCODE" }
$bwn = (Get-Command bwn.cmd -ErrorAction Stop).Source
$env:BWN_BIN = (Resolve-Path $Exe).Path
$v = node -p "require('./package.json').version"
# Same capture as field.yml, which runs on this image under Windows
# PowerShell 5.1. 5.1 wraps native stderr as ErrorRecords.
function Run([scriptblock]$cmd) {
  $out = & $cmd 2>&1 | ForEach-Object { "$_" }
  [pscustomobject]@{ Out = ($out -join "`n"); Code = $LASTEXITCODE }
}
$ver = Run { & $bwn version }
Write-Output $ver.Out
if ($ver.Code -ne 0) { throw "bwn version exited $($ver.Code): $($ver.Out)" }
if ($ver.Out -notmatch [regex]::Escape("buildwithnexus $v")) {
  throw "bwn version printed '$($ver.Out)', expected 'buildwithnexus $v'"
}
$doc = Run { & $bwn doctor }
Write-Output $doc.Out
if ($null -eq $doc.Code) { throw 'bwn doctor did not run' }
if ($doc.Code -ne 0 -and $doc.Code -ne 1) {
  throw "bwn doctor exited $($doc.Code): $($doc.Out)"
}
if ($doc.Out -notmatch 'doctor') { throw "bwn doctor produced no report: $($doc.Out)" }
if ($doc.Out -match 'native binary not found') { throw $doc.Out }
# doctor exits 1 on a fresh runner (no settings), which the checks above
# accept. A PowerShell step ends with the last native exit code, so without
# this the step fails on it (the 0.22.0 release did).
exit 0
