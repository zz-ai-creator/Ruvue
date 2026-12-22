# PowerShell 7. Local edits use L1 unless a broader suite is requested.
param(
    [ValidateSet('Core','L0','L1','L2','L3','L4')][string]$Level,
    [string]$Base, [string[]]$Package, [string]$Case, [string[]]$CssCase, [string]$Report,
    [switch]$Native, [switch]$WebParity, [switch]$Visual, [switch]$Plan, [switch]$Reuse
)
$ErrorActionPreference = 'Stop'
if (!$Level) { $Level = if ($Native -or $WebParity -or $Visual) { 'Core' } else { 'L1' } }
$arguments = @((Join-Path $PSScriptRoot 'verify.py'), '--level', $Level)
if ($Native) { $arguments += '--native' }
if ($WebParity) { $arguments += '--web-parity' }
if ($Base) { $arguments += @('--base', $Base) }
foreach ($item in $Package) { $arguments += @('--package', $item) }
if ($Case) { $arguments += @('--case', $Case) }
foreach ($item in $CssCase) { $arguments += @('--css-case', $item) }
if ($Report) { $arguments += @('--report', $Report) }
if ($Plan) { $arguments += '--plan' }
if ($Reuse) { $arguments += '--reuse' }
& python -X utf8 @arguments
if ($LASTEXITCODE) { throw "Verification failed ($LASTEXITCODE)" }
if ($Visual) {
    if ($Plan) { Write-Host 'Additional Windows visual gate: tools/visual-regression.ps1' }
    else { & (Join-Path $PSScriptRoot 'visual-regression.ps1') }
}
