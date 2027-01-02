"""Replay a generated RA18 meter against a local Ruvis checkout in a fresh directory."""
from pathlib import Path
import hashlib
import json
import os
import re
import shutil
import subprocess
import sys
import tempfile

CHECK = r"""
    let gpu=std::env::var_os("RA20_GPU").is_some();
    let check=std::env::var_os("RA20_CHECK").is_some();
    let mut driver=gpu.then(||ui::SkiaGpuRenderer::new(None).unwrap());
    let mut render=|scene:&mut Scene|{
        if let Some(renderer)=driver.as_mut(){
            let stats=renderer.render(scene,true).unwrap();
            assert!(!stats.skia_fallback && stats.gpu_fallback.is_none());
            stats
        }else{scene.render().unwrap()}
    };
    let mut compared=0;
    let mut changed=0;
    if frames {
        let first_frame=render(&mut scene);
        eprintln!("DEVICE {:?}",first_frame.gpu_renderer);
    }
    let mut frame=|scene:&mut Scene,idle:bool|{
        let stats=render(scene);
        if check {assert_eq!(stats.damage.is_none(),idle);}
        if check && let Some(d)=stats.damage {
            changed+=1;
            let pixels=scene.pixels().to_vec();
            scene.set_multiscale_blur(true);
            scene.set_multiscale_blur(false);
            let full=render(scene);
            assert_eq!(full.damage.unwrap().edges(),[0,0,440,440]);
            if let Some(i)=pixels.iter().zip(scene.pixels()).position(|(x,y)|x!=y){
                panic!("pixel mismatch frame {compared} at ({},{}) damage {:?}",i%440,i/440,d);
            }
            let path=std::path::PathBuf::from(std::env::var_os("RA20_CROSS").unwrap())
                .join(changed.to_string());
            let bytes:Vec<_>=pixels.iter().flat_map(|p|p.to_le_bytes()).collect();
            if gpu {
                let cpu=std::fs::read(&path).unwrap();
                std::fs::write(&path,&bytes).unwrap();
                assert_eq!(cpu.len(),bytes.len());
                let changed_pixels=cpu.chunks_exact(4).zip(bytes.chunks_exact(4)).filter(|(a,b)|a!=b).count();
                let peak=cpu.iter().zip(&bytes).map(|(a,b)|a.abs_diff(*b)).max().unwrap();
                eprintln!("CROSS {changed} {changed_pixels} {peak}");
            }else{
                std::fs::write(path,bytes).unwrap();
            }
            if d.edges()!=[0,0,440,440] {compared+=1;}
            eprintln!("PARITY {:?} local_damage={} readback={}",d.edges(),d.edges()!=[0,0,440,440],stats.gpu_readback_bytes);
        }
        stats
    };
"""


def prepare(source, ruvis, out):
    shutil.copytree(source,out,ignore=shutil.ignore_patterns("target"))
    manifest=out/"Cargo.toml"
    spec=manifest.read_text(encoding="utf8")
    path=json.dumps((ruvis/"crates/ruvis").as_posix())
    spec,n=re.subn(r'ruvis=\{path="[^"]+"',lambda _:'ruvis={path='+path,spec)
    assert n==2
    manifest.write_text(spec.replace('features=["desktop"]','features=["skia-gpu"]'),encoding="utf8")
    file=out/"main.rs"
    s=file.read_text(encoding="utf8")
    assert s.count("let stats=scene.render().unwrap();")==5
    for idle in [False]*4+[True]:
        s=s.replace("let stats=scene.render().unwrap();",f"let stats=frame(&mut scene,{str(idle).lower()});",1)
    s=s.replace("if frames {scene.render().unwrap();}",CHECK)
    s=s.replace('eprintln!("RA11 mounts=', 'if check {assert_eq!(changed,48);assert!(compared>=40,"only {compared} local frames");}\n        eprintln!("RA11 mounts=',1)
    file.write_text(s,encoding="utf8")


if __name__=="__main__":
    source,ruvis,out=map(lambda v:Path(v).resolve(),sys.argv[1:4])
    baseline=sys.argv[4:]==["--baseline"]
    assert baseline or len(sys.argv)==4
    from meter_stage import stage
    work = stage(prepare, source, ruvis, out)
    if baseline:
        file=work/"main.rs"
        file.write_text(file.read_text(encoding="utf8").replace("compared>=40","compared==0"),encoding="utf8")
    target=Path(os.environ["RUVUE_CACHE_DIR"]).resolve()/"ruvis/cargo"
    cmd=["cargo","test","--target-dir",target,"revision_transaction","--","--nocapture"]
    hashes={}
    with tempfile.TemporaryDirectory() as scratch:
        for mode in ("cpu","gpu"):
            env=dict(os.environ,RA20_CROSS=scratch,RA18_RENDER="1",RA20_CHECK="1")
            env.pop("RA20_GPU",None)
            env.pop("RA19_FOCUS",None)
            if mode=="gpu":
                env["RA20_GPU"]="1"
            with (out.parent/(mode+".log")).open("w",encoding="utf8") as log:
                subprocess.run(cmd,cwd=work,env=env,stdout=log,stderr=subprocess.STDOUT,check=True)
            hashes[mode]=[hashlib.sha256((Path(scratch)/str(i)).read_bytes()).hexdigest() for i in range(1,49)]
    if work != out:
        log = (out.parent/"gpu.log").read_text(encoding="utf8")
        exe = Path(re.search(r"Running unittests main.rs \((.*\.exe)\)",log).group(1))
        if not exe.resolve().is_relative_to(target.resolve()):
            raise ValueError("test executable outside Cargo target")
        shutil.copyfile(exe,out/"meter.exe")
        shutil.copyfile(target/"debug/icudtl.dat",out/"icudtl.dat")
        (out/"meter.sha256").write_text(hashlib.sha256((out/"meter.exe").read_bytes()).hexdigest())
    (out.parent/"pixels.json").write_text(json.dumps(hashes,indent=2)+"\n",encoding="utf8")
    if work != out:
        from meter_stage import publish
        publish(out.parent)
