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
    $dependencies = Invoke-RuvueCargo tree --locked -p ruvue-compiler -p ruvue-runtime -p ruvue-backend-ruvis --all-features --prefix none
    $dependencies += Invoke-RuvueCargo tree --locked -p ruvue-cli --no-default-features --prefix none
    if ($dependencies -match '^(?:ruvue-backend-slint|(?:i-)?slint(?:-[^ ]+)?) ') {
        throw 'The compiler core, runtime and Ruvis adapter must build independently of Slint.'
    }
    $runtime = Invoke-RuvueCargo tree --locked -p ruvue-runtime --all-features --edges normal --prefix none
    if ($runtime -match '^cssparser(?:-color)? ') {
        throw 'Stylesheet parsing must stay in the compiler.'
    }
    Invoke-RuvueCargo test --locked -p ruvue-compiler -p ruvue-backend-ruvis --all-features
    Invoke-RuvueCargo test --locked -p ruvue-cli --no-default-features
    Invoke-RuvueCargo clippy --workspace --all-targets --all-features --locked '--' -D warnings
    Invoke-RuvueCargo test --workspace --locked
    if ($Native) {
        Invoke-RuvueCargo test --locked -p ruvue-cli --test cli --test native_examples '--' --ignored --test-threads=1
    }
} finally {
    Pop-Location
}
