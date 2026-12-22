# Dedicated Windows visual gate. Run from any directory with PowerShell 7.
$ErrorActionPreference = 'Stop'
Push-Location (Join-Path $PSScriptRoot '..')
try {
    $python = Join-Path $PWD 'target/visual-env/Scripts/python.exe'
    if (-not (Test-Path -LiteralPath $python)) {
        python -m venv target/visual-env
        if ($LASTEXITCODE) { throw 'Could not create visual test environment' }
    }
    & $python -I -m pip install --disable-pip-version-check --only-binary=:all: -r tools/visual-requirements.txt
    if ($LASTEXITCODE) { throw 'Could not install pinned visual dependencies' }
    & $python -I -X utf8 tools/test_browser_defaults.py
    if ($LASTEXITCODE) { throw 'Visual regression checks failed' }
    npm --prefix editors/vscode test
    if ($LASTEXITCODE) { throw 'Preview unit tests failed' }
    npm --prefix editors/vscode run build
    if ($LASTEXITCODE) { throw 'Extension bundle build failed' }
    cargo build --locked -p ruvue-cli
    if ($LASTEXITCODE) { throw 'Ruvue build failed' }
    $metadata = cargo metadata --locked --no-deps --format-version 1 | ConvertFrom-Json
    if ($LASTEXITCODE) { throw 'Cargo metadata failed' }
    $cli = Join-Path $metadata.target_directory 'debug/ruvue.exe'
    & $python -I -X utf8 tools/browser-defaults.py --cli $cli --check --strict
    if ($LASTEXITCODE) { throw 'Chrome visual regression failed' }
} finally {
    Pop-Location
}
