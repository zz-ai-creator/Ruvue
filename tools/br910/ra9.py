"""RA9. Instrument a disposable, clean detached worktree only. No production probes."""
import json
import os
from pathlib import Path
import statistics
import subprocess
import sys
import tempfile

import psutil

ROOT = Path(__file__).resolve().parents[2]
BASE, HEAD = "90a339d0", "6071d4ea"
SRC = Path("crates/ruvue-backend-ruvis/src")
DELTA = SRC / "emit/delta.rs"
REV = SRC / "emit/revision.rs"

PROBE = r"""
pub(crate) mod ra9 {
    thread_local! {
        static NEXT: std::cell::Cell<std::time::Instant> = std::cell::Cell::new(std::time::Instant::now());
        static DATA: std::cell::Cell<[u64;13]> = const {std::cell::Cell::new([0;13])};
        static MEM: bool = std::env::var_os("RA9_MEMORY").is_some();
    }
    pub fn count(i:usize, n:usize) {
        DATA.with(|c|{let mut a=c.get();a[i]+=n as u64;c.set(a)});
    }
    pub fn mark(name:&str){
        if MEM.with(|v|*v){
            println!("RSS {name}");
            let mut line=String::new();
            assert_ne!(std::io::stdin().read_line(&mut line).unwrap(),0);
        } else {
            let dt=NEXT.with(|c|c.replace(std::time::Instant::now()).elapsed().as_micros());
            println!("STAGE {name} {dt}");
        }
        if name=="begin" { DATA.with(|c|c.set([0;13])); }
    }
    pub struct Span(pub usize,pub std::time::Instant);
    impl Drop for Span {
        fn drop(&mut self){count(self.0,self.1.elapsed().as_nanos() as usize);}
    }
    pub fn report(){println!("VISITS {:?}",DATA.with(|c|c.get()));}
}
"""


def original(ref, path):
    return subprocess.check_output(["git", "show", f"{ref}:{path.as_posix()}"], cwd=ROOT).decode()


def instrument(lab, ref):
    def source(path):
        return original(HEAD, path)

    def write(path, text):
        (lab / path).write_bytes(text.encode())

    def insert(text, anchor, probe, after=False):
        if text.count(anchor) != 1:
            raise ValueError(anchor)
        return text.replace(anchor, anchor + probe if after else probe + anchor)

    lib = SRC / "lib.rs"
    write(lib, source(lib) + PROBE)
    live = SRC / "emit/live.rs"
    s = source(live)
    for anchor, label in [
        ("    let mut c = ruvue_compiler::compile_document(", "read"),
        ("    fn mark(node: &mut UiNode, path: &Path)", "document"),
        ("    pass.visit(&mut c.root,", "prescan"),
        ("    let mut popups = BTreeSet::new();", "bindings"),
        ("    let lowering = std::time::Instant::now();", "check"),
        ("    let finish = std::time::Instant::now();", "lower_end"),
    ]:
        s = insert(s, anchor, f'crate::ra9::mark("{label}");\n')
    write(live, s)
    emit = SRC / "emit.rs"
    s = source(emit)
    for anchor, label in [
        ("        session.index_tree(", "rules"),
        ("    // A single simple class", "tree_index"),
        ("    for (index, name) in switches.iter().enumerate()", "push"),
    ]:
        s = insert(s, anchor, f'crate::ra9::mark("{label}");\n')
    s = insert(s, "        let parent = parents.map(|(_, style)| style);",
               "let mut ra_tick=std::time::Instant::now();crate::ra9::count(5,1);\n")
    for i, anchor in enumerate([
        "        let prior_analysis = revision", "        let reads = if let Some(old)",
        "        let mut inputs = Vec::new();", "        let hit = matches!(prior,",
        "        let mut body = id;",
    ]):
        s = insert(s, anchor, f"crate::ra9::count({i},ra_tick.elapsed().as_nanos() as usize);\n"
                   + ("ra_tick=std::time::Instant::now();\n" if i != 4 else ""))
    s = insert(s, "            selected_rules.clone_from(&old.selected);",
               "crate::ra9::count(6,old.selected.len()+old.unreachable.len());\n")
    s = insert(s, "            r.retain_analysis(", "crate::ra9::count(7,selected_rules.len()+unreachable.len());\n")
    s = insert(s, "            let old = &self.nodes[owner];", "crate::ra9::count(8,3);\n")
    write(emit, s)
    r = original(ref, REV)
    r = insert(r, "        Some(row.projection.clone())", "crate::ra9::count(9,1);\n")
    for label, anchor in [(10, "fn compare_rule("), (11, "fn literal_minimum(")]:
        pos = r.index("{", r.index(anchor)) + 1
        r = r[:pos] + f"let _ra9=crate::ra9::Span({label},std::time::Instant::now());" + r[pos:]
    write(REV, r)
    s = source(DELTA)
    if ref == BASE:
        old = original(BASE, DELTA)
        body = old[old.index("type Fields<'a>"):old.index("#[cfg(test)]\nmod tests")]
        body = insert(body, "    let mut change = StyleEdit", """
        FULL_PARSES.with(|c|c.set(c.get()+2));
        FIELD_COPIES.with(|c|c.set(c.get()+a.len()+b.len()));
        """)
        body = insert(body, "                for name in x.keys()", """
        FIELD_COPIES.with(|c|c.set(c.get()+x.len()+y.len()));
        """)
        s = s[:s.index("type Fields<'a>")] + body + s[s.index("#[cfg(test)]\nmod tests"):]
        tests = "#[cfg(test)]\nmod tests"
        bench = "    fn watch_increment_benchmark()"
        s = s[:s.index(tests)] + old[old.index(tests):old.index(bench)] + s[s.index(bench):]
    for anchor, label in [
        ("            let start = Instant::now();", "begin"),
        ("            let compiled = start.elapsed();", "finish"),
        ("            let prepared = start.elapsed();", "frame"),
        ("                let elapsed = start.elapsed();", "changes"),
    ]:
        s = insert(s, anchor, f'crate::ra9::mark("{label}");\n')
    s = insert(s, '                        println!("FULL_PARSES', '''crate::ra9::report();
        println!("LOWER {}",serde_json::to_string(&next.timings).unwrap());
''')
    pos = s.index("{", s.index("fn edit(slot:")) + 1
    s = s[:pos] + "let _ra9=crate::ra9::Span(12,std::time::Instant::now());" + s[pos:]
    write(DELTA, s)


def build(lab, ref):
    instrument(lab, ref)
    result = subprocess.run(["cargo", "test", "--locked", "-p", "ruvue-backend-ruvis", "--lib",
                             "--no-run", "--message-format=json-render-diagnostics"],
                            cwd=lab, stdout=subprocess.PIPE, check=True)
    paths = [msg["executable"] for line in result.stdout.splitlines() if line.startswith(b"{")
             and (msg := json.loads(line)).get("executable")]
    path, = paths
    import shutil
    copy = lab.parent / (ref + Path(path).suffix)
    shutil.copy2(path, copy)
    return copy


def sample(exe, style, memory=False, nodes=10000):
    env = dict(os.environ, RUVUE_BENCH_STYLE=style, RUVUE_BENCH_NODES=str(nodes))
    for key in ("RUVUE_TRACE_DECLARATIONS", "RUVUE_BENCH_ALTERNATE", "RA9_MEMORY"):
        env.pop(key, None)
    if memory:
        env["RA9_MEMORY"] = "1"
    rows, record = [], {}
    with psutil.Popen([exe, "watch_increment_benchmark", "--ignored", "--nocapture"],
                      env=env, stdin=subprocess.PIPE, stdout=subprocess.PIPE, text=True) as proc:
        for line in proc.stdout:
            tag, _, payload = line.strip().partition(" ")
            if tag in ("STAGE", "RSS"):
                key = payload.split()[0]
                if key == "begin":
                    record = {}
                if memory:
                    record[key] = proc.memory_info().rss
                    proc.stdin.write("\n")
                    proc.stdin.flush()
                elif key != "begin":
                    record[key] = int(payload.split()[1])
            elif tag == "VISITS":
                record["visits"] = json.loads(payload)
            elif tag == "LOWER":
                record["lower"] = json.loads(payload)
            elif tag == "FULL_PARSES":
                record["parses"] = int(payload)
            elif tag == "STYLE":
                record["style"] = list(map(int, payload.split()))
            elif tag == "BENCH2":
                record["bench"] = list(map(int, payload.split()))
                rows.append(record)
        if proc.wait() or len(rows) != 7:
            raise RuntimeError((exe, style, len(rows)))
    return rows


def summary(rows):
    def med(values):
        return statistics.median(values)
    out = {k: med(r[k] for r in rows) for k in rows[0] if isinstance(rows[0][k], int)}
    for k in ("visits", "style", "bench"):
        out[k] = list(map(med, zip(*(r[k] for r in rows))))
    out["lower"] = {k: med(r["lower"][k] for r in rows)
                    for k, v in rows[0]["lower"].items() if type(v) is int}
    return out


def audit(bins, output):
    report = {}
    for style in ("minimum", "padding"):
        series = {ref: [] for ref in bins}
        for i in range(3):
            for ref in list(bins)[::1 if i % 2 == 0 else -1]:
                series[ref].extend(sample(bins[ref], style))
        report[style] = {}
        for ref, rows in series.items():
            rss = summary(sample(bins[ref], style, memory=True))
            report[style][ref] = dict(timing=summary(rows),
                rss={k: v for k, v in rss.items() if isinstance(v, (int, float)) and k != "parses"})
        output.write_text(json.dumps(report, indent=2), encoding="utf8")
        print(style, flush=True)


if __name__ == "__main__":
    # Emit probes only into a fresh throwaway checkout pinned to the audited revision.
    output = Path(sys.argv[1]).resolve()
    output.parent.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory(dir=output.parent) as tmp:
        lab = Path(tmp) / "lab"
        subprocess.run(["git", "clone", "--local", "--no-checkout", ROOT, lab], check=True)
        subprocess.run(["git", "checkout", "--detach", HEAD], cwd=lab, check=True)
        audit({ref: build(lab, ref) for ref in (BASE, HEAD)}, output)
