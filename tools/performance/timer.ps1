# Windows PowerShell 5.1, UI Automation client. Drive only the child window.
param([Parameter(Mandatory)][string]$Binary)
$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName UIAutomationClient
Add-Type -AssemblyName UIAutomationTypes
$process = Start-Process -FilePath (Resolve-Path -LiteralPath $Binary).Path -WindowStyle Normal -PassThru
function Wait-TimerControl([string]$Name) {
    $timeout = [Diagnostics.Stopwatch]::StartNew()
    while ($timeout.ElapsedMilliseconds -lt 8000) {
        $process.Refresh()
        if ($process.HasExited) { throw "Timer application exited early" }
        if ($process.MainWindowHandle -ne [IntPtr]::Zero) {
            $window = [Windows.Automation.AutomationElement]::FromHandle($process.MainWindowHandle)
            $condition = [Windows.Automation.PropertyCondition]::new(
                [Windows.Automation.AutomationElement]::NameProperty, $Name)
            $node = $window.FindFirst([Windows.Automation.TreeScope]::Descendants, $condition)
            if ($node -and $node.Current.ProcessId -eq $process.Id) { return $node }
        }
        Start-Sleep -Milliseconds 25
    }
    throw "Timed out waiting for $Name"
}
function Invoke-TimerAction($Node) {
    $pattern = $Node.GetCurrentPattern([Windows.Automation.InvokePattern]::Pattern)
    $pattern.Invoke()
}
try {
    $button = Wait-TimerControl 'Start'
    $clock = [Diagnostics.Stopwatch]::StartNew()
    Invoke-TimerAction $button
    $null = Wait-TimerControl 'Waiting'
    $elapsed = Wait-TimerControl 'Elapsed'
    $observed = $clock.ElapsedMilliseconds
    if ($observed -lt 490) { throw "Timer fired early" }
    Invoke-TimerAction $elapsed
    $null = Wait-TimerControl 'Reset'
    [pscustomobject]@{ok=$true; requestedMs=500; observedMs=$observed} | ConvertTo-Json -Compress
} finally {
    if (!$process.HasExited) {
        $null = $process.CloseMainWindow()
        if (!$process.WaitForExit(3000)) { $process.Kill() }
    }
    $process.Dispose()
}
