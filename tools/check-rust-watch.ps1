# Run in Windows PowerShell 5.1. Only interact with the window created by this CLI.
param([Parameter(Mandatory)][string]$Binary, [switch]$Pure, [switch]$RootScript, [switch]$Components, [switch]$Jobs, [switch]$Viewport, [switch]$Editing, [switch]$Lifecycle, [ValidateSet('quickjs','v8')][string]$Mixed, [ValidateSet('ts','js')][string]$Language='ts', [switch]$Modules, [switch]$ScriptParent, [switch]$Context, [switch]$EventBinding, [switch]$ModelBinding, [switch]$Projection, [switch]$Preview, [switch]$Graphics, [switch]$Dialogs, [ValidateSet(0,256,1024)][int]$StyleNodes=0, [int]$Payload=0, [int]$Saves=0, [switch]$Tags)
$ErrorActionPreference = 'Stop'
if ($StyleNodes -and !$RootScript) {throw 'Use -StyleNodes with -RootScript'}
if ($Tags -and ($Mixed -or $Saves -lt 1)) { throw "Use -Tags with native -Saves" }
Add-Type -AssemblyName UIAutomationClient
Add-Type -AssemblyName UIAutomationTypes

$root = Split-Path -Parent $PSScriptRoot
$folder = Join-Path $root ("target/watch-" + [guid]::NewGuid().ToString('N'))
New-Item -Path $folder -ItemType Directory -Force | Out-Null
$log = Join-Path $folder 'watch.log'
$extra = ''
$env:RUVUE_WATCH_AUDIT='1'
$env:RUVUE_VM_AUDIT='1'
if ($Pure -or $RootScript) { $env:RUVUE_INSTANCE_AUDIT='1' }
if ($RootScript) {
    if (!$Mixed -or $Saves -lt 1) {throw 'Specify an engine with -Mixed and a positive -Saves count'}
    . (Join-Path $PSScriptRoot 'watch-root.ps1')
    . New-RootFixture
} elseif ($Modules) {
    . (Join-Path $PSScriptRoot 'watch-modules.ps1')
    . New-ModuleFixture
} elseif ($Projection) {
    if (!$Mixed) { throw 'Specify -Mixed quickjs or -Mixed v8' }
    $extra = ' --engine ' + $Mixed
    $source = Join-Path $folder 'App.rv'
    $outer = '<template><window width="380px" height="320px"><Panel/></window></template><script lang="rust">use crate::views::Panel; #[derive(Default)] struct State { n:i32 }</script>'
    $panel = @'
<template><div><button @click="step">Step {{ n }}</button><button>History {{ history }}</button></div></template>
<script setup lang="ts">
const n = ref(0)
const history = computed<string>((previous = "") => [previous, n.value].join("/"))
function step() { n.value++ }
</script>
'@
    $edit = Join-Path $folder 'Panel.rv'
    if ($ScriptParent) {
        [IO.File]::WriteAllText($edit, '<template><text>Native</text></template><script lang="rust">#[derive(Default)] struct State { n:i32 }</script>')
        $edit = $source
        $panel = $panel.Replace('<template><div>', '<template><window width="380px" height="320px"><div><Panel/>').Replace('</div></template>', '</div></window></template>').Replace('const n =', "import Panel from './Panel.rv'`nconst n =")
    } else {
        [IO.File]::WriteAllText($source, $outer)
    }
    [IO.File]::WriteAllText($edit, $panel)
} elseif ($ModelBinding) {
    if (!$Mixed) { throw 'Specify -Mixed quickjs or -Mixed v8' }
    $extra = ' --engine ' + $Mixed
    $source = Join-Path $folder 'App.rv'
    $init = @'
<template><window width="360px" height="260px"><Field label="Seed" :model-value="fixed"/></window></template>
<script lang="rust">
use crate::views::Field;
struct State { fixed:String }
fn init()->State { State { fixed:"B".into() } }
</script>
'@
    [IO.File]::WriteAllText($source, $init)
    $field = [IO.File]::ReadAllText((Join-Path $root 'apps/cli/tests/fixtures/rust/mixed/model-sync/Field.rv'))
    [IO.File]::WriteAllText((Join-Path $folder 'Field.rv'), $field.Replace('{{ label }} {{ draft }}', '{{ label }} {{ mode }} {{ draft }}'))
} elseif ($EventBinding) {
    if (!$Mixed) { throw 'Specify -Mixed quickjs or -Mixed v8' }
    $extra = ' --engine ' + $Mixed
    $source = Join-Path $folder 'App.rv'
    $init = @'
<template><window width="360px" height="260px"><div>
  <Sender @sent="record"/>
  <button>Received {{ total }}</button>
</div></window></template>
<script lang="rust">
use crate::views::Sender;
#[derive(Default)]
struct State { total: i32 }
impl State { fn record(&mut self, n: i32) { self.total += n; } }
</script>
'@
    [IO.File]::WriteAllText($source, $init)
    [IO.File]::WriteAllText((Join-Path $folder 'Sender.rv'), @'
<template><button @click="send">Send {{ count }}</button></template>
<script setup lang="js">
const emit = defineEmits(["sent"])
const count = ref(0)
function send() { count.value++; emit("sent", count.value) }
</script>
'@)
} elseif ($Context) {
    if (!$Mixed) { throw 'Specify -Mixed quickjs or -Mixed v8' }
    $extra = ' --engine ' + $Mixed
    $fixture = Join-Path $root 'apps/cli/tests/fixtures/rust/mixed/native-context'
    $source = Join-Path $folder 'App.rv'
    $init = [IO.File]::ReadAllText((Join-Path $fixture 'App.rv')).Replace('      <Reader/>','')
    $reader = [IO.File]::ReadAllText((Join-Path $fixture 'Reader.rv')).Replace('<text>', '<button>').Replace('</text>', '</button>')
    [IO.File]::WriteAllText($source, $init)
    [IO.File]::WriteAllText((Join-Path $folder 'Reader.rv'), $reader)
    foreach ($file in 'Native.rv','Panel.rv') {
        Copy-Item -LiteralPath (Join-Path $fixture $file) -Destination $folder
    }
} elseif ($ScriptParent) {
    if (!$Mixed) { throw 'Specify -Mixed quickjs or -Mixed v8' }
    $extra = ' --engine ' + $Mixed
    $fixture = Join-Path $root 'apps/cli/tests/fixtures/rust/mixed'
    $source = Join-Path $folder 'App.rv'
    $component = Join-Path $folder 'ClearField.rv'
    $init = [IO.File]::ReadAllText((Join-Path $fixture 'App.rv')).Replace('<text>{{ caption }}</text>', '<button>{{ caption }}</button>')
    $init=$init.Replace('<button>{{ caption }}','<button @click="advance">{{ caption }}').Replace('const previous', "const count = ref(0)`nfunction advance() { count.value++ }`nconst previous").Replace(' + previous.value',' + previous.value + "/" + count.value')
    if ($Language -eq 'js') { $init=$init.Replace('lang="ts"','lang="js"').Replace('<string>','').Replace('value: string','value').Replace('computed(() => "Previous " + previous.value + "/" + count.value)','computed(() => String("Previous " + previous.value + "/" + count.value))').Replace('"x".repeat(4096)','"x"') }
    $field = [IO.File]::ReadAllText((Join-Path $fixture 'ClearField.rv')).Replace('enum Emit', 'fn init() -> State { State { name: "Ada".into() } } enum Emit')
    [IO.File]::WriteAllText($source, $init)
    $field=$field.Replace('<text>Hello {{ name }}</text>','<button>Hello {{ name }}</button>')
    [IO.File]::WriteAllText($component, $field)
} elseif ($Mixed) {
    $extra = ' --engine ' + $Mixed
    $fixture = Join-Path $root 'apps/cli/tests/fixtures/rust/mixed/reverse'
    $source = Join-Path $folder 'App.rv'
    $component = Join-Path $folder 'Counter.rv'
    $init = [IO.File]::ReadAllText((Join-Path $fixture 'App.rv')).Replace('<Counter label="Second"/>','')
    if ($Pure) {
        $init = $init -replace '(?s)<script lang="rust">.*', @"
<script setup lang="$Language">
import Counter from './Counter.rv'
const label = ref("First")
const visible = ref(true)
function rename(){label.value="Changed"}
function toggle(){visible.value=!visible.value}
</script>
"@
    }
    if ($Pure -and $Payload) {
        $init=$init.Replace('</window>',('<text v-show="false">'+('z' * $Payload)+'</text></window>'))
    }
    $counter = [IO.File]::ReadAllText((Join-Path $fixture 'Counter.rv')).Replace('label:string','label?:string').Replace('defineProps<{label?:string}>()', 'withDefaults(defineProps<{label?:string}>(), {label:"Fallback"})')
    [IO.File]::WriteAllText($source, $init)
    if ($Language -eq 'js') {
        $counter=$counter.Replace('lang="ts"','lang="js"').Replace('withDefaults(defineProps<{label?:string}>(), {label:"Fallback"})','defineProps({ label: { type:String, default:"Fallback" } })')
    }
    [IO.File]::WriteAllText($component,$counter)
} elseif ($Lifecycle) {
    $fixture = Join-Path $root 'apps/cli/tests/fixtures/rust/lifecycle'
    $source = Join-Path $folder 'App.rv'
    $init = [IO.File]::ReadAllText((Join-Path $fixture 'App.rv'))
    [IO.File]::WriteAllText($source, $init)
    Copy-Item -LiteralPath (Join-Path $fixture 'Panel.rv') -Destination $folder
} elseif ($Editing -or $Dialogs) {
    $fixture = Join-Path $root 'examples/rust-tasks'
    $source = Join-Path $folder 'App.rv'
    foreach ($file in 'App.rv', 'Entry.rv') {
        Copy-Item -LiteralPath (Join-Path $fixture $file) -Destination $folder
    }
    if ($Dialogs) {
        $fixture=Join-Path $root 'examples/rust-workbench'
        Copy-Item (Join-Path $fixture 'Cargo.toml') $folder
        foreach($pkg in 'desk','kit','timeline'){
            $dest=New-Item -ItemType Directory -Path (Join-Path $folder $pkg)
            Copy-Item (Join-Path $fixture "$pkg/Cargo.toml") $dest
            Copy-Item (Join-Path $fixture "$pkg/src") $dest -Recurse
        }
        $tool=(Resolve-Path $Binary).Path
        Push-Location (Join-Path $folder 'kit')
        try {
            & $tool prepare | Out-Null
            if ($LASTEXITCODE) { throw 'Kit preparation failed' }
        } finally { Pop-Location }
        $source=Join-Path $folder 'desk/src/App.rv'
        $component=Join-Path $folder 'kit/src/Review.rv'
    }
    # Inject only into this test's HWND. Never send keys to the system focus.
    Add-Type -TypeDefinition @'
using System;
using System.Runtime.InteropServices;
public static class EditorKeys {
    [DllImport("user32.dll")]
    static extern bool PostMessage(IntPtr hwnd, uint msg, IntPtr key, IntPtr scan);
    public static void Key(IntPtr hwnd, int key, int scan, bool down) {
        int code = (scan << 16) | 1;
        if (!down) code |= unchecked((int)0xc0000000);
        if (!PostMessage(hwnd, down ? 0x100u : 0x101u, new IntPtr(key), new IntPtr(code)))
            throw new InvalidOperationException("Could not post editor key");
    }
}
'@
} elseif ($Viewport) {
    $fixture = Join-Path $root 'apps/cli/tests/fixtures/rust/viewport'
    $source = Join-Path $folder 'App.rv'
    foreach ($file in 'App.rv', 'Row.rv') {
        Copy-Item -LiteralPath (Join-Path $fixture $file) -Destination $folder
    }
    # Send events to this process's window only. Do not move the system cursor.
    Add-Type -TypeDefinition @'
using System;
using System.Runtime.InteropServices;
public static class ViewportEvents {
    [DllImport("user32.dll")]
    public static extern bool PostMessage(IntPtr hwnd, uint msg, IntPtr arg, IntPtr pos);
    [DllImport("user32.dll")]
    public static extern bool SetWindowPos(IntPtr hwnd, IntPtr after, int left, int top, int w, int h, uint flags);
    public static void Wheel(IntPtr hwnd, int delta) {
        // winit deduplicates consecutive moves to identical positions.
        var pos = new IntPtr((140 << 16) | (delta < 0 ? 80 : 81));
        if (!PostMessage(hwnd, 0x200, IntPtr.Zero, pos) ||
            !PostMessage(hwnd, 0x20A, new IntPtr(delta << 16), pos))
            throw new InvalidOperationException("Could not post wheel event");
    }
}
'@
} elseif ($Graphics) {
    $source=Join-Path $folder 'App.rv'
    $initial=[IO.File]::ReadAllText((Join-Path $root 'apps/cli/tests/fixtures/rust/graphics/App.rv'))
    $initial=$initial.Replace('Hit {{ picked }}','Mounted {{ mounted }} {{ alternate }}')
    [IO.File]::WriteAllText($source,$initial)
} elseif ($Jobs) {
    $source = Join-Path $folder 'App.rv'
    $component = Join-Path $folder 'Clock.rv'
    $init = Get-Content -LiteralPath (Join-Path $root 'examples/rust-jobs/App.rv') -Raw -Encoding utf8
    [IO.File]::WriteAllText($source, $init.Replace('message: String::new()', 'message: "desktop".into()'))
    Copy-Item -LiteralPath (Join-Path $root 'examples/rust-jobs/Clock.rv') -Destination $component
} elseif ($Components) {
    $fixture = Join-Path $root 'apps/cli/tests/fixtures/rust/complex'
    $source = Join-Path $folder 'App.rv'
    $component = Join-Path $folder 'Counter.vue'
    Copy-Item -LiteralPath (Join-Path $fixture 'App.rv') -Destination $source
    Copy-Item -LiteralPath (Join-Path $fixture 'Counter.vue') -Destination $component
} else {
    $source = Join-Path $folder 'Counter.rv'
    $init = Get-Content -LiteralPath (Join-Path $root 'examples/rust-counter/Counter.rv') -Raw -Encoding utf8
    if ($Tags) { $init = Get-Content -LiteralPath (Join-Path $root 'examples/rust-counter/Tags.rv') -Raw -Encoding utf8 }
    [IO.File]::WriteAllText($source, $init)
}

function Wait-WatchControl([string]$Name, [switch]$Regex) {
    $timeout = [Diagnostics.Stopwatch]::StartNew()
    while ($timeout.ElapsedMilliseconds -lt 8000) {
        $process.Refresh()
        if ($process.HasExited) { throw "Watch application exited early. See $log" }
        if ($process.MainWindowHandle -ne [IntPtr]::Zero) {
            $window = [Windows.Automation.AutomationElement]::FromHandle($process.MainWindowHandle)
            if ($Regex) {
                $children = $window.FindAll([Windows.Automation.TreeScope]::Descendants, [Windows.Automation.Condition]::TrueCondition)
                foreach ($item in $children) {
                    if ($item.Current.ProcessId -eq $process.Id -and $item.Current.Name -match $Name) {return $item}
                }
            }
            $condition = [Windows.Automation.PropertyCondition]::new(
                [Windows.Automation.AutomationElement]::NameProperty, $Name)
            $node = $window.FindFirst([Windows.Automation.TreeScope]::Descendants, $condition)
            if ($node -and $node.Current.ProcessId -eq $process.Id) { return $node }
        }
        Start-Sleep -Milliseconds 25
    }
    throw "Timed out waiting for $Name"
}
function Invoke-WatchAction($Node) {
    $pattern = $Node.GetCurrentPattern([Windows.Automation.InvokePattern]::Pattern)
    $pattern.Invoke()
}
function Wait-WatchFocus([string]$Name) {
    $elapsed=[Diagnostics.Stopwatch]::StartNew()
    do {
        $element=Wait-WatchControl $Name
        if ($element.Current.HasKeyboardFocus) { return $element }
        Start-Sleep -Milliseconds 40
    } while ($elapsed.ElapsedMilliseconds -lt 5000)
    throw "Expected focus $Name in $log"
}
function Wait-WatchMessage([string]$Pattern) {
    $limit = [Diagnostics.Stopwatch]::StartNew()
    while ($limit.ElapsedMilliseconds -lt 8000) {
        if (Select-String -LiteralPath $log -Pattern $Pattern -Quiet) { return }
        Start-Sleep -Milliseconds 50
    }
    throw "Missing $Pattern in $log"
}

$action=if ($Preview) { 'preview' } else { 'run' }
$entry=if ($Modules -or $RootScript){' --manifest-path "'+(Join-Path $folder 'Cargo.toml')+'"'}else{' "'+$source+'"'}
$cliProcess = Start-Process -FilePath (Resolve-Path -LiteralPath $Binary).Path -WindowStyle Hidden `
    -ArgumentList ($action + $entry + ' --watch' + $extra) -PassThru -RedirectStandardError $log
$process = $null
$job = $null
. (Join-Path $PSScriptRoot 'watch-job.ps1')
try {
    $timer = [Diagnostics.Stopwatch]::StartNew()
    do {
        Start-Sleep -Milliseconds 180
        $child = Get-CimInstance Win32_Process -Filter "ParentProcessId=$($cliProcess.Id)" |
            Where-Object { $_.Name -eq "app.exe" } | Select-Object -First 1
    } until ($cliProcess.HasExited -or $child -or $timer.ElapsedMilliseconds -gt 180000)
    if (!$child) { throw "Missing host. See $log" }
    $process = Get-Process -Id $child.ProcessId
    $limit = [Diagnostics.Stopwatch]::StartNew()
    while (!$process.MainWindowHandle.ToInt64() -and $limit.ElapsedMilliseconds -lt 15000) {
        Start-Sleep -Milliseconds 50
        $process.Refresh()
    }
    $job = [WatchJob]::new()
    $job.Attach($cliProcess)
    $job.Attach($process)
    $identity = Get-WatchIdentity
    if ($RootScript) {
        $before=$process.MainWindowHandle
        Test-RootRevision
        $final=if ($StyleNodes) {'Local CSS updates'} else {'Pure script root, external CSS and rollback'}
    } elseif ($Modules) {
        $before=$process.MainWindowHandle
        Test-ModuleRevision
        $final='Updated modules and recovered'
    } elseif ($Saves -gt 0 -and !$Mixed) {
        $before=$process.MainWindowHandle
        $null=Wait-WatchControl 'Count 0'
        if ($Payload -gt 0) {
            $init=$init.Replace('</window>',('<text v-show="false">'+('z' * $Payload)+'</text></window>'))
        }
        $measurements=for ($i=0; $i -le $Saves; $i++) {
            $next=$init.Replace('Count {{ state }}',"Revision $i {{ state }}").Replace('gap: 8px', ('gap: '+(8+$i%2)+'px'))
            $timer.Restart()
            [IO.File]::WriteAllText($source,$next)
            $null=Wait-WatchControl "Revision $i 0"
            $process.Refresh()
            [pscustomobject]@{ revision=$i;ms=$timer.ElapsedMilliseconds;private=$process.PrivateMemorySize64;handles=$process.HandleCount }
        }
        $measurements | Export-Csv (Join-Path $folder 'samples.csv') -NoTypeInformation
        if (Select-String -LiteralPath $log -Pattern 'prior_refs=[1-9]' -Quiet) { throw "Old view retained. See $log" }
        if (@(Select-String -LiteralPath $log -Pattern 'Ruvue applied view revision').Count -ne $Saves+1) { throw "Lost update. See $log" }
        $sorted=@($measurements.ms | Select-Object -Skip 1 | Sort-Object)
        $p95=$sorted[[Math]::Ceiling($Saves*.95)-1]
        if ($p95 -gt 500 -or $sorted[-1] -gt 2000) { throw "Budget exceeded, see $folder" }
        Invoke-WatchAction (Wait-WatchControl 'Increment')
        $null=Wait-WatchControl "Revision $Saves 1"
        $final="p50=$($sorted[[Math]::Ceiling($Saves*.5)-1]) p95=$p95 max=$($sorted[-1])"
    } elseif ($Projection) {
        $null = Wait-WatchControl 'History /0'
        $before = $process.MainWindowHandle
        [IO.File]::WriteAllText($edit, $panel.Replace('History {{ history }}', 'Hidden'))
        Wait-WatchMessage 'applied view revision 1'
        $null = Wait-WatchControl 'Hidden'
        Invoke-WatchAction (Wait-WatchControl 'Step 0')
        Invoke-WatchAction (Wait-WatchControl 'Step 1')
        $null = Wait-WatchControl 'Step 2'
        [IO.File]::WriteAllText($edit, $panel)
        Wait-WatchMessage 'applied view revision 2'
        $final = 'History /0/2'
        $null = Wait-WatchControl $final
    } elseif ($ModelBinding) {
        $null = Wait-WatchControl 'Seed bound B'
        $before = $process.MainWindowHandle
        $local = $init.Replace(' :model-value="fixed"', '')
        [IO.File]::WriteAllText($source, $local)
        Wait-WatchMessage 'applied view revision 1'
        Invoke-WatchAction (Wait-WatchControl 'Seed absent Z')
        $null = Wait-WatchControl 'Seed absent Zxy'
        [IO.File]::WriteAllText($source, $local.Replace('Seed','Local'))
        Wait-WatchMessage 'applied view revision 2'
        $null = Wait-WatchControl 'Local absent Zxy'
        [IO.File]::WriteAllText($source, $init)
        Wait-WatchMessage 'applied view revision 3'
        $final = 'Seed bound B'
        $null = Wait-WatchControl $final
    } elseif ($EventBinding) {
        Invoke-WatchAction (Wait-WatchControl 'Send 0')
        $null = Wait-WatchControl 'Received 1'
        $before = $process.MainWindowHandle
        [IO.File]::WriteAllText($source, $init.Replace(' @sent="record"', ''))
        Wait-WatchMessage 'applied view revision 1'
        Invoke-WatchAction (Wait-WatchControl 'Send 1')
        $null = Wait-WatchControl 'Send 2'
        $null = Wait-WatchControl 'Received 1'
        [IO.File]::WriteAllText($source, $init)
        Wait-WatchMessage 'applied view revision 2'
        Invoke-WatchAction (Wait-WatchControl 'Send 2')
        $null = Wait-WatchControl 'Received 4'
        $null = Wait-WatchControl 'Send 3'
        $final = 'Send 3, Received 4'
    } elseif ($Context) {
        $null = Wait-WatchControl 'Inside normal'
        $before = $process.MainWindowHandle
        Invoke-WatchAction (Wait-WatchControl 'Change')
        $null = Wait-WatchControl 'Local normal'
        Invoke-WatchAction (Wait-WatchControl 'Rename')
        $null = Wait-WatchControl 'Local bold'
        $moved = $init.Replace('<Reader/><Native/></Panel>', '<Native/></Panel><Reader/>')
        [IO.File]::WriteAllText($source, $moved)
        $null = Wait-WatchControl 'Updated bold'
        [IO.File]::WriteAllText($source, $init)
        $null = Wait-WatchControl 'Local bold'
        $final = 'Local bold'
    } elseif ($ScriptParent) {
        Invoke-WatchAction (Wait-WatchControl 'Clear')
        $button = Wait-WatchControl 'Previous Ada/0'
        $before = $process.MainWindowHandle
        [IO.File]::WriteAllText($source, $init.Replace('{{ caption }}','Saved {{ caption }}'))
        $null = Wait-WatchControl 'Saved Previous Ada/0'
        $height = (Wait-WatchControl 'Clear').Current.BoundingRectangle.Height
        [IO.File]::WriteAllText($component, $field.Replace('button { height: 32px;', 'button { height: 48px;'))
        Wait-WatchMessage 'applied view revision 2'
        $button = Wait-WatchControl 'Clear'
        if ($button.Current.BoundingRectangle.Height -le $height) { throw 'Rust child CSS not applied' }
        Invoke-WatchAction $button
        Invoke-WatchAction (Wait-WatchControl 'Saved Previous /0')
        $null=Wait-WatchControl 'Saved Previous /1'
        $editor=(Wait-WatchControl 'Name').GetCurrentPattern([Windows.Automation.ValuePattern]::Pattern)
        $editor.SetValue('Grace')
        # SetValue returns before worker publication. Observe the Rust field first.
        $null=Wait-WatchControl 'Hello Grace'
        foreach ($step in 5,1) {
            $next=$init.Replace('count.value++',"count.value += $step")
            [IO.File]::WriteAllText($source,$next)
            $null=Wait-WatchControl 'Previous /0'
            $expected=if ($step -eq 5){'Grace'}else{''}
            if ($step -eq 5) { $null=Wait-WatchControl 'Hello Grace' }
            Invoke-WatchAction (Wait-WatchControl 'Clear')
            Invoke-WatchAction (Wait-WatchControl "Previous $expected/0")
            $null=Wait-WatchControl "Previous $expected/$step"
        }
        $final = 'script parent 1-5-1'
    } elseif ($Mixed) {
        Invoke-WatchAction (Wait-WatchControl 'First 0')
        $null = Wait-WatchControl 'First 1'
        $before = $process.MainWindowHandle
        Invoke-WatchAction (Wait-WatchControl 'Rename')
        $button = Wait-WatchControl 'Changed 1'
        $left = $button.Current.BoundingRectangle.Left
        [IO.File]::WriteAllText($source, $init.Replace(':label="label"', ''))
        $null = Wait-WatchControl 'Fallback 1'
        $styled = $counter + "`n<style scoped>button { margin-left: 24px; }</style>"
        [IO.File]::WriteAllText($component, $styled)
        Wait-WatchMessage 'applied view revision 2'
        $button = Wait-WatchControl 'Fallback 1'
        if ($button.Current.BoundingRectangle.Left -le $left) { throw 'Mixed CSS not applied' }
        [IO.File]::WriteAllText($component, $styled.Replace('count.value++','count.value += 5'))
        Invoke-WatchAction (Wait-WatchControl 'Fallback 0')
        $null = Wait-WatchControl 'Fallback 5'
        [IO.File]::WriteAllText($component, $styled)
        [IO.File]::WriteAllText($source, $init)
        Invoke-WatchAction (Wait-WatchControl 'Changed 0')
        $null = Wait-WatchControl 'Changed 1'
        if ($Language -eq 'ts') {
            [IO.File]::WriteAllText($component,$styled.Replace('advance() {','advance(): void {'))
            Start-Sleep -Milliseconds 650
            Invoke-WatchAction (Wait-WatchControl 'Changed 1')
            $null=Wait-WatchControl 'Changed 2'
        }
        if (Select-String -LiteralPath $log -Pattern 'Restart|rejected|error|Expected' -Quiet) {throw "Rejected script edit in $log"}
        $final = 'script 1-5-1'
    } elseif ($Lifecycle) {
        $null = Wait-WatchControl 'Root ready'
        $before = $process.MainWindowHandle
        $null = Wait-WatchControl 'Panel mount A 1'
        $null = Wait-WatchControl 'Ticks 1'
        Invoke-WatchAction (Wait-WatchControl 'Increment')
        $null = Wait-WatchControl 'Local 1'
        $changed = $init.Replace(':count="count"', ':count="count + 1"')
        $bad = $changed.Replace('<text>Root', '<text :id="''probe'' + count">Root').Replace(
            '<button @click="edit()"', '<button id="probe1" @click="edit()"')
        [IO.File]::WriteAllText($source, $bad)
        Wait-WatchMessage 'Invalid or duplicate id probe1'
        $null = Wait-WatchControl 'Panel mount A 1'
        [IO.File]::WriteAllText($source, $changed)
        $null = Wait-WatchControl 'Panel 1 A 2'
        $null = Wait-WatchControl 'Local 1'
        [IO.File]::WriteAllText($source, $changed.Replace('gap: 8px', 'gap: 12px').Replace('Root {{', 'Parent {{'))
        $null = Wait-WatchControl 'Parent ready'
        Invoke-WatchAction (Wait-WatchControl 'Edit')
        $null = Wait-WatchControl 'Panel 2 AB 3'
        $null = Wait-WatchControl 'Local 1'
        $final = 'Panel 2 AB 3, Local 1'
    } elseif ($Dialogs) {
        $review=Wait-WatchControl 'Review'
        $before=$process.MainWindowHandle
        $review.SetFocus()
        Invoke-WatchAction (Wait-WatchFocus 'Review')
        Invoke-WatchAction (Wait-WatchFocus 'Confirm')
        $id=(Wait-WatchFocus 'Done').GetRuntimeId() -join ','
        $text=[IO.File]::ReadAllText($component)
        [IO.File]::WriteAllText($component,$text.Replace('>Done<','>Finish<'))
        $updated=Wait-WatchFocus 'Finish'
        if (($updated.GetRuntimeId() -join ',') -ne $id) {throw 'Dialog button replaced'}
        foreach($label in 'Confirm','Review'){
            [EditorKeys]::Key($before,27,1,$true)
            [EditorKeys]::Key($before,27,1,$false)
            $null=Wait-WatchFocus $label
        }
        $final='Cross-package dialog Finish, Escape Confirm, Escape Review'
    } elseif ($Editing) {
        $null = Wait-WatchControl 'Tasks'
        $before = $process.MainWindowHandle
        # Let TranslateMessage deliver WM_CHAR before queuing another key.
        foreach ($step in @(@(9, 15, ''), @(65, 30, 'Draft a'), @(66, 48, 'Draft ab'), @(9, 15, ''), @(13, 28, ''))) {
            if ($step[0] -eq 66) {
                $entry=Wait-WatchControl 'Tasks'
                $id=$entry.GetRuntimeId() -join ','
                $text=[IO.File]::ReadAllText($source)
                $changed=$text.Replace('gap: 10px','gap: 11px')
                [IO.File]::WriteAllText($source,$changed)
                Wait-WatchMessage 'applied view revision 1'
                [IO.File]::WriteAllText($source,$changed.Replace('Draft {{ draft }}','Draft {{ missing }}'))
                Wait-WatchMessage 'Unknown Rust view field'
                [IO.File]::WriteAllText($source,$changed.Replace('<Entry ','<text>Extra</text><Entry '))
                $null=Wait-WatchControl 'Extra'
                if (((Wait-WatchControl 'Tasks').GetRuntimeId() -join ',') -ne $id) {throw 'Editor replaced'}
            }
            if ($step[0] -eq 13) { $null=Wait-WatchControl 'Draft ab' }
            [EditorKeys]::Key($before, $step[0], $step[1], $true)
            try {
                if ($step[2]) { $null = Wait-WatchControl $step[2] }
            } finally {
                [EditorKeys]::Key($before, $step[0], $step[1], $false)
            }
            if ($step[0] -eq 66) {
                # Move the caret between a and b, then edit the child's own CSS.
                [EditorKeys]::Key($before,37,331,$true)
                [EditorKeys]::Key($before,37,331,$false)
                Start-Sleep -Milliseconds 120
                $childFile=Join-Path $folder 'Entry.rv'
                $css=[IO.File]::ReadAllText($childFile)
                [IO.File]::WriteAllText($childFile,$css.Replace('36px','38px'))
                Wait-WatchMessage 'applied view revision 3'
                [EditorKeys]::Key($before,67,46,$true)
                try { $null=Wait-WatchControl 'Draft acb' }
                finally { [EditorKeys]::Key($before,67,46,$false) }
                [IO.File]::WriteAllText($childFile,$css)
                Wait-WatchMessage 'applied view revision 4'
                [EditorKeys]::Key($before,8,14,$true)
                try { $null=Wait-WatchControl 'Draft ab' }
                finally { [EditorKeys]::Key($before,8,14,$false) }
            }
        }
        $null = Wait-WatchControl 'Finish ab'
        $null = Wait-WatchControl 'First ab'
        $final = 'Tab, a, CSS, invalid, prepend, b, Left, CSS, acb, restore, Backspace, Tab, Enter -> First ab'
    } elseif ($Viewport) {
        $firstId = (Wait-WatchControl 'Row 1').GetRuntimeId() -join ','
        $before = $process.MainWindowHandle
        $null = Wait-WatchControl 'Row 10'
        $originalWidth = (Wait-WatchControl 'Update first').Current.BoundingRectangle.Width
        [ViewportEvents]::Wheel($before, -240)
        $null = Wait-WatchControl 'Row 13'
        $rowId=(Wait-WatchControl 'Row 13').GetRuntimeId() -join ','
        $view=[IO.File]::ReadAllText($source)
        [IO.File]::WriteAllText($source,$view.Replace('opacity: 0.5','opacity: 0.6'))
        Wait-WatchMessage 'applied view revision 1'
        if (((Wait-WatchControl 'Row 13').GetRuntimeId() -join ',') -ne $rowId) { throw 'Scrolled row replaced' }
        Invoke-WatchAction (Wait-WatchControl 'Update first')
        $bounds = [Windows.Automation.AutomationElement]::FromHandle($before).Current.BoundingRectangle
        if (![ViewportEvents]::SetWindowPos($before, [IntPtr]::Zero, 0, 0, ($bounds.Width+96), ($bounds.Height+24), 0x16)) {
            throw 'Could not resize viewport window'
        }
        $timer.Restart()
        do {
            Start-Sleep -Milliseconds 100
            $width = (Wait-WatchControl 'Update first').Current.BoundingRectangle.Width
        } until ($width -gt $originalWidth -or $timer.ElapsedMilliseconds -gt 8000)
        if ($width -le $originalWidth) { throw 'Viewport width did not change' }
        $null = Wait-WatchControl 'Row 13'
        [ViewportEvents]::Wheel($before, 240)
        $null = Wait-WatchControl 'Row 1 edits 1 ticks 0'
        $lastId = (Wait-WatchControl 'Row 1').GetRuntimeId() -join ','
        if (!$firstId -or $firstId -ne $lastId) { throw 'Row identity changed' }
        $final = "Row 1 -> Row 13 -> Row 1, width $originalWidth -> $width"
    } elseif ($Graphics) {
        $before=$process.MainWindowHandle
        $null=Wait-WatchControl 'Mounted true false'
        Invoke-WatchAction (Wait-WatchControl 'Swap')
        $null=Wait-WatchControl 'Mounted true true'
        $changed=$initial.Replace('padding:3px','padding:7px').Replace('Mounted {{','Drawing {{')
        [IO.File]::WriteAllText($source,$changed)
        $null=Wait-WatchControl 'Drawing true true'
        Invoke-WatchAction (Wait-WatchControl 'Mount')
        $null=Wait-WatchControl 'Drawing false true'
        [IO.File]::WriteAllText($source,$initial)
        $null=Wait-WatchControl 'Mounted false true'
        Invoke-WatchAction (Wait-WatchControl 'Mount')
        $null=Wait-WatchControl 'Mounted true true'
        Invoke-WatchAction (Wait-WatchControl 'Swap')
        $null=Wait-WatchControl 'Mounted true false'
        $final='Drawing and Canvas swap, restyle, unmount, restore and swap'
    } elseif ($Jobs) {
        $button = Wait-WatchControl 'Convert'
        $before = $process.MainWindowHandle
        Invoke-WatchAction $button
        $null = Wait-WatchControl 'Result DESKTOP'
        Invoke-WatchAction (Wait-WatchControl 'Start A')
        $null = Wait-WatchControl '^A ticks [1-9][0-9]* mark 1$' -Regex
        $clock = Get-Content -LiteralPath $component -Raw -Encoding utf8
        [IO.File]::WriteAllText($component, $clock.Replace(' ticks {{', ' count {{').Replace('gap: 6px','gap: 7px'))
        Wait-WatchMessage 'Ruvue applied view revision'
        $label = (Wait-WatchControl '^A count [1-9][0-9]* mark 1$' -Regex).Current.Name
        $ticks = $label.Split(' ')[2]
        $null = Wait-WatchControl ("^A count (?!$ticks )[0-9]+ mark 1$") -Regex
        Invoke-WatchAction (Wait-WatchControl 'Stop A')
        $null = Wait-WatchControl 'B count 0 mark 0'
        $null = Wait-WatchControl 'Result DESKTOP'
        $final = 'Result DESKTOP, B count 0 mark 0'
    } elseif ($Components) {
        $button = Wait-WatchControl 'One 0'
        $before = $process.MainWindowHandle
        Invoke-WatchAction $button
        $null = Wait-WatchControl 'Parent One 1'
        Invoke-WatchAction (Wait-WatchControl 'Reverse')
        $null = Wait-WatchControl 'One 1'
        $init = Get-Content -LiteralPath $component -Raw -Encoding utf8
        $changed = $init.Replace('{{ label }}', 'Row {{ label }}')
        [IO.File]::WriteAllText($component, $changed)
        $null = Wait-WatchControl 'Row Two 0'
        $null = Wait-WatchControl 'Row One 1'
        # Change the caller's bindings on a repeated Rust child without touching
        # its script. Hide one instance, rename the other and restore both.
        $app = Get-Content -LiteralPath $source -Raw -Encoding utf8
        $forward = '<Counter v-show="name !== ''One''" :aria-label="''Shown '' + name" v-for='
        [IO.File]::WriteAllText($source, $app.Replace('<Counter v-for=', $forward))
        $null = Wait-WatchControl 'Shown Two'
        $window = [Windows.Automation.AutomationElement]::FromHandle($before)
        $condition = [Windows.Automation.PropertyCondition]::new(
            [Windows.Automation.AutomationElement]::NameProperty, 'Shown One')
        if ($window.FindFirst([Windows.Automation.TreeScope]::Descendants, $condition)) {
            throw 'v-show left the hidden Rust component in the accessibility tree'
        }
        [IO.File]::WriteAllText($source, $app)
        $null = Wait-WatchControl 'Row One 1'
        # Insert a second keyed loop via the view document, then remove it.
        # The reversed list, original counter and event scopes must survive.
        $pairs = '<template v-for="person in names" :key="person">' +
            '<template v-for="(peer, i) of names" :key="peer">' +
            '<button v-if="person !== peer" @click="update(person + peer, i)">{{ person }} with {{ peer }}</button>' +
            '</template></template>'
        [IO.File]::WriteAllText($source, $app.Replace('<input type="radio" aria-label="Red"', $pairs + '<input type="radio" aria-label="Red"'))
        $null = Wait-WatchControl 'One with Two'
        Invoke-WatchAction (Wait-WatchControl 'Two with One')
        $null = Wait-WatchControl 'Parent TwoOne 1'
        [IO.File]::WriteAllText($source, $app.Replace('>Reverse<', '>Reverse again<'))
        $null = Wait-WatchControl 'Reverse again'
        $button = Wait-WatchControl 'Row One 1'
        [IO.File]::WriteAllText($component, $changed.Replace('+= 1', '+= 2'))
        Wait-WatchMessage 'Restart to rebuild'
        Invoke-WatchAction $button
        $null = Wait-WatchControl 'Parent One 2'
        $null = Wait-WatchControl 'Row One 2'
        $final = 'Parent One 2, Row One 2'
    } else {
        $button = Wait-WatchControl 'Increment'
        $before = $process.MainWindowHandle
        $null = Wait-WatchControl 'Count 0'
        Invoke-WatchAction $button
        $null = Wait-WatchControl 'Count 1'
        $null = Wait-WatchControl 'Double 2'

        # Check both compiler diagnostics and a rejected projection on the worker.
        [IO.File]::WriteAllText($source, $init.Replace('Count {{ state }}', 'Broken {{ missing }}'))
        Wait-WatchMessage 'Unknown Rust view field or getter missing'
        [IO.File]::WriteAllText($source, $init.Replace('Count {{ state }}', 'Broken {{ state / 0 }}'))
        Wait-WatchMessage 'zero divisor'
        $null = Wait-WatchControl 'Count 1'
        # The projection succeeds. Only native UI reference resolution can
        # detect that these two independently bound IDs collide at state=1.
        $bad = $init.Replace('<text>Count', '<text :id="''number'' + state">Count').Replace(
            '<text>Double', '<text id="number1">Double')
        [IO.File]::WriteAllText($source, $bad)
        Wait-WatchMessage 'Invalid or duplicate id number1'
        $null = Wait-WatchControl 'Count 1'

        # A pure timestamp change and restoring the previously acknowledged
        # view after a rejection must not count as an applied edit.
        [IO.File]::WriteAllText($source,$init)
        [IO.File]::SetLastWriteTimeUtc($source,[DateTime]::UtcNow.AddSeconds(2))
        Start-Sleep -Milliseconds 500
        if (Select-String -LiteralPath $log -Pattern 'applied view revision' -Quiet) {throw 'Spurious revision'}
        $changed = $init.Replace('Count {{ state }}', 'Current {{ state }}').Replace(
            '<text>Double', '<text>Extra {{ state + 1 }}</text><text>Double')
        [IO.File]::WriteAllText($source, $changed)
        $null = Wait-WatchControl 'Current 1'
        $null = Wait-WatchControl 'Extra 2'
        $top = (Wait-WatchControl 'Increment').Current.BoundingRectangle.Top
        [IO.File]::WriteAllText($source, $changed.Replace('gap: 8px', 'gap: 14px'))
        $timer.Restart()
        do {
            Start-Sleep -Milliseconds 80
            $button = Wait-WatchControl 'Increment'
            $newTop = $button.Current.BoundingRectangle.Top
        } until ($newTop -gt $top -or $timer.ElapsedMilliseconds -gt 8000)
        if ($newTop -le $top) { throw 'CSS not applied' }
        Invoke-WatchAction $button
        $null = Wait-WatchControl 'Current 2'
        $null = Wait-WatchControl 'Double 4'
        $final = 'Current 2, Double 4'
    }
    if ($Mixed -and !$RootScript -and $Saves -gt 0) {
        $baseText,$file,$prefix=if($ScriptParent){$init,$source,'Previous /'}else{$styled,$component,'Changed '}
        $measurements=foreach ($i in 2..($Saves+1)) {
            $delta=if ($Pure) {2+(($i-2)%10)} else {$i}
            $next=$baseText.Replace('count.value++',"count.value += $delta")
            $timer.Restart()
            [IO.File]::WriteAllText($file,$next)
            Invoke-WatchAction (Wait-WatchControl "${prefix}0")
            $null=Wait-WatchControl "$prefix$delta"
            $process.Refresh()
            $cliProcess.Refresh()
            [pscustomobject]@{ revision=$i;ms=$timer.ElapsedMilliseconds;private=$process.PrivateMemorySize64;handles=$process.HandleCount;cli=$cliProcess.PrivateMemorySize64;rss=$process.WorkingSet64 }
        }
        $measurements | Export-Csv (Join-Path $folder 'samples.csv')
        if ($Pure) {
            Start-Sleep -Seconds 3
            $process.Refresh()
            $cliProcess.Refresh()
            [pscustomobject]@{private=$process.PrivateMemorySize64;cli=$cliProcess.PrivateMemorySize64;handles=$process.HandleCount} | ConvertTo-Json | Set-Content (Join-Path $folder 'idle.json')
        }
        if (Select-String -LiteralPath $log -Pattern 'Restart|rejected|error|Expected|prior_refs=[1-9]' -Quiet) {throw "Rejected script or retained document in $log"}
    }
    if ($Mixed -and @(Select-String -LiteralPath $log -Pattern '^ruvue-vm create$').Count -ne 1) {throw "Unexpected VM creation count in $log"}
    $process.Refresh()
    if ($before -ne $process.MainWindowHandle) { throw 'Window replaced' }
    if ($identity -cne (Get-WatchIdentity)) { throw "Changed process, window, binary or compiler log: $identity -> $(Get-WatchIdentity)" }
    [pscustomobject]@{ evidence=($identity | ConvertFrom-Json); ok = $true; handle = $before.ToInt64(); final = $final; log = $log } |
        ConvertTo-Json -Compress
} finally {
    if ($job) { $job.Dispose() }
    if ($process) {
        if (!$process.HasExited) {
            $null = $process.CloseMainWindow()
            if (!$process.WaitForExit(3000)) { $process.Kill() }
        }
        $process.Dispose()
    }
    if (!$cliProcess.WaitForExit(3000)) { $cliProcess.Kill() }
    $cliProcess.Dispose()
}
