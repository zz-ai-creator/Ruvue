import os
import shutil
import subprocess as sp
import sys

from measure import LAB, binary, build, write

METHOD = """
impl SurfaceBitmap {
    #[doc(hidden)]
    pub fn br_payload(&self) -> usize {
        match self.0.0.as_ref() {
            Source::Bitmap(p) => p.data().as_ptr() as usize,
            _ => unreachable!(),
        }
    }
}
"""
TEST = """
    let (source,writer)=SurfaceSource::bitmap();
    let mut reader=source.subscribe(||{}).unwrap();
    for _ in 0..128 {
        let v=vec![128;256*256*4];
        let ptr=v.as_ptr() as usize;
        let copy=SurfaceBitmap::from_rgba8(256,256,&v).unwrap();
        assert_ne!(copy.br_payload(),ptr);
        writer.submit(256,256,v).unwrap();
        let frame=reader.latest(|w,h,b|{
            assert_eq!(b.as_ptr() as usize,ptr);
            Ok(SurfaceBitmap::rgba8(w,h,b).unwrap())
        }).unwrap().unwrap();
        assert_eq!(frame.br_payload(),ptr);
        assert_eq!(frame.clone().br_payload(),ptr);
    }
    println!("128 moved 128 distinct controls");
"""


def check(g):
    d = LAB / g
    p = d / "src/vendor/ruvis/crates/ruvis/src/ui/surface.rs"
    q = d / "src/probe/src/main.rs"
    orig = p.read_bytes(), q.read_bytes()
    try:
        write(p, p.read_text() + METHOD)
        write(q, q.read_text().replace("fn main(){", "fn main(){" + TEST))
        build(g, "address-final")
        base = binary(d)
        dest = d / "address-final"
        shutil.copytree(d / "deploy", dest)
        for f in (
            "br-app.exe",
            "ruvis.dll",
            "br_sdk.dll",
            "ruvue_runtime.dll",
            "icudtl.dat",
        ):
            if (base / f).exists():
                shutil.copyfile(base / f, dest / f)
        data = sp.check_output(
            [dest / "br-app.exe"],
            cwd=dest,
            timeout=30,
            env={
                "SystemRoot": os.environ["SystemRoot"],
                "PATH": os.environ["SystemRoot"] + r"\System32",
            },
        )
        assert data.startswith(b"128 moved 128 distinct controls")
        (d / "address-final.txt").write_bytes(data)
    finally:
        p.write_bytes(orig[0])
        q.write_bytes(orig[1])


if __name__ == "__main__":
    for g in sys.argv[1:]:
        check(g)
