"""Test real Slint desktop hosts. Windows, cargo build --bin ruvue first."""
from pathlib import Path
import os, subprocess as sp, shutil, sys, psutil
root=Path(__file__).resolve().parents[1]
os.chdir(root)
cli=root/'target/debug/ruvue.exe'
def build(e):
    base=root/'target'/('m6-host-'+e)
    host=base/'app-Recorder'
    if '--reuse' not in sys.argv:
        sp.run([cli,'build','examples/recorder-js/Recorder.ruvue','--engine',e],
               env=dict(os.environ,RUVUE_OUTPUT_DIR=str(base)),check=True)
    probe=base/'probe'
    probe.mkdir(exist_ok=True)
    for f in host.iterdir():
        if f.suffix in ('.rs','.toml','.lock','.js','.slint'):
            shutil.copy(f,probe/f.name)
    source=(host/'main.rs').read_text()
    source='slint::include_modules!();\n'+Path('tools/async-probe.rs.in').read_text()+source[source.index('mod dynamic_host'):]
    source=source.replace('if matches!(event, WindowEvent::RedrawRequested)', '''if matches!(event, WindowEvent::RedrawRequested){super::REDRAWS.set(super::REDRAWS.get()+1);}
        if matches!(event, WindowEvent::RedrawRequested)''')
    (probe/'main.rs').write_text(source)
    slint=(host/'App.slint').read_text().replace('inherits Window {','''inherits Window {
    in-out property <float> progress: 0;
    animate progress { duration: 5s; }
    Rectangle { width: root.progress * 100px; height: 2px; background: blue; }''')
    (probe/'App.slint').write_text(slint)
    js=(host/'Logic.js').read_text()
    js=js[:js.index('const history')]+'''
function ready(){}
function tick(){}
function toggle(){
    const d=ticks.value;
    if(d===-1||d===-3)while(true){}
    if(d===-2)throw Error("probe fault");
    if(d>0){const end=Date.now()+d;while(Date.now()<end){}}
    changes.value++;
}
'''+js[js.index('if(typeof ', js.index('const history')):]
    (probe/'Logic.js').write_text(js)
    cache=root/'target/ruvue/cargo' if e=='quickjs' else Path(os.environ['LOCALAPPDATA'])/'Ruvue/v8-cargo'
    sp.run(['cargo','build','--locked','--manifest-path',probe/'Cargo.toml','--target-dir',cache],check=True)
    shutil.copy(cache/'debug/ruvue-app.exe',probe/'probe.exe')
    return probe/'probe.exe'

engines={e:(root/'target'/('m6-host-'+e)/'probe/probe.exe' if '--measure-only' in sys.argv else build(e)) for e in ['quickjs','v8']}
if '--build-only' in sys.argv:
    sys.exit(0)
long='--sustain' in sys.argv
cases=[(0,10000)] if long else [(0,1000),(0,10000),(10,0),(100,0),(500,0),(5000,0),(-1,0),(-2,0),(-3,0)]
seconds=60 if long else 1
with open('target/m6-sustain.csv' if long else 'target/m6-desktop.csv','w') as out:
    print('engine,delay_ms,rate,elapsed_ms,completed,redraw_ticks,animation_ticks,max_redraw_gap_ms,p95_visible_us,fault,first_rss,last_rss,peak_rss',file=out)
    for delay,rate in cases:
        for e,path in engines.items():
            rss=[]
            with sp.Popen([path,str(delay),str(rate),str(seconds)],stdout=sp.PIPE,text=True) as proc:
                task=psutil.Process(proc.pid)
                for _ in range(seconds+10):
                    try:
                        row=proc.communicate(timeout=1)[0].strip()
                        break
                    except sp.TimeoutExpired:
                        rss.append(task.memory_info().rss)
                else:
                    proc.kill()
                    raise TimeoutError(e)
                assert proc.returncode==0,proc.returncode
            rss=rss or [0]
            print(e,row,rss[0],rss[-1],max(rss),sep=',',file=out,flush=True)
            print(e,row,flush=True)
            _,_,ms,n,frames,animation,gap,p95,failed=row.split(',')
            expected=delay in (-1,-2,5000) or (delay==500 and e=='quickjs')
            assert (failed=='true')==expected,row
            assert int(n)==(0 if expected or delay==-3 else max(1,rate*seconds)),row
            if int(ms)>=75:
                assert int(animation)>1 and int(frames)>1,row
            if delay==-3:
                assert int(ms)<200,row
