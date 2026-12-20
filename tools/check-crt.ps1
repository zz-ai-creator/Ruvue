# Run in a clean MSVC developer shell with dumpbin on PATH and default dynamic CRT.
param(
    [Parameter(Mandatory)] [string]$Cli,
    [Parameter(Mandatory)] [string]$Project,
    [string]$Dumpbin = "dumpbin.exe",
    [switch]$DynamicView
)
$ErrorActionPreference = "Stop"
$Cli = (Resolve-Path $Cli).Path
$previousTrace = $env:RUVUE_STARTUP_TRACE
Push-Location $Project
try {
    $viewHash = $null
    foreach ($profile in "--size", "--release") {
        $keys = @{}
        foreach ($crt in "default", "static", "default") {
            $options = @($profile)
            if ($DynamicView) { $options += "--dynamic-view" }
            if ($crt -eq "static") { $options += "--static-crt" }
            $result = & $Cli build @options --json | ConvertFrom-Json
            if ($LASTEXITCODE -or !$result.ok) { throw ($result.diagnostics | ConvertTo-Json) }
            $exe = $result.executable
            if ($result.hostCache.staticCrtRequested -ne ($crt -eq "static")) { throw "Incorrect CRT metadata" }
            $viewBytes = 0
            if ($DynamicView) {
                $view = [IO.Path]::ChangeExtension($exe, "rvui")
                if ($result.viewFormat -notmatch "^rvui-binary-v[234]$" -or $result.view -ne $view) { throw "Expected paired RVUI file" }
                $viewBytes = (Get-Item -LiteralPath $view).Length
                $reader = [IO.BinaryReader]::new([IO.File]::OpenRead($view))
                try {
                    if ([Text.Encoding]::ASCII.GetString($reader.ReadBytes(4)) -ne "RVUI" -or
                        "rvui-binary-v$($reader.ReadUInt16())" -ne $result.viewFormat -or $reader.ReadUInt16() -ne 0 -or
                        $reader.ReadUInt32() -ne $viewBytes) { throw "Invalid RVUI header" }
                } finally { $reader.Dispose() }
                $hash = (Get-FileHash -LiteralPath $view).Hash
                if ($viewHash -and $hash -ne $viewHash) { throw "CRT or profile changed the view document" }
                $viewHash = $hash
            } elseif ($result.execution -ne "static-rust" -or $result.view) {
                throw "Expected a static Rust view"
            }
            $imports = & $Dumpbin /nologo /dependents $exe
            if ($LASTEXITCODE) { throw "Cannot inspect $exe" }
            $dynamic = [bool]($imports -match 'VCRUNTIME140.*\.dll')
            if ($dynamic -ne ($crt -eq "default")) { throw "Unexpected CRT in $exe" }
            if ($crt -eq "static" -and ($imports -match '^\s*(ucrtbase|api-ms-win-crt-.*)\.dll\s*$')) {
                throw "Unexpected UCRT import in $exe"
            }
            if ($keys.ContainsKey($crt)) {
                if (!$result.cached -or $keys[$crt] -ne $result.hostCache.key) { throw "Cache miss on return" }
                continue
            }
            if ($keys.ContainsValue($result.hostCache.key)) { throw "Shared CRT cache" }
            $keys[$crt] = $result.hostCache.key
            $env:RUVUE_STARTUP_TRACE = Join-Path ([IO.Path]::GetTempPath()) ("ruvue-" + [guid]::NewGuid() + ".txt")
            $proc = Start-Process -FilePath $exe -PassThru -WindowStyle Hidden
            try {
                for ($i=0; $i -lt 150 -and !$proc.HasExited; $i++) {
                    $proc.Refresh()
                    if ($proc.MainWindowHandle -and (Test-Path $env:RUVUE_STARTUP_TRACE) -and
                        (Select-String -Quiet -Path $env:RUVUE_STARTUP_TRACE -Pattern '^first_present_ns=[1-9]')) { break }
                    Start-Sleep -Milliseconds 100
                }
                if ($proc.HasExited -or $i -eq 150) { throw "No window or first frame for $exe" }
                [pscustomobject]@{
                    Profile=$profile
                    CRT=$crt
                    ViewBytes=$viewBytes
                    Executable=$exe
                    Bytes=(Get-Item $exe).Length
                    VCRuntime=$dynamic
                    Trace=$env:RUVUE_STARTUP_TRACE
                }
            } finally {
                if (!$proc.HasExited) {
                    $null = $proc.CloseMainWindow()
                    if (!$proc.WaitForExit(3000)) { $proc.Kill() }
                }
            }
        }
    }
} finally {
    Pop-Location
    $env:RUVUE_STARTUP_TRACE = $previousTrace
}
