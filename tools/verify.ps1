# Run from any directory with PowerShell 7.
param([switch]$Native)
$ErrorActionPreference = 'Stop'
function Invoke-RuvueCargo {
    & cargo @args
    if ($LASTEXITCODE -ne 0) { throw "cargo $args failed ($LASTEXITCODE)" }
}

Push-Location (Join-Path $PSScriptRoot '..')
try {
    Invoke-RuvueCargo fmt --all --check
    $dependencies = Invoke-RuvueCargo tree --locked -p ruvue-compiler -p ruvue-runtime --prefix none
    if ($dependencies -match '^(?:ruvue-backend-slint|(?:i-)?slint(?:-[^ ]+)?) ') {
        throw 'The compiler core and runtime must build independently of Slint.'
    }
    Invoke-RuvueCargo test --locked -p ruvue-compiler
    Invoke-RuvueCargo clippy --workspace --all-targets --locked '--' -D warnings
    Invoke-RuvueCargo test --workspace --locked
    if ($Native) {
        Invoke-RuvueCargo test --locked -p ruvue-cli --test cli --test native_examples '--' --ignored --test-threads=1
    }
} finally {
    Pop-Location
}
