"""Trace pinned Chrome Ganesh operations for the locked galleries and square controls."""
import hashlib
import io
import json
import runpy
from collections import Counter
from pathlib import Path

from PIL import Image
from playwright.sync_api import sync_playwright

from visual_corners import APP, GALLERIES, OUT

gate = runpy.run_path(str(Path(__file__).with_name('browser-defaults.py')))
TRACE_DIR = OUT.parents[1] / 'round-traces'
CATEGORIES = '-*,skia,disabled-by-default-skia,disabled-by-default-skia.gpu'
OPS = ('SurfaceDrawContext::drawRRect', 'skgpu::ganesh::Device::drawRRect',
       'FillRRectOp', 'CircularRRectOp')


def capture(browser, gallery, square):
    cols, rows, side, pad = GALLERIES[gallery]
    width, height = cols * side + 16, rows * side + 16
    source = APP.with_name(gallery + '.rv').read_text('utf8')
    html = gate['reference'](source).replace(
        'main{width:1040px;height:1072px}', f'main{{width:{width}px;height:{height}px}}')
    if square:
        html += '<style>.patch {border-radius:0!important}</style>'
    page = browser.new_page(viewport=dict(width=width, height=height),
                            device_scale_factor=1, locale='zh-CN')
    # Finish initial browser/UI raster work before opening the trace window.
    page.screenshot()
    session = browser.new_browser_cdp_session()
    events, done = [], []
    session.on('Tracing.dataCollected', lambda e: events.extend(e['value']))
    session.on('Tracing.tracingComplete', lambda e: done.append(True))
    session.send('Tracing.start', dict(categories=CATEGORIES))
    page.set_content(html)
    grid = page.locator('.corners')
    assert grid.locator('.patch').count() == cols * rows
    bounds = grid.bounding_box()
    assert bounds == dict(x=8, y=8, width=width-16, height=height-16)
    png = page.screenshot(clip=None if pad else bounds)
    session.send('Tracing.end')
    for _ in range(200):
        if done:
            break
        page.wait_for_timeout(50)
    if not done:
        raise TimeoutError(gallery)
    session.detach()
    page.close()
    digest = hashlib.sha256(Image.open(io.BytesIO(png)).convert('RGB').tobytes()).hexdigest()
    lock = json.loads(APP.with_name(gallery.lower() + '-lock.json').read_text('utf8'))
    if square and digest == lock['chrome']:
        raise ValueError(f'{gallery} square control unchanged')
    if not square and digest != lock['chrome']:
        raise ValueError(f'{gallery} unexpected reference or control image')
    name = gallery + ('-square' if square else '')
    (TRACE_DIR / (name + '.json')).write_text(json.dumps({'traceEvents': events}), 'utf8')
    counts = Counter(e.get('name') for e in events if e.get('ph') in ('X', 'B'))
    return dict(rgbHash=digest, counts={k: counts[k] for k in OPS})


def main():
    TRACE_DIR.mkdir(parents=True, exist_ok=True)
    with sync_playwright() as pw:
        executable = str(gate['pinned_browser']())
        browser = pw.chromium.launch(executable_path=executable)
        cdp = browser.new_browser_cdp_session()
        gpu = cdp.send('SystemInfo.getInfo')['gpu']
        result = dict(browser=browser.version, renderer=gpu['auxAttributes'].get('glRenderer'),
                      features=gpu['featureStatus'], galleries={})
        browser.close()
        for gallery in GALLERIES:
            pair = {}
            for name in ('rounded', 'square'):
                browser = pw.chromium.launch(executable_path=executable)
                pair[name] = capture(browser, gallery, name == 'square')
                browser.close()
            result['galleries'][gallery] = pair
            print(gallery, *(case['counts']['FillRRectOp'] for case in pair.values()))
    (TRACE_DIR / 'summary.json').write_text(json.dumps(result, indent=2), 'utf8')


if __name__ == '__main__':
    main()
