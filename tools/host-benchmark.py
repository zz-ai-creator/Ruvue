"""Compare development CLI runs with an identical counter workload and warm dependencies."""
import argparse, json, os, subprocess, time
from pathlib import Path
from statistics import median

def sizes(root):
    seen = set()
    total = 0
    for base, _, files in os.walk(root):
        for file in files:
            stat = (Path(base) / file).stat()
            key = (stat.st_dev, stat.st_ino)
            if key not in seen:
                seen.add(key)
                total += stat.st_size
    return total

def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("cli", type=Path)
    parser.add_argument("label")
    parser.add_argument("--work", type=Path, required=True)
    parser.add_argument("--engine", choices=["quickjs", "v8"], default="quickjs")
    args = parser.parse_args()
    root = args.work.resolve()
    root.mkdir(parents=True, exist_ok=True)
    cache = root / "cache"
    env = dict(os.environ, RUVUE_CACHE_DIR=str(cache))
    for k in ("RUVUE_OUTPUT_DIR", "RUVUE_V8_TARGET_DIR", "RUVUE_CONFIG"):
        env.pop(k, None)
    source = (Path(__file__).resolve().parents[1]/"examples/counter/Counter.ruvue").read_text(encoding="utf8")
    if args.engine == "v8" and os.name == "nt":
        env["RUVUE_V8_TARGET_DIR"] = str(cache / "v8-cargo")
    if args.label == "p2":
        env["RUVUE_DEV_HOST"] = "required"
    else:
        env.pop("RUVUE_DEV_HOST", None)
    app = root/"Counter.ruvue"
    rows = []
    def run(label, code):
        if label in {"template", "css", "script"} and source == code:
            raise RuntimeError(f"Missing fixture edit for {label}")
        app.write_text(code, encoding="utf8")
        before = sizes(cache)
        start = time.perf_counter()
        p = subprocess.run([str(args.cli.resolve()),"tree",str(app),"--engine",args.engine,"--json"],
                           capture_output=True,env=env,check=False)
        elapsed = time.perf_counter()-start
        if p.returncode:
            raise RuntimeError((p.stdout+p.stderr).decode(errors="replace")[-1200:])
        result=json.loads(p.stdout)
        assert result["ok"] and len(result["elements"])>=8
        row=dict(case=label,ms=round(1000*elapsed,2),delta=sizes(cache)-before,
                 cached=result["cached"],host=Path(result["executable"]).parent.name,
                 backend=result.get("execution","compiled"))
        rows.append(row)
        print(row,flush=True)
    if args.label=="prime":
        run("prime",source.replace("Counter","Primer"))
        return
    run("first",source)
    for i in range(3):
        run("repeat",source)
    for i in range(3):
        run("template",source.replace("Counter</text>",f"Counter {i}</text>"))
        run("css",source.replace("gap: 12px",f"gap: {14+i}px"))
        run("script",source.replace("history.push(1)",f"history.push({2+i})"))
    summary=dict(rows=rows,bytes=sum(r["delta"] for r in rows),hosts=len(set(r["host"] for r in rows)),
                 medianMs={k:median(r["ms"] for r in rows if r["case"]==k) for k in sorted(set(r["case"] for r in rows))})
    if args.label == "p2" and (summary["hosts"] != 1 or any(
        row["backend"] != "shared" or not row["cached"] for row in rows[1:]
    )):
        raise RuntimeError("Edits did not reuse the development host")
    (root/(args.label+".json")).write_text(json.dumps(summary,indent=2),encoding="utf8")
    print({k:v for k,v in summary.items() if k!="rows"})

if __name__=="__main__":
    main()
