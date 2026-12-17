"""Windows release benchmark. Run after cargo build --locked --bin ruvue. Requires psutil."""
import itertools, csv, hashlib, json, os, re, shutil, subprocess as sp, sys
from pathlib import Path
import psutil

root = Path(__file__).resolve().parents[1]
os.chdir(root)
base = root / 'target' / 'm6-bench'
base.mkdir(exist_ok=True)
cli = root / 'target/debug/ruvue.exe'
engines = ('native','quickjs','v8')
widths = (4,64,256)
runs = 6

def prepare(width,engine):
    work = base / f'{engine}-{width}'
    work.mkdir(exist_ok=True)
    declarations = ["const count = model(0)", "const payload = model('')"]
    declarations += [f'const x{i} = model(0)' for i in range(width-2)]
    actions = {'pulse':['count.value++'],
               'batch':['count.value++']+[f'x{i}.value++' for i in range(min(62,width-2))]}
    actions["mixed"] = ["count.value = count.value + x1.value"]
    actions["dense"] = ["count.value++"]+[f'x{i}.value++' for i in range(width-2)]
    def handler(name):
        return 'function '+name+'() {\n'+'\n'.join(actions[name])+'\n}'
    js = '\n'.join(map(handler,actions))
    if engine != 'native':
        declarations.insert(0,"import './logic.js'")
        declarations.extend(f'const {k} = event()' for k in actions)
        (work/'logic.js').write_text(js,encoding='utf8')

    labels = ''.join('<Text x="%dpx" y="%dpx" width="110px" height="32px">{{ count }}</Text>' %
                     (10+115*(i%4),10+36*(i//4)) for i in range(24))
    buttons = ''.join(f'<Button x="{i*120}px" y="246px" width="112px" height="40px" @click="{k}">{k}</Button>' for i,k in enumerate(actions))
    src='<script setup>\n'+'\n'.join(declarations)+'\n</script>\n<template><Window width="480px" height="300px">'+labels+buttons+'</Window></template>'
    if engine == 'native':
        # Build a script-free host for the handwritten Slint control.
        src='<template><Window width="480px" height="300px"/></template>'
    entry=work/'Bench.ruvue'
    entry.write_text(src,encoding='utf8')
    env=dict(os.environ,RUVUE_OUTPUT_DIR=str(work),RUVUE_CACHE_DIR=str(root/'target/ruvue'))
    host=work/'preview-Bench'
    sp.run([cli,'tree',entry,'--engine',engine],env=env,stdout=sp.DEVNULL,check=True)
    slint=(host/'App.slint').read_text(encoding='utf8')
    if engine == 'native':
        props = ['in-out property <int> rv-count;', 'in-out property <string> rv-payload;']
        props += [f'in-out property <int> rv-x{i};' for i in range(width-2)]
        text = ''.join('Text { x:%dpx; y:%dpx; width:110px; height:32px; text:root.rv-count; }' %
                       (10+115*(i%4),10+36*(i//4)) for i in range(24))
        controls = []
        for i,(key,operations) in enumerate(actions.items()):
            body = ' '.join(re.sub(r'(\w+)\.value',r'root.rv-\1',op).replace('++',' += 1')+';' for op in operations)
            controls.append(f'Button {{ x:{i*120}px; y:246px; width:112px; height:40px; text:"{key}"; clicked => {{ {body} }}\n}}')
        slint = 'import { Button } from "std-widgets.slint";\n'+slint.replace('inherits Window {','inherits Window {\n'+'\n'.join(props+[text]+controls)+'\n')
    # Expose the actual emitted click bodies, bypassing input hit testing equally.
    handlers=re.findall(r'clicked => (\{.*\})',slint)
    assert len(handlers)==len(actions),slint[:800]
    funcs='\n'.join('public function '+k+'() '+body for k,body in zip(actions,handlers))
    slint=slint.replace('inherits Window {','inherits Window {\n'+funcs,1)
    (host/'App.slint').write_text(slint,encoding='utf8')
    main=(host/'main.rs').read_text(encoding='utf8')
    marker='    match opts["command"].as_str() {'
    assert marker in main
    probe=Path('tools/bridge-probe.rs.in').read_text(encoding='utf8')
    submit='mount.submit_batch()?;' if engine!='native' else ''
    probe=probe.replace('// SUBMIT',submit+'let submitted=now.elapsed().as_nanos();').replace('// CHECK','mount.check()?;' if engine!='native' else '')
    getters = ", ".join(f"app.get_rv_x{i}()" for i in range(width-2))
    probe=probe.replace("// MODELS",getters)
    main=main.replace(marker,probe+'\n'+marker)
    (host/'main.rs').write_text(main,encoding='utf8')
    compile_host(work, host, engine)

def compile_host(work,host,engine):
    cache=root/'target/ruvue/cargo'
    if engine=='v8':
        cache=Path(os.getenv('RUVUE_V8_TARGET_DIR',str(Path(os.environ['LOCALAPPDATA'])/'Ruvue/v8-cargo')))
    sp.run(['cargo','build','--locked','--release','--manifest-path',host/'Cargo.toml','--target-dir',cache],check=True)
    shutil.copyfile(cache/'release/ruvue-preview.exe',work/'probe.exe')


def sample(width,engine,n,batch,size):
    work=base/f'{engine}-{width}'
    img=work/'last.rgba'
    opts=dict(burst=n,batch=int(batch),size=size,image=str(img))
    with sp.Popen([work/'probe.exe', json.dumps(opts)], text=True, stdout=sp.PIPE, stdin=sp.PIPE) as proc:
        line=proc.stdout.readline()
        if not line:
            raise RuntimeError(f'{work} failed: {proc.wait()}')
        p=psutil.Process(proc.pid)
        mem=p.memory_info()
        cpu=p.cpu_times()
        result=json.loads(line)
        result.update(rss=mem.rss,private=mem.private,cpu_ms=1000*(cpu.user+cpu.system),
                      sha256=hashlib.sha256(img.read_bytes()).hexdigest())
        proc.communicate('\n',timeout=10)
        assert proc.returncode==0
        return result

def measure():
    cases=[(w,n,False,0) for w in widths for n in (1,16,128)]
    cases += [(64,1,True,0),(64,16,True,0),(4,16,False,65536),(4,128,False,65536),
              (4,1,False,262144),(4,16,False,262144),(4,128,False,262144),
              (256,256,False,0)]
    cases += [(256,16,1,0),(256,128,2,0),(64,16,2,262144),(256,1,3,0),(256,16,3,0),(256,128,3,0)]
    with (base/'samples.csv').open('w',newline='') as file:
        writer=csv.writer(file)
        writer.writerow('models burst batch bytes engine run frame submit_ns handler_ns frame_ns first_us rss private cpu_ms hash'.split())
        for case in cases:
            w,n,b,s=case
            print(case,flush=True)
            for run in range(runs):
                pair={}
                for engine in list(itertools.permutations(engines))[run]:
                    r=sample(w,engine,n,b,s)
                    pair[engine]=r['sha256']
                    for i,(e,f) in enumerate(zip(r['events'],r['frames'])):
                        writer.writerow([w,n,int(b),s,engine,run,i,r["submit"][i],e,f,r['first'],r['rss'],r['private'],r['cpu_ms'],r['sha256']])
                assert len(set(pair.values()))==1, pair
            file.flush()

def summary():
    import statistics as stats
    from collections import defaultdict
    groups=defaultdict(list)
    with (base/'samples.csv').open() as f:
        for row in csv.DictReader(f):
            groups[tuple(row[k] for k in 'models burst batch bytes engine'.split())].append(row)
    with (base/'summary.csv').open('w',newline='') as file:
        writer=csv.writer(file)
        writer.writerow('models burst batch bytes engine submit_us handler_us frame_p50_ms frame_p95_ms frame_p99_ms over_60hz_pct over_120hz_pct first_ms rss_mib private_mib cpu_ms'.split())
        for key,rows in groups.items():
            assert len(rows)==48*runs
            def med(k,scale=1):
                return round(stats.median(float(r[k]) for r in rows)/scale,3)
            frames=sorted(float(r['frame_ns'])/1e6 for r in rows)
            out=[*key,med('submit_ns',1000),med('handler_ns',1000),med('frame_ns',1e6)]
            out.extend(round(frames[len(rows)*q//100-1],3) for q in (95,99))
            out.extend(round(sum(t>1000/hz for t in frames)*100/len(rows),1) for hz in (60,120))
            out.extend([med('first_us',1000),med('rss',2**20),med('private',2**20),med('cpu_ms')])
            writer.writerow(out)
            print(*out)

if __name__=='__main__':
    if not __debug__:
        raise RuntimeError("Run without -O to enable verification")
    if '--measure-only' not in sys.argv:
        for w in widths:
            for e in engines:
                prepare(w,e)
    if '--build-only' not in sys.argv:
        measure()
        summary()
