# Called by check-rust-watch.ps1 with the same process and compiler probes.
function New-RootFixture {
    $extra=' --engine '+$Mixed
    $source="$folder/App.rv"
    $style="$folder/app.css"
    [IO.File]::WriteAllText("$folder/lib.rs",'')
    [IO.File]::WriteAllText("$folder/Cargo.toml",@'
[workspace]
[package]
name="script-watch"
version="0.1.0"
edition="2024"
[lib]
path="lib.rs"
[package.metadata.ruvue]
entry="App.rv"
'@)
    $init=@"
<template><window width="360px" height="260px"><button @click="step">Version 0 {{ count }}</button></window></template>
<script setup lang="$Language">
const count=ref(0)
function step(){count.value+=1}
</script>
<style src="./app.css"></style>
"@
    if ($StyleNodes) {
        $rows=foreach($idx in 0..($StyleNodes-1)){ '<button id="b'+$idx+'" class="c'+($idx%16)+'">Item '+$idx+'</button>' }
        $init=$init.Replace('<button @click="step">Version 0 {{ count }}</button>','<div>'+($rows -join '')+'</div>')
        $fixed=((1..15 | ForEach-Object {".c$_ {padding:$($_)px} .c${_}:hover {color:blue}"}) -join '')
        [IO.File]::WriteAllText($style,$fixed+'.c0 {margin-left:0px}')
    } else {
        [IO.File]::WriteAllText($style,'button { margin-left:0px; }')
    }
    [IO.File]::WriteAllText($source,$init)
}
function Test-RootRevision {
    if ($StyleNodes) {
        Test-StyleRevision
        return
    }
    $button=Wait-WatchControl 'Version 0 0'
    $left=$button.Current.BoundingRectangle.Left
    Invoke-WatchAction $button
    $value=1
    $null=Wait-WatchControl "Version 0 $value"
    $timer=[Diagnostics.Stopwatch]::new()
    $rows=foreach ($i in 1..$Saves) {
        $template=$init.Replace('Version 0',"Version $i")
        $current=$template.Replace('+=1',"+=$i")
        $timer.Restart()
        [IO.File]::WriteAllText($source,$current)
        $button=Wait-WatchControl "Version $i $value"
        [pscustomobject]@{revision=$i;kind='template';ms=$timer.ElapsedMilliseconds}
        $timer.Restart()
        [IO.File]::WriteAllText($style,"button { margin-left:$($i*2)px; }")
        do {
            $button=Wait-WatchControl "Version $i $value"
            if ($button.Current.BoundingRectangle.Left -gt $left) { break }
            if ($timer.ElapsedMilliseconds -gt 5000) {throw "CSS timeout $i"}
            Start-Sleep -Milliseconds 20
        } while ($true)
        $left=$button.Current.BoundingRectangle.Left
        [pscustomobject]@{revision=$i;kind='css';ms=$timer.ElapsedMilliseconds}
        $value=$i+1
        $timer.Restart()
        [IO.File]::WriteAllText($source,$template.Replace('+=1',"+=$value"))
        Invoke-WatchAction (Wait-WatchControl "Version $i 0")
        $null=Wait-WatchControl "Version $i $value"
        [pscustomobject]@{revision=$i;kind='script';ms=$timer.ElapsedMilliseconds}
    }
    $rows | Export-Csv "$folder/samples.csv"
    if (@(Select-String -LiteralPath $log -Pattern 'applied view revision').Count -ne 3*$Saves) {throw 'Lost revision'}
    [IO.File]::WriteAllText($source,$template.Replace('ref(0)','ref(0); throw Error("stage failed")'))
    Wait-WatchMessage 'stage failed'
    Invoke-WatchAction (Wait-WatchControl "Version $Saves $value")
    $null=Wait-WatchControl "Version $Saves $($value*2)"
    [IO.File]::WriteAllText($source,$init)
    Invoke-WatchAction (Wait-WatchControl 'Version 0 0')
    $null=Wait-WatchControl 'Version 0 1'
}
function Test-StyleRevision {
    $button=Wait-WatchControl 'Item 0'
    $left=$button.Current.BoundingRectangle.Left
    $samples=foreach($i in 1..$Saves){
        $sw=[Diagnostics.Stopwatch]::StartNew()
        [IO.File]::WriteAllText($style,$fixed+".c0 {margin-left:$($i)px}")
        do {
            $button=Wait-WatchControl 'Item 0'
            if($button.Current.BoundingRectangle.Left -gt $left){break}
            if($sw.ElapsedMilliseconds -gt 16000){throw "CSS timeout $i"}
            Start-Sleep -Milliseconds 10
        }while($true)
        $left=$button.Current.BoundingRectangle.Left
        [pscustomobject]@{revision=$i;ms=$sw.ElapsedMilliseconds;left=$left}
    }
    $samples|Export-Csv "$folder/samples.csv" -NoTypeInformation
}
