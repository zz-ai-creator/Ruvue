"""Time identical 128-rectangle workloads in fresh offline processes."""
import argparse
import json
import statistics
from pathlib import Path
from pixels import HERE, OUT, capture, digest, require, run_process


def measure(data, mode, expected):
    base = data["offline"]
    script = base["view"]["script"]
    require(script.count("__MODE__") == 1, "missing mode")
    frames = []
    for i in range(9):
        view = dict(base["view"], script=script.replace("__MODE__", mode+("-count" if i==8 else "")))
        frames.append(json.dumps(dict(base, generation=i+1, view=view)).encode()+b"\n")
    raw, peak = run_process([data["executable"], "--offline-batch"], b"".join(frames))
    rows = []
    for line in raw.splitlines():
        result = json.loads(line)["result"]
        require(result["ok"] and not result["diagnostics"], result)
        rows.append(json.loads(result["steps"][-1]["semantics"]["value"]))
    require(len(rows)==9 and rows[-1][1:3]==expected, rows)
    return dict(ms=statistics.median(r[0] for r in rows[2:8]),peakBytes=peak,samples=rows)


if __name__=="__main__":
    parser=argparse.ArgumentParser(description=__doc__)
    parser.add_argument("cli",type=Path)
    parser.add_argument("--baseline",action="store_true")
    args=parser.parse_args()
    OUT.mkdir(parents=True,exist_ok=True)
    report=dict(cli=digest(args.cli))
    for engine in ("v8","quickjs"):
        data,_=capture(args.cli.resolve(),engine,HERE/"Commands.rv")
        report[engine]=dict(host=digest(data["executable"]))
        for mode,expected in ([("single",[128,0])] if args.baseline else [("single",[0,128]),("batch",[0,1])]):
            rows=[measure(data,mode,expected) for _ in range(3)]
            report[engine][mode]=rows
            print(engine,mode,statistics.median(r["ms"] for r in rows),statistics.median(r["peakBytes"] for r in rows),rows[0]["samples"][-1])
    (OUT/("commands-before.json" if args.baseline else "commands.json")).write_text(json.dumps(report,indent=2),encoding="utf8")
