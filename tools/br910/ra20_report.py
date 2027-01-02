"""Compare two prepared RA20 meters on Windows without reference draws or log I/O in the timer."""
import hashlib
import json
import os
from pathlib import Path
import re
import shutil
import sys
from ra18_report import replay


def measure(folder, gpu):
    log=(folder/"gpu.log").read_text(encoding="utf8")
    exe=Path(re.search(r"Running unittests main.rs \((.*\.exe)\)",log).group(1))
    if (folder/"meter/meter.sha256").exists():
        exe = folder/"meter/meter.exe"
        if hashlib.sha256(exe.read_bytes()).hexdigest() != (folder/"meter/meter.sha256").read_text():
            raise ValueError("meter digest mismatch")
    data=exe.with_name("icudtl.dat")
    if not data.exists():
        shutil.copyfile(Path(os.environ["RUVUE_CACHE_DIR"])/"ruvis/cargo/debug/icudtl.dat",data)
    os.environ.pop("RA20_CHECK",None)
    os.environ.pop("RA20_GPU",None)
    if gpu:
        os.environ["RA20_GPU"]="1"
    result=replay(exe,folder/"meter","render")
    with exe.open("rb") as stream:
        result["sha256"]=hashlib.file_digest(stream,"sha256").hexdigest()
    result["device"]=re.search(r"DEVICE (.+)",log).group(1) if gpu else "CPU"
    return result


if __name__=="__main__":
    before,after,output=map(Path,sys.argv[1:])
    from contextlib import ExitStack
    from meter_stage import lock_inputs
    with ExitStack() as stack:
        lock_inputs(stack, before, after)
        frames=json.loads((before/"pixels.json").read_text(encoding="utf8"))
        assert frames==json.loads((after/"pixels.json").read_text(encoding="utf8"))
        assert all(len(frames[k])==48 for k in ("cpu","gpu"))
        def cross(folder):
            return re.findall(r"^CROSS (\d+) (\d+) (\d+)",(folder/"gpu.log").read_text(encoding="utf8"),re.M)
        pairs=cross(after)
        assert len(pairs)==48 and pairs==cross(before)
        report={"verified_frames":frames,"cross_backend":pairs}
        for gpu in (False,True):
            results=report["gpu" if gpu else "cpu"]=[]
            for step in range(4):
                runs={}
                for name,folder in [("before",before),("after",after)][::1 if step%2==0 else -1]:
                    runs[name]=measure(folder,gpu)
                assert runs["before"]["sha256"]!=runs["after"]["sha256"]
                assert runs["before"]["device"]==runs["after"]["device"]
                results.append(runs)
        output.write_text(json.dumps(report,indent=2)+"\n",encoding="utf8")
