param([Parameter(Mandatory)][string]$Binary)
$ErrorActionPreference = 'Stop'
. (Join-Path $PSScriptRoot '../watch-job.ps1')
$root = (Resolve-Path (Join-Path $PSScriptRoot '../..')).Path
$folder = Join-Path $root ('target/motion-watch-' + [guid]::NewGuid().ToString('N'))
New-Item -ItemType Directory -Path $folder | Out-Null
$source = Join-Path $folder 'App.rv'
$log = Join-Path $folder 'watch.log'
$env:RUVUE_WATCH_AUDIT = '1'
$env:RUVUE_MOTION_AUDIT = '1'
$original = [IO.File]::ReadAllText((Join-Path $root 'examples/motion/App.rv'))
[IO.File]::WriteAllText($source, $original)
function Wait-MotionLog([string]$Pattern, [int]$Count) {
    $timer = [Diagnostics.Stopwatch]::StartNew()
    while (!$cliProcess.HasExited -and $timer.Elapsed.TotalSeconds -lt 45) {
        $items = @(Select-String -LiteralPath $log -Pattern $Pattern)
        if ($items.Count -ge $Count) { return $items[-1].Line }
        Start-Sleep -Milliseconds 100
    }
    throw "Missing $Pattern in $log"
}
$cliProcess = Start-Process -FilePath (Resolve-Path $Binary).Path -WindowStyle Hidden `
    -ArgumentList ('run "' + $source + '" --watch') -PassThru -RedirectStandardError $log
$process = $null
$job = $null
try {
    $deadline = [DateTime]::Now.AddMinutes(4)
    do {
        Start-Sleep -Milliseconds 150
        $child = Get-CimInstance Win32_Process -Filter "ParentProcessId=$($cliProcess.Id)" |
            Where-Object { $_.Name -eq "app.exe" } | Select-Object -First 1
    } until ($cliProcess.HasExited -or $child -or [DateTime]::Now -gt $deadline)
    if (!$child) { throw "Missing host. See $log" }
    $process = Get-Process -Id $child.ProcessId
    $first = Wait-MotionLog 'motion name=spin ' 1
    Start-Sleep -Milliseconds 600
    $job = [WatchJob]::new()
    $job.Attach($cliProcess)
    $job.Attach($process)
    $identity = Get-WatchIdentity
    [IO.File]::WriteAllText($source, $original.Replace('1turn','xyz'))
    Wait-MotionLog 'Unsupported keyframe|RV9001' 1 | Out-Null
    [IO.File]::WriteAllText($source, $original.Replace('1turn','2turn'))
    $same = [regex]::Escape(($first -split ' elapsed_ns=')[0])
    $second = Wait-MotionLog $same 2
    if ($second -notmatch 'elapsed_ns=(\d+)' -or [long]$Matches[1] -lt 500000000) { throw "Lost timeline $second" }
    [IO.File]::WriteAllText($source, $original.Replace('spin 1s linear infinite','none'))
    Wait-MotionLog 'motion removed=.*sampled=false' 1 | Out-Null
    if ((Get-WatchIdentity) -ne $identity) { throw "Unexpected build, child process or restart in $log" }
    [pscustomobject]@{identity=$identity; first=$first; second=$second; log=$log} | ConvertTo-Json
} finally {
    if ($job) { $job.Dispose() }
    if ($process) {
        if (!$process.HasExited) { $null=$process.CloseMainWindow(); if (!$process.WaitForExit(3000)) { $process.Kill() } }
        $process.Dispose()
    }
    if (!$cliProcess.WaitForExit(3000)) { $cliProcess.Kill() }
    $cliProcess.Dispose()
}
