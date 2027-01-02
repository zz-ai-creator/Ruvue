param([string]$Binary, [int]$Cycles=0, [switch]$Benchmark, [switch]$ShellTest)
$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName UIAutomationClient
Add-Type -AssemblyName UIAutomationTypes
Add-Type @"
using System;
using System.Text;
using System.Runtime.InteropServices;
public static class Client {
    [DllImport("user32")] public static extern bool SetWindowPos(IntPtr h,IntPtr a,int x,int y,int w,int b,int f);
    [DllImport("user32")] public static extern bool SetForegroundWindow(IntPtr h);
    [DllImport("user32")] public static extern bool ShowWindowAsync(IntPtr h,int mode);
    [DllImport("user32")] public static extern bool IsWindowVisible(IntPtr h);
    [DllImport("user32")] public static extern bool IsIconic(IntPtr h);
    [DllImport("user32")] public static extern bool IsZoomed(IntPtr h);
    [DllImport("user32",EntryPoint="GetWindowLongW")] static extern int GetWindowLong(IntPtr h,int index);
    public static bool Resizable(IntPtr h){return (GetWindowLong(h,-16)&0x40000)!=0;}
    [StructLayout(LayoutKind.Sequential)] struct Gui {
        public int size,flags;
        public IntPtr active,focus,capture,menu,move,caret;
        public int l,t,r,b;
    }
    [DllImport("user32")] static extern bool GetGUIThreadInfo(int thread,ref Gui state);
    public static bool Menu(IntPtr h) {
        int pid;
        Gui g=new Gui();g.size=Marshal.SizeOf(typeof(Gui));
        return GetGUIThreadInfo(GetWindowThreadProcessId(h,out pid),ref g) && (g.flags & 4)!=0 && g.menu==h;
    }
    delegate bool Visit(IntPtr h,IntPtr arg);
    [DllImport("user32")] static extern bool EnumWindows(Visit v,IntPtr arg);
    [DllImport("user32")] static extern int GetWindowThreadProcessId(IntPtr h,out int pid);
    [DllImport("user32",CharSet=CharSet.Unicode)] static extern int GetWindowText(IntPtr h,StringBuilder text,int n);
    [DllImport("user32")] public static extern bool IsWindowEnabled(IntPtr h);
    [DllImport("user32")] public static extern bool IsWindow(IntPtr h);
    [DllImport("user32")] public static extern bool PostMessage(IntPtr h,int msg,int w,int l);
    [DllImport("user32")] static extern bool GetClientRect(IntPtr h,[Out]int[] rect);
    [DllImport("user32")] public static extern int GetDpiForWindow(IntPtr h);
    [DllImport("user32")] public static extern IntPtr SetThreadDpiAwarenessContext(IntPtr ctx);
    [DllImport("user32")] static extern bool GetWindowRect(IntPtr h,[Out]int[] rect);
    public static bool Frame(IntPtr h,int x,int y){
        var r=new int[4];
        if(!GetWindowRect(h,r)) return false;
        var scale=GetDpiForWindow(h)/96.0;
        return Math.Abs(r[0]-x*scale)<=0.5 && Math.Abs(r[1]-y*scale)<=0.5 &&
            Math.Abs(r[2]-r[0]-520*scale)<=0.5 && Math.Abs(r[3]-r[1]-500*scale)<=0.5;
    }
    public static string Size(IntPtr h){
        int[] rect=new int[4];GetClientRect(h,rect);return rect[2]+"x"+rect[3];
    }
    public static string Title(IntPtr h){
        var text=new StringBuilder(512);GetWindowText(h,text,512);return text.ToString();
    }
    public static IntPtr Find(int id,string title){
        var win=IntPtr.Zero;
        EnumWindows(delegate(IntPtr h,IntPtr a){int pid;GetWindowThreadProcessId(h,out pid);
            if(pid==id && Title(h)==title){win=h;return false;}return true;
        },IntPtr.Zero);return win;
    }
}
"@
[void][Client]::SetThreadDpiAwarenessContext([IntPtr](-4))
function Wait-Condition($Check,$Label){
    $clock=[Diagnostics.Stopwatch]::StartNew()
    while(-not (& $Check)){
        if($app.HasExited -or $clock.ElapsedMilliseconds -gt 10000){throw "Timeout $Label exit=$($app.ExitCode)"}
        Start-Sleep -Milliseconds 20
    }
}
function Find-Client($Name){
    Wait-Condition { [Client]::Find($app.Id,$Name) -ne [IntPtr]::Zero } $Name
    $win=[Client]::Find($app.Id,$Name)
    Wait-Condition { $null -ne (Find-Button $win 'Count') } "mounted $Name"
    if($Name -eq "Windows lab"){ $x=10 }elseif($Name -eq "Independent"){ $x=1260 }else{ $x=650 }
    [void][Client]::SetWindowPos($win,[IntPtr]::Zero,$x,20,0,0,21)
    Start-Sleep -Milliseconds 120
    return $win
}
function Find-Button($Win,$Name){
    try {
        $root=[Windows.Automation.AutomationElement]::FromHandle($Win)
        $filter=[Windows.Automation.PropertyCondition]::new([Windows.Automation.AutomationElement]::NameProperty,$Name)
        $walker=[Windows.Automation.TreeWalker]::RawViewWalker
        foreach($found in $root.FindAll([Windows.Automation.TreeScope]::Descendants,$filter)){
            $p=$found
            while($p -and !$p.Current.NativeWindowHandle){$p=$walker.GetParent($p)}
            if($p -and $p.Current.NativeWindowHandle -eq $Win.ToInt32()){return $found}
        }
    } catch {return $null}
}
function Invoke-Control($Win,$Name,$Expected){

    if(![Client]::IsWindowEnabled($Win)){throw "disabled $Win"}
    [void][Client]::SetForegroundWindow($Win)
    Start-Sleep -Milliseconds 120
    $node=Find-Button $Win $Name
    if(!$node){throw "missing $Name"}
    $node.GetCurrentPattern([Windows.Automation.InvokePattern]::Pattern).Invoke()
    if($Expected){
        try{Wait-Condition { [Client]::Title($Win) -cmatch "^$Expected`$" } $Expected}
        catch{throw "$Name expected $Expected got $([Client]::Title($Win))"}
        Write-Output "$Name => $([Client]::Title($Win))"
    } else {Start-Sleep -Milliseconds 160}
}
function Test-Observation($Win,$Prefix,$Flags){
    $size=[Client]::Size($Win)
    $scale=([Client]::GetDpiForWindow($Win)/96).ToString([Globalization.CultureInfo]::InvariantCulture)
    $value="$size@$([regex]::Escape($scale)) [1-9][0-9]* $Flags"
    Invoke-Control $Win Observe "$Prefix $value"
}
$launch=[Diagnostics.Stopwatch]::StartNew()
$app=Start-Process -FilePath $Binary -PassThru -WindowStyle Normal
try{
    [void]$app.Handle
    if($Benchmark){
        $wins=@()
        $value=0
        foreach($count in 1,4,10){
            while($wins.Count -lt $count){
                $name='Windows lab'
                if($wins.Count){
                    $name='Independent'
                    (Find-Button $wins[0] Independent).GetCurrentPattern([Windows.Automation.InvokePattern]::Pattern).Invoke()
                }
                Wait-Condition { [Client]::Find($app.Id,$name) -ne [IntPtr]::Zero } $name
                $handle=[Client]::Find($app.Id,$name)
                Wait-Condition { $null -ne (Find-Button $handle "Live $value") } "mounted $handle"
                $wins+=$handle
                $mount=$launch.Elapsed.TotalMilliseconds
                # Give the next independent window an unambiguous title lookup.
                (Find-Button $handle Count).GetCurrentPattern([Windows.Automation.InvokePattern]::Pattern).Invoke()
                Wait-Condition { [Client]::Title($handle) -eq 'Count 1' } rename
            }
            $burst=(Find-Button $wins[0] Burst).GetCurrentPattern([Windows.Automation.InvokePattern]::Pattern)
            $samples=foreach($trial in 1..5){
                $value+=10000
                $clock=[Diagnostics.Stopwatch]::StartNew()
                $burst.Invoke()
                foreach($win in $wins){
                    Wait-Condition { $null -ne (Find-Button $win "Live $value") } "subscriber $win $value"
                }
                $clock.Elapsed.TotalMilliseconds
            }
            $scan=[Diagnostics.Stopwatch]::StartNew()
            foreach($win in $wins){
                if(!(Find-Button $win "Live $value")){throw "unstable subscriber $win"}
            }
            $scan.Stop()
            $app.Refresh()
            $cpu=$app.TotalProcessorTime
            Start-Sleep -Milliseconds 1000
            $app.Refresh()
            [pscustomobject]@{windows=$count;stageMountMs=$mount;burstMs=$samples;readbackMs=$scan.Elapsed.TotalMilliseconds;privateBytes=$app.PrivateMemorySize64;workingSet=$app.WorkingSet64;peakWorkingSet=$app.PeakWorkingSet64;idleCpuMs=($app.TotalProcessorTime-$cpu).TotalMilliseconds} | ConvertTo-Json -Compress
            $launch.Restart()
        }
        (Find-Button $wins[0] Quit).GetCurrentPattern([Windows.Automation.InvokePattern]::Pattern).Invoke()
        if(!$app.WaitForExit(10000) -or $app.ExitCode -ne 0){throw "benchmark exit $($app.ExitCode)"}
        return
    }
    $a=Find-Client 'Windows lab'
    if($ShellTest){
        Invoke-Control $a Theme 'Dark (true|false)'
        Invoke-Control $a Independent
        $b=Find-Client Independent
        Invoke-Control $a Receive 'Events Ready w1'
        Invoke-Control $a Tray
        Invoke-Control $a Receive 'Events Tray [1-9][0-9]*'
        $icon=[int]([Client]::Title($a).Split(' ')[2])
        # Inject only the notification-area callback. Creation and deletion use Explorer.
        if(![Client]::PostMessage($a,0x8317,$icon,0x202)){throw 'tray left'}
        Invoke-Control $a Receive "Events Click $icon"
        if(![Client]::PostMessage($a,0x8317,$icon,0x205)){throw 'tray right'}
        Wait-Condition { [Client]::Menu($a) } context
        [void][Client]::PostMessage($a,0x100,0x1b,0)
        Wait-Condition { ![Client]::Menu($a) } dismiss
        Invoke-Control $a Receive 'Events Menu 0'
        Invoke-Control $a Popup
        Wait-Condition { [Client]::Menu($a) } popup
        $clock=[Diagnostics.Stopwatch]::StartNew()
        Wait-Condition { [Client]::Title($b) -eq 'Peer active' -or ![Client]::Menu($a) } sibling
        Write-Output "peer after $($clock.ElapsedMilliseconds) title $([Client]::Title($b)) active $([Client]::Menu($a))"
        if(![Client]::Menu($a) -or [Client]::Title($b) -ne 'Peer active'){Invoke-Control $a Receive;throw 'menu dismissed before sibling updated'}
        [void][Client]::PostMessage($a,0x100,0x28,0)
        [void][Client]::PostMessage($a,0x100,0x0d,0)
        Wait-Condition { ![Client]::Menu($a) } selected
        Invoke-Control $a Receive 'Events Menu 7'
        Invoke-Control $a Tray
        Invoke-Control $a Receive "Events Removed $icon"
        Invoke-Control $a Tray
        Invoke-Control $a Receive 'Events Tray [1-9][0-9]*'
        Invoke-Control $a Popup
        Wait-Condition { [Client]::Menu($a) } popupExit
        if(![Client]::PostMessage($a,16,0,0)){throw 'close owner'}
        Wait-Condition { ![Client]::IsWindow($a) } retired
        Invoke-Control $b Quit
        if(!$app.WaitForExit(10000) -or $app.ExitCode -ne 0){throw "shell exit $($app.ExitCode)"}
        Write-Output 'SHELL PASS'
        return
    }
    Test-Observation $a 'w0 - ' 'false false'
    $enabled='true'
    Invoke-Control $a Query "Query $enabled"
    Start-Sleep -Milliseconds 100
    Invoke-Control $a Receive 'Events Snapshot'
    Invoke-Control $a Frame 'Frame -?[0-9]+ -?[0-9]+'
    $coords=[Client]::Title($a).Split(' ')
    Wait-Condition { [Client]::Frame($a,$coords[1],$coords[2]) } frame
    Invoke-Control $a Query "Query $enabled"
    Invoke-Control $a Receive 'Events Snapshot'
    Invoke-Control $a Display "Display $($coords[1]) $($coords[2]) 520 500 [1-9][0-9]*"
    Invoke-Control $a Count 'Count 1'
    $previous=[Client]::Size($a)
    Invoke-Control $a Resize
    Wait-Condition { [Client]::Size($a) -ne $previous } resize
    Test-Observation $a 'w0 - ' 'false false'
    $app.Refresh()
    $base=$app.PrivateMemorySize64
    Invoke-Control $a Child
    $b=Find-Client Child
    Test-Observation $b 'w1 w0 Child' 'true false'
    Invoke-Control $a Receive 'Events Ready w1'
    if(Find-Button $a Shared){throw 'unexpected child view in opener'}
    Invoke-Control $a 'Control child' 'Control 1'
    Wait-Condition { ![Client]::IsWindowVisible($b) } hide
    Invoke-Control $a 'Control child' 'Control 2'
    Wait-Condition { [Client]::IsWindowVisible($b) } show
    Invoke-Control $a 'Control child' 'Control 3'
    Wait-Condition { [Client]::IsZoomed($b) } maximize
    Invoke-Control $a 'Control child' 'Control 4'
    Wait-Condition { [Client]::IsIconic($b) } minimizeMaximized
    Invoke-Control $a 'Control child' 'Control 5'
    Wait-Condition { ![Client]::IsIconic($b) -and [Client]::IsZoomed($b) } restoreMaximized
    Invoke-Control $a 'Control child' 'Control 6'
    Wait-Condition { ![Client]::IsZoomed($b) } unmaximize
    Invoke-Control $a 'Control child' 'Control 7'
    Wait-Condition { [Client]::IsIconic($b) } minimize
    Invoke-Control $a 'Control child' 'Control 8'
    Wait-Condition { ![Client]::IsIconic($b) } restore
    Invoke-Control $a 'Control child' 'Control 9'
    Wait-Condition { ![Client]::Resizable($b) } fixed
    Invoke-Control $a 'Control child' 'Control 0'
    Wait-Condition { [Client]::Resizable($b) } resizable
    Invoke-Control $b Count 'Count 1'
    Invoke-Control $a Count 'Count 2'
    Invoke-Control $a Send 'Sent true'
    Invoke-Control $b Receive 'Events w0 Hello'
    Invoke-Control $b Send 'Sent true'
    Invoke-Control $a Receive 'Events w1 Hello'
    Invoke-Control $b Guard "Guard $enabled"
    if(![Client]::PostMessage($b,16,0,0)){throw 'WM_CLOSE'}
    Start-Sleep -Milliseconds 150
    Invoke-Control $b Receive 'Events Closing'
    Invoke-Control $b Keep 'Resolved true'
    Invoke-Control $b Request
    Invoke-Control $b Receive 'Events Closing'
    Invoke-Control $b Approve
    Wait-Condition { ![Client]::IsWindow($b) } closed
    Invoke-Control $a Receive 'Events Closed w1'
    Invoke-Control $a Send 'Sent false'
    Invoke-Control $a Modal
    $m=Find-Client Modal
    Wait-Condition { ![Client]::IsWindowEnabled($a) } blocked
    Test-Observation $m 'w2 w0 Modal' 'true true'
    Invoke-Control $m Close
    Wait-Condition { [Client]::IsWindowEnabled($a) } restored
    Invoke-Control $a Independent
    $i=Find-Client Independent
    Test-Observation $i 'w3 w0 Independent' 'false false'
    Invoke-Control $a Child
    $b=Find-Client Child
    if(Find-Button $a Shared){throw 'unexpected child view in opener'}
    Invoke-Control $b Count 'Count 1'
    Invoke-Control $b Child
    $c=Find-Client Child
    Test-Observation $c 'w5 w4 Child' 'true false'
    foreach($n in 1,2){
        Invoke-Control $a Panel
        Wait-Condition { [Client]::Find($app.Id,'Panel') -ne [IntPtr]::Zero } panel
        $panel=[Client]::Find($app.Id,'Panel')
        Wait-Condition { $null -ne (Find-Button $panel Shared) } panel_ready
        if(Find-Button $panel Count){throw 'opener controls leaked into panel'}
        Invoke-Control $panel Shared "Shared $n"
        foreach($subscriber in @($a,$b,$c,$i)){
            Wait-Condition { $null -ne (Find-Button $subscriber "Live $n") } "signal $n"
        }
        Invoke-Control $panel Dismiss
        Wait-Condition { ![Client]::IsWindow($panel) } panel_closed
    }
    $app.Refresh()
    $peak=$app.PrivateMemorySize64
    Invoke-Control $a Close
    Wait-Condition { ![Client]::IsWindow($a) -and ![Client]::IsWindow($b) -and ![Client]::IsWindow($c) } cascade
    Invoke-Control $i Count 'Count 1'
    Invoke-Control $i Send 'Sent false'
    $app.Refresh()
    Write-Output "private bytes root/four/survivor $base $peak $($app.PrivateMemorySize64)"
    Invoke-Control $i Guard 'Guard true'
    [void][Client]::ShowWindowAsync($i,0)
    Wait-Condition { ![Client]::IsWindowVisible($i) } hidden
    if(![Client]::PostMessage($i,16,0,0)){throw 'hidden WM_CLOSE'}
    Start-Sleep -Milliseconds 250
    [void][Client]::ShowWindowAsync($i,5)
    Wait-Condition { [Client]::IsWindowVisible($i) } visible
    Invoke-Control $i Receive 'Events Closing'
    Invoke-Control $i Keep 'Resolved true'
    for($j=0;$j -lt $Cycles;$j++){
        $node=Find-Button $i Child
        $timer=[Diagnostics.Stopwatch]::StartNew()
        $node.GetCurrentPattern([Windows.Automation.InvokePattern]::Pattern).Invoke()
        Wait-Condition { [Client]::Find($app.Id,'Child') -ne [IntPtr]::Zero } child
        $child=[Client]::Find($app.Id,'Child')
        Wait-Condition { $null -ne (Find-Button $child Count) } ready
        $timer.Stop()
        Invoke-Control $child Close
        Wait-Condition { ![Client]::IsWindow($child) } release
        # The previous title can also match the pattern before this invoke completes.
        $prior=[regex]::Escape([Client]::Title($i))
        Invoke-Control $i Receive ("(?!$prior`$)" + 'Events Ready (w[0-9]+)/Closed \1')
        $app.Refresh()
        Write-Output "cycle $j $($timer.Elapsed.TotalMilliseconds) $($app.PrivateMemorySize64)"
    }
    Invoke-Control $i Quit
    Start-Sleep -Milliseconds 200
    Invoke-Control $i Receive 'Events Closing'
    Invoke-Control $i Keep 'Resolved true'
    Invoke-Control $i Quit
    Start-Sleep -Milliseconds 200
    Invoke-Control $i Receive 'Events Closing'
    Invoke-Control $i Approve
    if(!$app.WaitForExit(10000) -or $app.ExitCode -ne 0){throw "exit $($app.ExitCode)"}
    Write-Output 'PASS'
}finally{if(!$app.HasExited){$app.Kill()}}
