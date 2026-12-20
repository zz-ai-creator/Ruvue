param([Parameter(Mandatory)][string]$Directory)
$ErrorActionPreference = "Stop"
Add-Type -AssemblyName UIAutomationClient,UIAutomationTypes
$root = (Resolve-Path $Directory).Path
$exe = Join-Path $root "app.exe"
$p = Start-Process -FilePath $exe -WindowStyle Hidden -PassThru -RedirectStandardError (Join-Path $root "stderr.txt")
try {
    $until = [DateTime]::UtcNow.AddSeconds(20)
    do {
        Start-Sleep -Milliseconds 120
        $p.Refresh()
        if ($p.HasExited) { throw "Unexpected exit $($p.ExitCode)" }
    } until (($p.MainWindowHandle -ne 0 -and $p.MainWindowTitle -eq "Counter") -or [DateTime]::UtcNow -gt $until)
    if ($p.MainWindowTitle -ne 'Counter') { throw "Counter window missing" }
    $element = [System.Windows.Automation.AutomationElement]
    $scope = [System.Windows.Automation.TreeScope]::Descendants
    $window = $element::FromHandle($p.MainWindowHandle)
    function Find-CounterElement([string]$name) {
        $filter = [System.Windows.Automation.PropertyCondition]::new($element::NameProperty,$name)
        $window.FindFirst($scope,$filter)
    }
    Start-Sleep -Milliseconds 550
    $button = Find-CounterElement "Increment"
    $accessible = $null -ne $button
    $invoked = $false
    if ($root.EndsWith('no-accessibility')) {
        if ($accessible) { throw 'Unexpected native accessibility tree' }
    } else {
        if (!$accessible) { throw 'Increment not in UIA tree' }
        $pattern = $button.GetCurrentPattern([System.Windows.Automation.InvokePattern]::Pattern)
        $pattern.Invoke()
        for ($i=0; $i -lt 50; $i++) {
            Start-Sleep -Milliseconds 100
            if ($null -ne (Find-CounterElement "Value: 1")) { $invoked = $true; break }
        }
        if (!$invoked) { throw 'Increment did not update value' }
    }
    if (!$p.CloseMainWindow() -or !$p.WaitForExit(8000) -or $p.ExitCode -ne 0) { throw "Counter close failed" }
    [PSCustomObject]@{accessible=$accessible; invoked=$invoked; exitCode=$p.ExitCode} | ConvertTo-Json | Tee-Object -FilePath (Join-Path $root "window.json")
} finally {
    if (!$p.HasExited) { Stop-Process -Id $p.Id }
}
