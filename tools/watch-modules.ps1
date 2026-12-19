# Shared watch process, UI Automation and compiler probes from check-rust-watch.ps1.
function New-ModuleFixture {
    if (!$Mixed) {throw 'Specify -Mixed quickjs or v8'}
    $env:RUVUE_INSTANCE_AUDIT='1'
    $extra=' --engine '+$Mixed
    $kit=Join-Path $folder 'kit/src'
    [void][IO.Directory]::CreateDirectory($kit)
    [void][IO.Directory]::CreateDirectory("$folder/src")
    [IO.File]::WriteAllText("$folder/src/lib.rs",'')
    [IO.File]::WriteAllText("$kit/lib.rs",'')
    [IO.File]::WriteAllText("$folder/Cargo.toml",@'
[workspace]
[package]
name="reload-demo"
version="0.1.0"
edition="2024"
[dependencies]
kit={path="kit"}
[package.metadata.ruvue]
entry="src/App.rv"
'@)
    [IO.File]::WriteAllText("$folder/kit/Cargo.toml",@'
[package]
name="kit"
version="0.1.0"
edition="2024"
[package.metadata.ruvue]
'@)
    $source="$folder/src/App.rv"
    $component="$folder/src/Sender.rv"
    $leaf="$kit/math.ts"
    [IO.File]::WriteAllText("$kit/index.ts",'export { step } from "./relay.ts"')
    [IO.File]::WriteAllText("$kit/relay.ts",'export { step } from "./math.ts"')
    [IO.File]::WriteAllText($leaf,'export function step() { return 1 }')
    [IO.File]::WriteAllText($source,@'
<template><window width="360px" height="320px"><div>
<Sender @sent="record"/><Other/><button>Total {{ total }}</button>
</div></window></template>
<script lang="rust">
use crate::views::{Sender,Other};
#[derive(Default)]
struct State { total:i32 }
impl State { fn record(&mut self,n:i32) { self.total += n; } }
</script>
'@)
    [IO.File]::WriteAllText("$folder/src/Other.rv",@'
<template><button @click="hit">Other {{ n }}</button></template>
<script setup lang="js">
const n=ref(0)
function hit(){ n.value++ }
</script>
'@)
    $sender=@'
<template><button @click="send">Send {{ count }}</button></template>
<script setup lang="js">
import { step } from "kit"
import { setTimeout } from "ruvue/timers"
const emit=defineEmits(["sent"])
const count=ref(0)
function send() {
  count.value += step()
  emit("sent", count.value)
  setTimeout(() => emit("sent", 100), 1500)
}
</script>
'@
    [IO.File]::WriteAllText($component,$sender)
}
function Test-ModuleRevision {
    Invoke-WatchAction (Wait-WatchControl 'Other 0')
    Invoke-WatchAction (Wait-WatchControl 'Send 0')
    $null=Wait-WatchControl 'Total 1'
    [IO.File]::WriteAllText($leaf,'export function step() { return 5 }')
    Invoke-WatchAction (Wait-WatchControl 'Send 0')
    $null=Wait-WatchControl 'Send 5'
    $null=Wait-WatchControl 'Total 6'
    $rename=$sender.Replace('["sent"]','["extra","sent"]').Replace('count','score').Replace('send','submit').Replace('Send','Apply').Replace('setTimeout(() => emit("sent", 100), 1500)','')
    [IO.File]::WriteAllText($component,$rename)
    $null=Wait-WatchControl 'Apply 0'
    Start-Sleep -Milliseconds 1750
    $null=Wait-WatchControl 'Total 6'
    Invoke-WatchAction (Wait-WatchControl 'Apply 0')
    $null=Wait-WatchControl 'Total 11'
    $null=Wait-WatchControl 'Apply 5'
    [IO.File]::WriteAllText($component,$rename.Replace('ref(0)','ref(0); throw Error("stage failed")'))
    Wait-WatchMessage 'stage failed'
    Invoke-WatchAction (Wait-WatchControl 'Apply 5')
    $null=Wait-WatchControl 'Total 21'
    [IO.File]::WriteAllText($component,$rename.Replace('ref(0)','ref(0); while(true) {}'))
    Wait-WatchMessage 'interrupt|budget|terminat'
    Invoke-WatchAction (Wait-WatchControl 'Apply 10')
    $null=Wait-WatchControl 'Total 36'
    [IO.File]::WriteAllText($component,$rename.Replace('ref(0)','ref(2)'))
    Invoke-WatchAction (Wait-WatchControl 'Apply 2')
    $null=Wait-WatchControl 'Total 43'
    $null=Wait-WatchControl 'Other 1'
    # Change the re-export edge and create a missing leaf without touching its importer again.
    [IO.File]::WriteAllText("$kit/relay.ts",'export { next as step } from "./next.js"')
    Wait-WatchMessage 'next.js'
    [IO.File]::WriteAllText("$kit/next.js",'export function next(){return 3}')
    Invoke-WatchAction (Wait-WatchControl 'Apply 2')
    $null=Wait-WatchControl 'Total 48'
    [IO.File]::WriteAllText($component,$sender)
    Invoke-WatchAction (Wait-WatchControl 'Send 0')
    $null=Wait-WatchControl 'Total 51'
    $null=Wait-WatchControl 'Total 151'
    [IO.File]::WriteAllText("$kit/index.ts",'export { step } from "./math.ts"')
    Invoke-WatchAction (Wait-WatchControl 'Send 0')
    $null=Wait-WatchControl 'Total 156'
    $audits=@(Get-Content $log | Where-Object { $_ -match '^ruvue-instances ' } |
        ForEach-Object { $_.Substring(16) | ConvertFrom-Json } | Where-Object { $_.phase -in 'accepted','rejected' })
    if (@($audits|Where-Object phase -eq 'rejected').Count -ne 2 -or $audits.Count -ne 8) {throw "Missing transaction audit in $log"}
    foreach($row in $audits){
        if ($row.live.Count -ne 2 -or $row.owners.Count -ne 2 -or $row.live -notcontains 2) {throw "Stale instance or sibling rebuilt in $log"}
    }
}
