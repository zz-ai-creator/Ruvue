# PowerShell 7 entry point. Keep the original default, -Native and -WebParity suites.
param(
    [ValidateSet('Core','L0','L1','L2','L3','L4')][string]$Level = 'Core',
    [string]$Base, [string[]]$Package, [string]$Case, [string[]]$CssCase, [string]$Report,
    [switch]$Native, [switch]$WebParity, [switch]$Plan, [switch]$Reuse
)
$ErrorActionPreference = 'Stop'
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
