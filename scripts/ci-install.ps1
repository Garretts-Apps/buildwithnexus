param(
  [Parameter(Mandatory = $true)][string]$Binary
)
$ErrorActionPreference = 'Stop'
$prefix = Join-Path $env:RUNNER_TEMP 'bwn-prefix'
if (Test-Path -LiteralPath $prefix) { Remove-Item -LiteralPath $prefix -Recurse -Force }
# A %VAR% entry in the user PATH must come through install and uninstall as
# written, not expanded.
$envKey = [Microsoft.Win32.Registry]::CurrentUser.CreateSubKey('Environment')
function RawPath { [string]$envKey.GetValue('Path', '', [Microsoft.Win32.RegistryValueOptions]::DoNotExpandEnvironmentNames) }
$before = RawPath
$kept = (@($before -split ';') | Where-Object { $_ }) -join ';'
$marked = if ($kept) { "$kept;%BWN_CI_MARK%\bin" } else { '%BWN_CI_MARK%\bin' }
$envKey.SetValue('Path', $marked, [Microsoft.Win32.RegistryValueKind]::ExpandString)
$hash = (Get-FileHash -Algorithm SHA256 -LiteralPath $Binary).Hash.ToLower()
powershell.exe -NoLogo -NoProfile -ExecutionPolicy Bypass -File "$PSScriptRoot\install.ps1" -File $Binary -Sha256 $hash -Prefix $prefix -NoAttest
$bwn = Join-Path $prefix 'bwn.exe'
$raw = RawPath
if ($raw -notlike '*%BWN_CI_MARK%\bin*') { throw "install expanded the user PATH: $raw" }
if ($raw -notlike "*$prefix*") { throw "install did not add $prefix to the user PATH: $raw" }
$out = & $bwn version
Write-Output $out
if ($LASTEXITCODE -ne 0) { throw "bwn version exited $LASTEXITCODE" }
if ("$out" -notmatch 'buildwithnexus') { throw "unexpected version output: $out" }
powershell.exe -NoLogo -NoProfile -ExecutionPolicy Bypass -File "$PSScriptRoot\install.ps1" -Uninstall -Prefix $prefix
if (Test-Path -LiteralPath $bwn) { throw "uninstall left $bwn" }
$raw = RawPath
if ($raw -ne $marked) { throw "uninstall did not restore the user PATH: '$raw' (expected '$marked')" }
if ($before) { $envKey.SetValue('Path', $before, [Microsoft.Win32.RegistryValueKind]::ExpandString) } else { $envKey.DeleteValue('Path', $false) }
$envKey.Close()
Write-Output 'installer ok'
