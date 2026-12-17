# Run from any directory with PowerShell 7.
param([switch]$Native, [switch]$WebParity)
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
    if ($WebParity) {
        Invoke-RuvueCargo test --locked -p ruvue-cli --no-default-features --test ruvis --test ruvis_visual '--' --include-ignored --test-threads=1
        Invoke-RuvueCargo build --locked -p ruvue-cli --no-default-features
        $metadata = Invoke-RuvueCargo metadata --locked --no-deps --format-version 1 | ConvertFrom-Json
        $binary = if ($IsWindows) { 'ruvue.exe' } else { 'ruvue' }
        $cli = Join-Path $metadata.target_directory 'debug' $binary
        & python tools/test_css_parity.py
        if ($LASTEXITCODE -ne 0) { throw "Web reference stability test failed ($LASTEXITCODE)" }
        & python tools/css-parity.py --cli $cli --inline-widths
        $widthStatus = $LASTEXITCODE
        & python tools/css-parity.py --cli $cli
        if ($widthStatus -ne 0 -or $LASTEXITCODE -ne 0) {
            throw "Web parity failed (intrinsic layout $widthStatus, CSS $LASTEXITCODE)"
        }
    }
    if ($Native) {
        Invoke-RuvueCargo test --locked -p ruvue-cli --test cli --test native_examples '--' --ignored --test-threads=1
    }
} finally {
    Pop-Location
}
