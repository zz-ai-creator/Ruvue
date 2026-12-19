# Attach after cold startup, before the first edit. Descendant counts include exited tools.
Add-Type -TypeDefinition @'
using System;
using System.Diagnostics;
using System.ComponentModel;
using System.Runtime.InteropServices;
using Microsoft.Win32.SafeHandles;
public sealed class WatchJob : SafeHandleZeroOrMinusOneIsInvalid {
    [DllImport("kernel32.dll", SetLastError=true)] static extern IntPtr CreateJobObject(IntPtr a, string n);
    [DllImport("kernel32.dll", SetLastError=true)] static extern bool AssignProcessToJobObject(IntPtr j, IntPtr p);
    [DllImport("kernel32.dll", SetLastError=true)] static extern bool QueryInformationJobObject(IntPtr j, int cls, out Info info, int n, IntPtr ret);
    [DllImport("kernel32.dll")] static extern bool CloseHandle(IntPtr h);
    [StructLayout(LayoutKind.Sequential)] struct Info {
        public long user, kernel, periodUser, periodKernel;
        public uint faults, total, active, terminated;
    }
    public WatchJob() : base(true) {
        SetHandle(CreateJobObject(IntPtr.Zero,null));
        if(IsInvalid) throw new Win32Exception();
    }
    protected override bool ReleaseHandle() {return CloseHandle(handle);}
    public void Attach(Process p) {
        if(!AssignProcessToJobObject(handle,p.Handle)) throw new Win32Exception();
    }
    public uint Count() {
        Info i;
        if(!QueryInformationJobObject(handle,1,out i,Marshal.SizeOf(typeof(Info)),IntPtr.Zero)) throw new Win32Exception();
        return i.total;
    }
}
'@
function Get-WatchIdentity {
    $process.Refresh()
    if ($process.HasExited -or $cliProcess.HasExited -or !$process.MainWindowHandle.ToInt64()) { throw 'Lost watch process or window' }
    $unitBytes = if ($env:UNIT_LOG -and (Test-Path -LiteralPath $env:UNIT_LOG)) { (Get-Item -LiteralPath $env:UNIT_LOG).Length } else { 0 }
    [ordered]@{
        cli=$cliProcess.Id; cliStart=$cliProcess.StartTime.Ticks
        host=$process.Id; hostStart=$process.StartTime.Ticks
        handle=$process.MainWindowHandle.ToInt64(); processes=$job.Count()
        sha=(Get-FileHash -LiteralPath $process.Path).Hash
        written=(Get-Item -LiteralPath $process.Path).LastWriteTimeUtc.Ticks
        wrapper=[bool]$env:RUSTC_WRAPPER; unitBytes=$unitBytes
    } | ConvertTo-Json -Compress
}
