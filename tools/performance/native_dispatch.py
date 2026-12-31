"""Build the isolated Rust Counter dispatch experiment. Run from the repository root."""
import json
import statistics
import psutil
from pathlib import Path
import shutil
import tempfile
import subprocess
import sys

ROOT = Path(__file__).resolve().parents[2]
OUT = ROOT / 'target' / 'native-dispatch'


def replace_once(text, marker, replacement):
    if text.count(marker) != 1:
        raise RuntimeError(f"unexpected source for {marker}")
    return text.replace(marker, replacement)


def build(result):
    data = json.loads(Path(result).read_text(encoding='utf-8-sig'))
    if not data['ok'] or data['requiresVm'] or data['engine'] != 'native' or data['hostCache']['profile'] != 'release':
        raise ValueError("expected successful native Counter scenario")
    host = Path(data['executable']).resolve().parent
    OUT.mkdir(parents=True, exist_ok=True)
    source = (host / 'main.rs').read_text(encoding='utf8')
    start = source.index('fn binding_plan()')
    end = source.index(';', source.index('const FACTORIES:', start)) + 1
    bindings = source[start:end]
    (OUT / 'bindings.rs').write_text(bindings, encoding='utf8')
    shutil.copyfile(Path(__file__).with_suffix('.rs'), OUT / 'main.rs')
    manifest = (host / 'Cargo.toml').read_text(encoding='utf8')
    manifest = replace_once(manifest, '[workspace]', '[workspace]\nmembers=["runtime"]\nresolver="3"')
    manifest = manifest.replace('tiny-skia="0.12"', '')
    manifest = manifest.replace(host.name, 'native-probe')
    manifest = replace_once(manifest, (ROOT / 'crates/ruvue-runtime').as_posix(), 'runtime')
    (OUT / 'Cargo.toml').write_text(manifest, encoding='utf8')
    shutil.copyfile(host / 'Cargo.lock', OUT / 'Cargo.lock')
    runtime = ROOT / 'crates/ruvue-runtime'
    # Instrument a private snapshot only. Never modify the source or the host cache.
    dst = OUT / 'runtime'
    shutil.copytree(runtime / 'src', dst / 'src')
    cargo = (runtime / 'Cargo.toml').read_text(encoding='utf8')
    cargo = '\n'.join(line for line in cargo.splitlines() if '.workspace' not in line and line not in ('[lints]', 'workspace = true'))
    cargo = cargo.replace('[package]', '[package]\nversion="0.2.2"\nedition="2024"')
    cargo = cargo.replace('[dependencies]', '[dependencies]\nserde_json="1"')
    cargo = cargo.replace('path = "../', f'path = "{ROOT.as_posix()}/crates/')
    (dst / 'Cargo.toml').write_text(cargo, encoding='utf8')
    for filename, marker, expression, counter in [
        ('native_view.rs', 'self.last[i].clone()', '&self.last[i]', 0),
        ('native_view.rs', 'output(v.clone())?', '&*v', 1),
        ('worker/arrays.rs', 'unwrap_or_else(|| value.clone())', 'value', 2),
    ]:
        path = dst / 'src' / filename
        text = path.read_text(encoding='utf8')
        if counter == 1:
            text = replace_once(text, 'let values = self.evaluate(&plan.slots, &root, &[])?;', 'let mut values = self.evaluate(&plan.slots, &root, &[])?;')
            text = replace_once(text, 'for (i, v) in values.iter().enumerate() {',
                                'for (i, v) in values.iter_mut().enumerate() {')
            text = replace_once(text, 'patch.entries.push((i, output(v.clone())?));', '''
                if crate::probe::delta() && !self.last.is_empty() {
                    if !self.deps[i].source.affected(&self.dirty) {
                        std::mem::swap(v, &mut self.last[i]);
                        continue;
                    }
                    if self.last[i] == *v { continue; }
                }
                patch.entries.push((i, output(v.clone())?));''')
        kind = 'Value' if counter == 2 else 'Scalar'
        sample = f'if let {kind}::String(s) = {expression} {{ crate::probe::record({counter},s.len()); }}'
        updated = ('unwrap_or_else(|| { ' + sample + ' value.clone() })' if counter == 2
                   else '{ ' + sample + ' ' + marker + ' }')
        if counter == 0:
            # Valid only for the asserted flat, read-only, unguarded string plan.
            updated = ('if crate::probe::delta() { Scalar::String(String::new()) } else '
                       + updated)
        path.write_text(replace_once(text, marker, updated), encoding='utf8')
    with (dst / 'src/lib.rs').open('a', encoding='utf8') as lib:
        lib.write('\npub mod probe;\n')
    shutil.copyfile(Path(__file__).with_name('native_probe.rs'), dst / 'src/probe.rs')
    command = ['cargo', 'build', '--release', '--offline', '--target-dir', str(ROOT / 'target/native-dispatch/target'),
               '--message-format=json-render-diagnostics', '-p', 'ruvue-native-probe']
    result = subprocess.run(command, cwd=OUT, check=True, stdout=subprocess.PIPE, encoding='utf8')
    exe, = (Path(msg['executable']) for msg in map(json.loads, result.stdout.splitlines())
            if msg['reason'] == 'compiler-artifact' and msg.get('executable')
            and msg['target']['name'] == 'ruvue-native-probe')
    return exe


def sample(exe, mode, size, kind, phase):
    with subprocess.Popen([exe, mode, str(size), phase, kind], cwd=OUT,
                          stdin=subprocess.PIPE, stdout=subprocess.PIPE, text=True) as child:
        try:
            if child.stdout.readline().strip() != 'ready':
                raise RuntimeError(f'{mode} failed during warmup')
            process = psutil.Process(child.pid)
            initial = process.memory_info()
            before = getattr(initial, "private", initial.rss)
            print('go', file=child.stdin, flush=True)
            row = json.loads(child.stdout.readline())
            if child.stdout.readline().strip() != 'ready':
                raise RuntimeError('missing measurement barrier')
            memory = process.memory_info()
            print('done', file=child.stdin, flush=True)
            if child.wait(timeout=10):
                raise RuntimeError('teardown failed')
        finally:
            if child.poll() is None:
                child.kill()
    return dict(row, mode=mode, size=size, kind=kind, phase=phase,
                private=getattr(memory, "private", None), peak=getattr(memory, "peak_wset", None), before=before)


def measure(exe):
    rows = []
    for kind, size in [('sparse', 2), ('sparse', 100), ('sparse', 1000),
                       ('sparse', 10000), ('periodic', 1000), ('dense', 1000), ('list', 10000)]:
        layout = kind == 'list'
        modes = (['frame', 'batch', 'split'] if layout else
                 ['worker', 'direct', 'worker-delta', 'direct-delta'])
        for run in range(6 if layout else 7):
            phase = 'count' if not layout and run == 6 else 'time'
            for mode in modes[run % len(modes):] + modes[:run % len(modes)]:
                row = sample(exe, mode, size, kind, phase)
                if phase == 'count':
                    steps = row['samples']
                    changed = {'dense': size * steps, 'sparse': 2 * steps,
                               'periodic': 2 * steps + (size - 2) * (steps // 5)}[kind]
                    cached = (size - 2) * steps if kind == 'sparse' else 0
                    copies = [0 if mode.endswith('delta') else cached,
                              changed if mode.endswith('delta') else size * steps,
                              changed if mode.startswith('worker') else 0]
                    if row['copies'][:3] != copies:
                        raise RuntimeError(row)
                rows.append(dict(row, run=run))
            if layout:
                images = [(OUT / (m + '.rgba')).read_bytes() for m in modes]
                if images[0] != images[1] or images[0] != images[2] or len(images[0]) != 128000:
                    raise RuntimeError('pixel mismatch')
        for mode in modes:
            group = [r for r in rows if (r['mode'], r['size'], r['kind']) == (mode, size, kind)]
            times = [r for r in group if r['phase'] == 'time']
            ns = [statistics.median(r['ns'][i] for r in times) for i in range(3)]
            mb = [round(statistics.median(r[k] for r in times)/2**20, 2) if times[0][k] is not None else None for k in ['private','peak']]
            print(kind, size, mode, ns, mb, group[-1]['passes'], flush=True)
    (OUT / 'results.json').write_text(json.dumps(rows, indent=2), encoding='utf8')


if __name__ == '__main__':
    base = OUT
    base.mkdir(parents=True, exist_ok=True)
    if len(sys.argv) == 3:
        OUT = Path(sys.argv[2]).resolve()
        OUT.mkdir(parents=True, exist_ok=False)
    else:
        OUT = Path(tempfile.mkdtemp(prefix='run-', dir=base))
    print(OUT, flush=True)
    measure(build(sys.argv[1]))
