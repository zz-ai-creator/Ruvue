"""Capture the pinned Chrome round-rect shaders in isolated Windows test profiles."""
import ctypes as ct
import hashlib
import io
import json
import os
import re
import struct
import tempfile
from pathlib import Path

from PIL import Image
from playwright.sync_api import sync_playwright
from trace_corners import APP, GALLERIES, TRACE_DIR, gate

OUT = TRACE_DIR / 'shaders'
PTR = ct.c_void_p
DIS = ct.WinDLL('d3dcompiler_47.dll').D3DDisassemble
DIS.argtypes = [ct.c_char_p, ct.c_size_t, ct.c_uint, ct.c_char_p, ct.POINTER(PTR)]
DIS.restype = ct.c_long


def assembly(raw):
    blob = PTR()
    if DIS(raw, len(raw), 0, None, ct.byref(blob)) != 0:
        return ''
    # ID3DBlob::GetBufferPointer and IUnknown::Release.
    table = ct.cast(blob, ct.POINTER(ct.POINTER(PTR)))[0]
    try:
        return ct.string_at(ct.WINFUNCTYPE(PTR, PTR)(table[3])(blob)).decode()
    finally:
        ct.WINFUNCTYPE(ct.c_ulong, PTR)(table[2])(blob)


def shaders(profile):
    found = set()
    for file in (profile / 'GrShaderCache').glob('data_*'):
        data = file.read_bytes()
        for match in re.finditer(b'DXBC', data):
            start = match.start()
            if len(data) - start < 32:
                continue
            n = struct.unpack_from('<I', data, start + 24)[0]
            if not 32 <= n <= len(data) - start:
                continue
            raw = data[start:start+n]
            asm = assembly(raw)
            # Identify candidates by arc equation and linear-coverage branch.
            if all(op in asm for op in ('ps_5_0', 'l(-2.000000)', 'deriv_rtx_coarse',
                                       'deriv_rty_coarse', 'add_sat', 'movc', 'noperspective')):
                key = hashlib.sha256(raw).hexdigest()
                (OUT / (key + '.asm')).write_text(asm, 'utf8')
                found.add(key)
    return sorted(found)


def capture(pw, exe, gallery, square=False):
    cols, rows, side, pad = GALLERIES[gallery]
    width, height = cols * side + 16, rows * side + 16
    source = APP.with_name(gallery + '.rv').read_text('utf8')
    html = gate['reference'](source).replace('main{width:1040px;height:1072px}',
                                              f'main{{width:{width}px;height:{height}px}}')
    if square:
        html += '<style>.patch{border-radius:0!important}</style>'
    with tempfile.TemporaryDirectory(dir=OUT) as directory:
        profile = Path(directory)
        dump = profile / 'dumps'
        dump.mkdir()
        context = pw.chromium.launch_persistent_context(
            directory, executable_path=exe, viewport=dict(width=width, height=height),
            device_scale_factor=1, locale='zh-CN',
            env=dict(os.environ, ANGLE_SHADER_DUMP_PATH=str(dump)),
            args=['--enable-angle-features=dumpShaderSource,dumpTranslatedShaders'])
        try:
            page = context.pages[0]
            page.set_content(html)
            bounds = page.locator('.corners').bounding_box()
            assert bounds == dict(x=8, y=8, width=width-16, height=height-16)
            png = page.screenshot(clip=None if pad else bounds)
            digest = hashlib.sha256(Image.open(io.BytesIO(png)).convert('RGB').tobytes()).hexdigest()
            lock = json.loads(APP.with_name(gallery.lower() + '-lock.json').read_text('utf8'))
            matches = digest == lock['chrome']
            if (square and matches) or (not square and not matches):
                raise ValueError(f'Unexpected screenshot: {gallery}, square={square}')
            page.wait_for_timeout(2200)  # Allow asynchronous shader cache writes.
        finally:
            context.close()
        stages = []
        for path in dump.glob('*.essl'):
            if 'varccoord' in path.read_text('utf8'):
                stages.append(path.stem)
                for f in (path, path.with_suffix('.translated')):
                    (OUT / f.name).write_bytes(f.read_bytes())
        return dict(rgb=digest, stages=sorted(stages), dxbc=shaders(profile))


if __name__ == '__main__':
    OUT.mkdir(parents=True, exist_ok=True)
    with sync_playwright() as pw:
        exe = str(gate['pinned_browser']())
        results = {}
        for name in [*GALLERIES, 'square']:
            results[name] = capture(pw, exe, 'Corners112' if name == 'square' else name,
                                    square=name == 'square')
            print(name, results[name]['stages'], results[name]['dxbc'], flush=True)
        (OUT / 'summary.json').write_text(json.dumps(results, indent=2), 'utf8')
