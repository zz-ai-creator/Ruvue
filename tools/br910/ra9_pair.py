"""Paired min-width controls, only in a disposable checkout of RA6–8."""
import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile

from ra9 import BASE, HEAD, REV, DELTA, ROOT, original


def inject(lab):
    old = original(BASE, REV)
    helpers = old[old.index("fn same_rule("):old.index("// Inline runs")]
    helpers += old[old.index("fn literal_minimum("):old.index("// A successful literal_minimum")]
    helpers += old[old.index("fn value_only("):old.index("fn same_dependencies(")]
    s = original(HEAD, REV)
    s += "\nmod control {use super::*;\n" + helpers.replace("fn ", "pub(super) fn ") + "\n}\n"
    s = s.replace("    let StyleRule {", """    if replacement.is_none() && !super::live::delta::enabled(1) {
        return control::compare_rule(a,b,analysis)
    }
    let StyleRule {""", 1)
    s = s.replace("    if rules.len() != current.len() {", """    if !super::live::delta::enabled(2) {
        return control::literal_minimum(row,previous,rules,current,same)
    }
    if rules.len() != current.len() {""", 1)
    (lab / REV).write_bytes(s.encode())
    old = original(BASE, DELTA)
    helper = old[old.index("type Fields<'a>"):old.index("#[cfg(test)]\nmod tests")]
    s = original(HEAD, DELTA)
    s += "\nmod control {use super::*;\n" + helper.replace("fn edit(", "pub(super) fn edit(") + "\n}\n"
    s += """
thread_local! {static MASK:std::cell::Cell<u8>=const{std::cell::Cell::new(7)};}
pub(crate) fn enabled(bit:u8)->bool{MASK.with(|m|m.get()&bit!=0)}
"""
    s = s.replace("    let mut change = StyleEdit {", """    if !enabled(4){return control::edit(slot,old,new);}
    let mut change = StyleEdit {""", 1)
    s = s.replace("        for i in 0..9 {", "        for i in 0..2 {", 1)
    pos = s.index("            let start = Instant::now();", s.index("fn watch_increment_benchmark()"))
    s = s[:pos] + """
            if i==1 {
                let reverse=std::env::var_os("RA9_REVERSE").is_some();
                let mut order=vec![0,7];
                if std::env::var_os("RA9_DETAIL").is_some(){order=vec![0,1,3,7];}
                if reverse {order.reverse();}
                let mut expected=None;
                for mask in order {
                    MASK.with(|m|m.set(mask));
                    let clock=Instant::now();
                    let (p,mut next)=prior.compile(&path,None,Default::default()).unwrap();
                    let compile=clock.elapsed();
                    let frame=p.watch_frame("software",&mut next).unwrap();
                    let delta=frame.changes(state.as_ref().unwrap()).unwrap();
                    let total=clock.elapsed();
                    let ir=frame.program().development_ir("software","desktop").unwrap();
                    let proof=(delta,serde_json::to_vec(&ir).unwrap());
                    if let Some(ref baseline)=expected{assert!(baseline==&proof)}else{expected=Some(proof)}
                    println!("PAIR {mask} {} {}",compile.as_micros(),total.as_micros());
                }
                break
            }
""" + s[pos:]
    if os.getenv("RA9_PROBE"):
        if sys.platform != "win32":
            raise RuntimeError("RA9_PROBE requires Windows thread times")
        meter = lab.parent / "meter"
        meter.mkdir()
        (meter / "Cargo.toml").write_text('[package]\nname="ra9meter"\nversion="0.0.0"\nedition="2024"\n[lib]\npath="meter.rs"\n')
        manifest = lab / DELTA.parents[2] / "Cargo.toml"
        with manifest.open("a") as f:
            f.write('\n[dev-dependencies.ra9meter]\npath="../../../meter"\n')
        (meter / "meter.rs").write_text(r"""
struct Meter;
#[global_allocator] static METER:Meter=Meter;
use std::alloc::{GlobalAlloc,Layout,System};
use std::sync::atomic::{AtomicU64,Ordering::Relaxed};
pub static BYTES:AtomicU64=AtomicU64::new(0);
unsafe impl GlobalAlloc for Meter {
    unsafe fn alloc(&self,l:Layout)->*mut u8 {
        BYTES.fetch_add(l.size() as u64,Relaxed);
        unsafe{System.alloc(l)}
    }
    unsafe fn dealloc(&self,p:*mut u8,l:Layout){unsafe{System.dealloc(p,l)}}
    unsafe fn realloc(&self,p:*mut u8,l:Layout,n:usize)->*mut u8 {
        BYTES.fetch_add(n as u64,Relaxed);
        unsafe{System.realloc(p,l,n)}
    }
}
pub fn cpu_us()->u64 {
    #[link(name="kernel32")]
    unsafe extern "system" {
        fn GetCurrentThread()->isize;
        fn GetThreadTimes(h:isize,c:*mut u64,e:*mut u64,k:*mut u64,u:*mut u64)->i32;
    }
    let (mut c,mut e,mut k,mut u)=(0,0,0,0);
    assert_ne!(unsafe{GetThreadTimes(GetCurrentThread(),&mut c,&mut e,&mut k,&mut u)},0);
    (k+u)/10
}
""")
        s += "\nuse ra9meter::{BYTES,cpu_us};use std::sync::atomic::Ordering::Relaxed;\n"
        subprocess.run(["cargo","metadata","--offline","--format-version=1"],cwd=lab,stdout=subprocess.DEVNULL,check=True)
        s=s.replace("let clock=Instant::now();","let cpu=cpu_us();let mem=BYTES.load(Relaxed);let clock=Instant::now();")
        s=s.replace("let total=clock.elapsed();","let total=clock.elapsed();let mem=BYTES.load(Relaxed)-mem;let cpu=cpu_us()-cpu;")
        s=s.replace("PAIR {mask} {} {}", "PAIR {mask} {} {} {cpu} {mem}")
    (lab / DELTA).write_bytes(s.encode())


def main(output):
    output.parent.mkdir(exist_ok=True, parents=True)
    with tempfile.TemporaryDirectory(dir=output.parent) as tmp:
        lab = Path(tmp) / "lab"
        subprocess.run(["git", "clone", "--local", "--no-checkout", ROOT, lab], check=True)
        subprocess.run(["git", "checkout", "--detach", HEAD], cwd=lab, check=True)
        inject(lab)
        build = subprocess.check_output(["cargo", "test", "--locked", "-p", "ruvue-backend-ruvis",
                                         "--lib", "--no-run", "--message-format=json-render-diagnostics"], cwd=lab)
        exe, = [v["executable"] for line in build.splitlines() if line.startswith(b"{")
                and (v := json.loads(line)).get("executable")]
        rows = []
        for i in range(30):
            env = dict(os.environ, RUVUE_BENCH_STYLE="minimum", RUVUE_BENCH_NODES="10000")
            for key in ("RA9_DETAIL", "RA9_REVERSE", "RUVUE_BENCH_ALTERNATE"):
                env.pop(key, None)
            if i % 2:
                env["RA9_REVERSE"] = "1"
            if i < 6:
                env["RA9_DETAIL"] = "1"
            log = subprocess.check_output([exe, "watch_increment_benchmark", "--ignored", "--nocapture"],
                                          env=env, text=True, timeout=180)
            row = [list(map(int, line.split()[1:])) for line in log.splitlines() if line.startswith("PAIR ")]
            if sorted(x[0] for x in row) != ([0, 1, 3, 7] if i < 6 else [0, 7]):
                raise ValueError(log[-1000:])
            rows.append(row)
            output.write_text(json.dumps(rows, indent=1), encoding="utf8")


if __name__ == "__main__":
    main(Path(sys.argv[1]).resolve())
