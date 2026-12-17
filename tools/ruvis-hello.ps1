#requires -Version 7.0
param([Parameter(Mandatory)][string]$RuvisCrate, [switch]$Smoke,
    [ValidateSet('quickjs','v8')][string]$Engine = 'quickjs',
    [ValidateSet('Hello','Layout','Settings','Recorder')][string]$Example = 'Hello')
$ErrorActionPreference = 'Stop'
$crate = (Resolve-Path -LiteralPath $RuvisCrate).Path.Replace('\','/') | ConvertTo-Json -Compress
Push-Location (Join-Path $PSScriptRoot '..')
try {
    $app = 'target/ruvis-hello'
    New-Item -ItemType Directory -Force "$app/src" | Out-Null
    $mode = @()
    $switches = @()
    if ($Example -ne 'Hello') { $mode = @('--live') }
    if ($Example -eq 'Layout') { $switches = @('dark','compact') }
    if ($Example -eq 'Settings') { $switches = @('autosave') }
    $code = cargo run --quiet --locked -p ruvue-backend-ruvis --features json --bin ruvue-ruvis-emit -- @mode "crates/ruvue-backend-ruvis/examples/$Example.ruvue" @switches
    if ($LASTEXITCODE) { throw 'Static emission failed' }
    $code | Set-Content "$app/src/main.rs" -Encoding utf8NoBOM
    if ($Example -ne 'Hello') {
        Get-Content 'crates/ruvue-backend-ruvis/src/emit/desktop.inc' | Add-Content "$app/src/main.rs"
        Get-Content 'crates/ruvue-backend-ruvis/examples/layout_host.inc'  | Add-Content "$app/src/main.rs"
    }
    $deps = ''
    $features = @()
    if ($Example -ne 'Hello') {
        $deps = @'
ruvue-runtime = { path = "../../crates/ruvue-runtime" }
ruvue-quickjs = { path = "../../crates/ruvue-quickjs", optional = true }
ruvue-v8 = { path = "../../crates/ruvue-v8", optional = true }
serde_json = "1"
[features]
default = ["dep:ruvue-quickjs"]
v8 = ["dep:ruvue-v8"]
'@
        if ($Engine -eq 'v8') { $features = @('--no-default-features','--features', 'v8') }
    }
    @"
[workspace]
[package]
name = "ruvue-hello"
version = "0.0.0"
edition = "2024"
publish = false
[dependencies]
ruvis = { path = $crate, features = ["desktop"] }
$deps
[profile.dev]
debug = 0
"@ | Set-Content "$app/Cargo.toml" -Encoding utf8NoBOM
    if ($IsWindows -and $features.Count -gt 0) {
        # A directory junction works without Windows symbolic link privileges.
        $build = "$app/target/debug/build"
        $link = "$build/gn_root"
        if (-not (Test-Path -LiteralPath $link)) {
            $platform = (rustc -vV | Select-String '^host: ').Line.Substring(6)
            $metadata = cargo metadata --format-version 1 --filter-platform $platform --manifest-path "$app/Cargo.toml" @features | ConvertFrom-Json -AsHashtable -Depth 128
            if ($LASTEXITCODE) { throw 'Cannot resolve the V8 crate' }
            $v8 = $metadata.packages | Where-Object { $_.name -eq 'v8' }
            if ($v8.manifest_path) {
                New-Item -ItemType Directory -Force $build | Out-Null
                New-Item -ItemType Junction -Path $link -Target (Split-Path $v8.manifest_path) | Out-Null
            }
        }
    }
    if ($Smoke -and $Example -ne 'Hello') {
        $suite = if ($Example -eq 'Layout') { 'layout' } else { 'native' }
        Get-Content "crates/ruvue-backend-ruvis/tests/${suite}_smoke.inc"  | Add-Content "$app/src/main.rs"
        cargo test --manifest-path "$app/Cargo.toml" @features -- --test-threads=1
        if ($LASTEXITCODE) { throw 'Ruvis integration tests failed' }
    }
    $flags = @('run','--manifest-path',"$app/Cargo.toml") + $features
    if ($Smoke) {
        $result = cargo @flags -- --smoke
        if ($LASTEXITCODE -or "$result" -notmatch 'Presented \d+ draws, [1-9]\d* painted') {
            throw 'Expected a painted desktop frame'
        }
        $result
    } else {
        cargo @flags
        if ($LASTEXITCODE) { throw 'Desktop run failed' }
    }
} finally {
    Pop-Location
}
