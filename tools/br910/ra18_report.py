"""Replay a Windows RA18 generated meter and summarize update-only and render runs."""
import ast
import hashlib
import json
import os
from pathlib import Path
import re
import statistics
import subprocess
import sys
import psutil


def replay(exe, cwd, mode):
    env = os.environ.copy()
    for key in ("RA18_RENDER","RA18_DETAIL","RA19_FOCUS"):
        env.pop(key,None)
    if mode == "focus":
        env["RA19_FOCUS"]="1"
    elif mode != "sync":
        env["RA18_"+mode.upper()] = "1"
    proc = subprocess.Popen([exe, "revision_transaction", "--nocapture"], cwd=cwd, env=env,
                            stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True)
    monitor = psutil.Process(proc.pid)
    groups = ["binding","class","mixed"]
    if mode=="render":
        groups.extend(["native","idle"])
    samples = {k:[] for k in groups}
    frames = []
    peak = 0
    mounts = 0
    verified = False
    totals = {}
    for line in proc.stdout:
        if line.startswith("RA11 mounts="):
            mounts=int(line.split("=")[1])
        if line.strip()=="RA19 focus verified":
            verified=True
        if line.startswith("FRAME "):
            values = list(map(int,re.findall(r"-?\d+",line)))
            assert len(values)==13, line
            frames.append(values)
        if line.startswith("TRACE "):
            peak = max(peak,monitor.memory_info().peak_wset)
            _,group,index,data = line.split(" ",3)
            spans,counts = ast.literal_eval(data.replace("] [","], ["))
            assert int(index)==len(samples[group])+2
            assert len(set(k for k,_,_ in spans))==len(spans)
            samples[group].append((spans,counts))
        if line.startswith("RA11 ") and "p50_ns" in line:
            totals[line.split()[1]] = {k:int(v) for k,v in re.findall(r"(\w+)=(\d+)",line)}
    assert proc.wait()==0 and len(totals)==len(groups)
    assert mounts==10025 and verified==(mode=="focus")
    result = {"peak_bytes":peak,"mounts":mounts}
    for j,(group,rows) in enumerate(samples.items()):
        assert len(rows)==10 and totals[group]["planned"]==(0 if group in ("idle","native") else 60)
        assert all(c[:11]==rows[0][1][:11] for _,c in rows)
        assert len({tuple(k for k,_,_ in s) for s,_ in rows})==1
        spans = {}
        for stage in zip(*(s for s,_ in rows)):
            assert len({k for k,_,_ in stage})==1
            spans[stage[0][0]] = [statistics.median(v) for v in list(zip(*stage))[1:]]
        detail = dict(totals[group], stages_ns_bytes=spans,
                      counts=[statistics.median(v) for v in zip(*(c for _,c in rows))])
        if mode=="render":
            assert len(frames)==60
            detail["frames"]=frames[12*j+2:12*j+12]
        result[group]=detail
    return result


if __name__=="__main__":
    log,folder,out = map(Path,sys.argv[1:4])
    local = sys.argv[4:]==["--local"]
    assert local or len(sys.argv)==4
    exe = re.search(r"Running unittests main.rs \((.*\.exe)\)",log.read_text(encoding="utf8")).group(1)
    stamp = folder/"meter/meter.sha256"
    if stamp.exists():
        exe = folder/"meter/meter.exe"
    with open(exe,"rb") as binary:
        digest=hashlib.file_digest(binary,"sha256").hexdigest()
    if stamp.exists() and stamp.read_text() != digest:
        raise ValueError("test binary digest mismatch")
    report = {"exe_sha256":digest,"samples":10,"warmup":2,
              "counts":"retain preorder ordered existing states images desired append_calls append_bytes link_slots focus_calls focus_ns",
              "frames":"layout_passes collected measurements painted regions layout_ns paint_ns collect_ns compute_ns left top right bottom"}
    for mode in ("sync","detail","render"):
        report[mode] = replay(exe,folder/"meter",mode)
    if local:
        report["focus"]=replay(exe,folder/"meter","focus")
        for mode in ("sync","detail","render","focus"):
            for case in ("binding","class","mixed"):
                sample=report[mode][case]
                expected=[0]*12
                expected[6]=6
                if mode=="focus":
                    expected[4]=report[mode]["mounts"]
                assert sample["counts"]==expected, (mode,case,sample)
                assert sample["copies"]==0 and sample["keys"]==10
    out.write_text(json.dumps(report,indent=2)+"\n",encoding="utf8")
