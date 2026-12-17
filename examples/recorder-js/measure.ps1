# PowerShell 7. Time the same preview interaction sequence in fresh processes.
param([ValidateRange(3,31)][int]$Samples=5)
$ErrorActionPreference='Stop'
Push-Location (Join-Path $PSScriptRoot '../..')
$oldOutput=$env:RUVUE_OUTPUT_DIR
$oldCache=$env:RUVUE_CACHE_DIR
try {
    $env:RUVUE_CACHE_DIR="$PWD/target/ruvue"
    $dir="$env:RUVUE_CACHE_DIR/m4"
    $bins=@{}
    $scenario="$PSScriptRoot/smoke.json"
    foreach($engine in 'native','quickjs'){
        $entry=if($engine -eq 'native'){'examples/recorder/Recorder.ruvue'}else{'examples/recorder-js/Recorder.ruvue'}
        $env:RUVUE_OUTPUT_DIR="$dir/$engine"
        $out=& ./target/debug/ruvue test $entry --engine $engine --scenario $scenario --json
        if($LASTEXITCODE -or ($out|ConvertFrom-Json).engine -ne $engine){throw "$out"}
        $bins[$engine]="$dir/$engine/preview-Recorder/Recorder.exe"
    }
    $steps=Get-Content $scenario -Raw|ConvertFrom-Json
    ConvertTo-Json -InputObject ($steps*20) | Set-Content "$dir/steps.json"
    $opts=@{command='test';profile=$true;scenario="$dir/steps.json"}|ConvertTo-Json -Compress
    $data=foreach($i in 1..$Samples){
        $order=@('native','quickjs')
        if($i%2){[array]::Reverse($order)}
        foreach($engine in $order){
            $start=[Diagnostics.ProcessStartInfo]::new($bins[$engine])
            $start.UseShellExecute=$false
            $start.CreateNoWindow=$true
            $start.RedirectStandardOutput=$true
            $start.ArgumentList.Add($opts)
            $start.RedirectStandardInput=$true
            $proc=[Diagnostics.Process]::Start($start)
            try{
                $sample=$proc.StandardOutput.ReadLine() | ConvertFrom-Json
                if($sample.steps -ne 180){throw "Scenario failed for $engine"}
                $proc.Refresh()
                [pscustomobject]@{engine=$engine;run=$i;first_us=$sample.first_us;elapsed_us=$sample.elapsed_us;working_bytes=$proc.WorkingSet64;private_bytes=$proc.PrivateMemorySize64;cpu_ms=$proc.TotalProcessorTime.TotalMilliseconds;binary_bytes=(Get-Item $bins[$engine]).Length}
                $proc.StandardInput.WriteLine()
                $null=$proc.StandardOutput.ReadToEnd()
                $proc.WaitForExit()
                if($proc.ExitCode){throw "Process failure for $engine"}
            } finally {$proc.Dispose()}
        }
    }
    $data|Export-Csv "$dir/samples.csv" -NoTypeInformation
    $data
} finally {
    $env:RUVUE_OUTPUT_DIR=$oldOutput
    $env:RUVUE_CACHE_DIR=$oldCache
    Pop-Location
}
