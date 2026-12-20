param([Parameter(Mandatory)][string]$Binary,[int]$Count=60)
$ErrorActionPreference='Stop'
Add-Type -AssemblyName UIAutomationClient
Add-Type -AssemblyName UIAutomationTypes
$dir=Join-Path $PSScriptRoot '../../target/m40'
New-Item -ItemType Directory -Path $dir -Force | Out-Null
function Wait-ProbeValue([int]$Value) {
    $watch=[Diagnostics.Stopwatch]::StartNew()
    $condition=[Windows.Automation.PropertyCondition]::new([Windows.Automation.AutomationElement]::NameProperty,"Probe value $Value")
    do {
        $child.Refresh()
        if ($child.HasExited) {throw "Unexpected exit $log"}
        if ($child.MainWindowHandle -ne [IntPtr]::Zero) {
            $window=[Windows.Automation.AutomationElement]::FromHandle($child.MainWindowHandle)
            $node=$window.FindFirst([Windows.Automation.TreeScope]::Descendants,$condition)
            if ($node -and $node.Current.ProcessId -eq $child.Id) {return $node}
        }
        Start-Sleep -Milliseconds 1
    } while ($watch.ElapsedMilliseconds -lt 5000)
    throw "Timeout at $Value in $log"
}
$old=$env:RUVUE_FRAME_TRACE
try {
    $run=0
    foreach ($mode in 0,1,1,0) {
        $run++
        $env:RUVUE_FRAME_TRACE="$mode"
        $log=Join-Path $dir "run-$run.log"
        $child=Start-Process -FilePath $Binary -PassThru -WindowStyle Hidden -RedirectStandardError $log
        try {
            $node=Wait-ProbeValue 0
            $samples=foreach ($i in 1..($Count+5)) {
                $action=$node.GetCurrentPattern([Windows.Automation.InvokePattern]::Pattern)
                $watch=[Diagnostics.Stopwatch]::StartNew()
                $action.Invoke()
                $node=Wait-ProbeValue $i
                $elapsed=$watch.Elapsed.TotalMilliseconds
                [pscustomobject]@{run=$run;mode=$mode;index=$i;ms=$elapsed;rss=$child.WorkingSet64;private=$child.PrivateMemorySize64}
            }
            $samples | Export-Csv (Join-Path $dir "run-$run.csv") -NoTypeInformation
        } finally {
            if (!$child.HasExited) {
                $null=$child.CloseMainWindow()
                if (!$child.WaitForExit(5000)) { $child.Kill() }
            }
            $child.Dispose()
        }
    }
} finally { $env:RUVUE_FRAME_TRACE=$old }
