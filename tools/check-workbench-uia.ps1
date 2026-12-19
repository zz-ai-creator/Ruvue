# External UI Automation audit of the launched workbench only.
param([Parameter(Mandatory)][string]$Binary)
$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName UIAutomationClient
Add-Type -AssemblyName UIAutomationTypes
$app = Start-Process -FilePath (Resolve-Path -LiteralPath $Binary).Path -WindowStyle Hidden -PassThru
$trace = [Collections.Generic.List[object]]::new()
$dialogPaths = [Collections.Generic.List[object]]::new()
$issues = [Collections.Generic.List[string]]::new()

function Find-WorkbenchNode([string]$Kind, [string]$Label) {
    $app.Refresh()
    if ($app.HasExited) { throw 'Workbench exited early' }
    if ($app.MainWindowHandle -eq [IntPtr]::Zero) { return }
    $window = [Windows.Automation.AutomationElement]::FromHandle($app.MainWindowHandle)
    $filter = [Windows.Automation.AndCondition]::new(
        [Windows.Automation.PropertyCondition]::new([Windows.Automation.AutomationElement]::NameProperty, $Label),
        [Windows.Automation.PropertyCondition]::new([Windows.Automation.AutomationElement]::ControlTypeProperty, [Windows.Automation.ControlType]::$Kind))
    $element = $window.FindFirst([Windows.Automation.TreeScope]::Descendants, $filter)
    if ($element -and $element.Current.ProcessId -eq $app.Id) { return $element }
}
function Wait-WorkbenchNode([string]$Kind, [string]$Label, [switch]$Focused) {
    $clock = [Diagnostics.Stopwatch]::StartNew()
    while ($clock.ElapsedMilliseconds -lt 8000) {
        $element = Find-WorkbenchNode $Kind $Label
        if ($element -and (!$Focused -or $element.Current.HasKeyboardFocus)) {
            $trace.Add(@{ kind=$Kind; label=$Label; focused=$element.Current.HasKeyboardFocus })
            return $element
        }
        Start-Sleep -Milliseconds 30
    }
    throw "Missing $Kind $Label (focus required $Focused)"
}
function Invoke-WorkbenchButton([string]$Label) {
    (Wait-WorkbenchNode Button $Label).GetCurrentPattern([Windows.Automation.InvokePattern]::Pattern).Invoke()
}
function Assert-WorkbenchDialog([string]$Title, [string]$Focus) {
    $button = Wait-WorkbenchNode Button $Focus -Focused
    $dialog = Wait-WorkbenchNode Window $Title
    if (!$dialog.GetCurrentPattern([Windows.Automation.WindowPattern]::Pattern).Current.IsModal) {
        throw "Not modal $Title"
    }
    if (Find-WorkbenchNode Button 'Review') { throw 'Background control exposed during modal' }
    $heading = Wait-WorkbenchNode Text $Title
    $walker = [Windows.Automation.TreeWalker]::ControlViewWalker
    foreach ($node in $button, $heading) {
        $parent = $walker.GetParent($node)
        while ($parent -and $parent.Current.ProcessId -eq $app.Id -and
               $parent.Current.ControlType -ne [Windows.Automation.ControlType]::Window) {
            $parent = $walker.GetParent($parent)
        }
        if (!$parent -or ![Windows.Automation.Automation]::Compare($parent, $dialog)) {
            throw "Wrong dialog ancestor for $($node.Current.Name), expected $Title"
        }
    }
    $dialogPaths.Add(@{ modal=$dialog.Current.Name; button=$button.Current.Name; heading=$heading.Current.Name })
}
function Test-WorkbenchEdit([string]$Label, [string]$Text, [string]$Expected, [string]$Summary) {
    $field = Wait-WorkbenchNode Edit $Label
    $field.SetFocus()
    $field = Wait-WorkbenchNode Edit $Label -Focused
    $field.GetCurrentPattern([Windows.Automation.ValuePattern]::Pattern).SetValue($Text)
    $timer = [Diagnostics.Stopwatch]::StartNew()
    do {
        Start-Sleep -Milliseconds 30
        $value = (Find-WorkbenchNode Edit $Label).GetCurrentPattern([Windows.Automation.ValuePattern]::Pattern).Current.Value
        $matched = $null -ne (Find-WorkbenchNode Text $Summary)
        if ($value -ceq $Expected -and $matched) { break }
    } while ($timer.ElapsedMilliseconds -lt 1500)
    $trace.Add(@{ edit=$Label; attempted=$Text; actual=$value; expected=$Expected; summary=$Summary; matched=$matched })
    if ($value -cne $Expected -or !$matched) { $issues.Add("ValuePattern.SetValue $Label") }
    return $value
}
try {
    $null = Wait-WorkbenchNode Text 'A 0 / 0'
    Invoke-WorkbenchButton 'Add A'
    $null = Wait-WorkbenchNode Text 'A 1 / 2'
    $null = Wait-WorkbenchNode Text 'B 0 / 0'
    foreach ($name in 'Name','Rejected','Read only','Disabled') {
        $field = Wait-WorkbenchNode Edit $name
        $value = $field.GetCurrentPattern([Windows.Automation.ValuePattern]::Pattern)
        if ($field.Current.IsEnabled -ne ($name -ne 'Disabled') -or $value.Current.IsReadOnly -ne ($name -eq 'Read only')) {
            throw "Editor state $name"
        }
    }
    Invoke-WorkbenchButton 'Review'
    Assert-WorkbenchDialog 'Review tasks' 'Confirm'
    if (!(Find-WorkbenchNode Text 'Reviewing ')) { throw 'Missing projected text' }
    Invoke-WorkbenchButton 'Confirm'
    Assert-WorkbenchDialog 'Confirm review' 'Done'
    if (Find-WorkbenchNode Button 'Back') { throw 'Outer dialog still exposed' }
    Invoke-WorkbenchButton 'Done'
    Assert-WorkbenchDialog 'Review tasks' 'Confirm'
    if (Find-WorkbenchNode Button 'Done') { throw 'Inner dialog still exposed' }
    Invoke-WorkbenchButton 'Back'
    $null = Wait-WorkbenchNode Button 'Review' -Focused
    if (Find-WorkbenchNode Button 'Confirm') { throw 'Closed dialog still exposed' }
    $accepted = Test-WorkbenchEdit 'Name' 'Alpha' 'Alpha' 'Title Alpha / rejected 0'
    $null = Test-WorkbenchEdit 'Rejected' 'Beta' $accepted "Title $accepted / rejected 1"
    $null = Test-WorkbenchEdit 'Rejected' 'Gamma' $accepted "Title $accepted / rejected 2"
} catch {
    $issues.Add($_.Exception.Message)
} finally {
    if (!$app.HasExited) {
        $null = $app.CloseMainWindow()
        if (!$app.WaitForExit(3000)) { $app.Kill(); $issues.Add('Shutdown timeout') }
    }
    if ($app.HasExited -and $app.ExitCode -ne 0) { $issues.Add("Exit code $($app.ExitCode)") }
    @{ trace=$trace; dialogPaths=$dialogPaths; issues=$issues } | ConvertTo-Json -Depth 5
}
if ($issues.Count) { exit 1 }
