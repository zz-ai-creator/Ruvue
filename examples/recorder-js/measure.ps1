# Measure fresh software preview processes after compilation.
param([ValidateRange(3,31)][int]$Samples=5)
$ErrorActionPreference='Stop'
Push-Location (Join-Path $PSScriptRoot '../..')
try {
    $scenario=(Resolve-Path "$PSScriptRoot/smoke.json").Path
    $options=@{command='test';scenario=$scenario} | ConvertTo-Json -Compress
    foreach($engine in 'quickjs','v8'){
        $build=& ./target/debug/ruvue test examples/recorder-js/Recorder.ruvue --engine $engine --scenario $scenario --json | ConvertFrom-Json
        if($LASTEXITCODE -or !$build.ok){throw "Build failed for $engine"}
        foreach($i in 1..$Samples){
            $timer=[Diagnostics.Stopwatch]::StartNew()
            $result=& $build.executable $options | ConvertFrom-Json
            $timer.Stop()
            if($LASTEXITCODE -or !$result.steps -or $result.steps.ok -contains $false){throw "Scenario failed for $engine"}
            [pscustomobject]@{engine=$engine;run=$i;process_ms=$timer.Elapsed.TotalMilliseconds;binary_bytes=(Get-Item $build.executable).Length}
        }
    }
} finally { Pop-Location }
