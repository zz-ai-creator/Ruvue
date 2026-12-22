"""Full-coverage four-renderer comparison of the fixed round-rect samples."""
import hashlib
import json
import subprocess
from pathlib import Path

from PIL import Image, ImageChops
from playwright.sync_api import sync_playwright

ROOT = Path(__file__).resolve().parents[1]
APP = ROOT / 'examples/browser-defaults/Corners.rv'
OUT = ROOT / 'target/browser-defaults/Corners'
ENGINES = ('native', 'plugin', 'webview')
SIZE = (1200, 1000)
GALLERIES = {'Corners': (12, 10, 100, 0), **{
    f'{prefix}{s}': (10, 10, s, 1)
    for prefix in ('Corners', 'CornersExtra') for s in (72, 96, 112)
}}


def boxes(gallery):
    """Assign the outer guard pixels to edge cells for full-canvas fixtures."""
    cols, rows, side, pad = GALLERIES[gallery]
    for j in range(rows):
        for i in range(cols):
            yield (pad + i*side if i else 0, pad + j*side if j else 0,
                   pad + (i+1)*side + (pad if i+1 == cols else 0),
                   pad + (j+1)*side + (pad if j+1 == rows else 0))


def render(cli, executable, reference, plugin_html, gallery):
    cols, rows, side, pad = GALLERIES[gallery]
    width, height = cols*side, rows*side
    canvas = width+16, height+16
    app = APP.with_name(gallery+'.rv')
    out = OUT.parent/gallery
    out.mkdir(parents=True, exist_ok=True)
    source = app.read_text('utf8')
    chrome = reference(source).replace('main{width:1040px;height:1072px}',
                                      f'main{{width:{canvas[0]}px;height:{canvas[1]}px}}')
    with sync_playwright() as pw:
        browser = pw.chromium.launch(executable_path=str(executable))
        for name, html in [('chrome', chrome), ('plugin', plugin_html(app))]:
            page = browser.new_page(viewport=dict(zip(('width', 'height'), canvas)),
                                    device_scale_factor=1, locale='zh-CN')
            page.set_content(html)
            grid = page.locator('.corners')
            if grid.locator('.patch').count() != cols*rows or grid.bounding_box() != dict(
                    x=8, y=8, width=width, height=height):
                raise ValueError(f'{name} {gallery} layout changed')
            page.screenshot(path=out/f'{name}.png', clip=None if pad else grid.bounding_box())
            page.close()
        browser.close()
    subprocess.run([cli, 'render', app, '--scale', '1', '--output', out/'canvas.png',
                    '--json'], check=True, stdout=subprocess.PIPE)
    with Image.open(out/'canvas.png') as im:
        if im.size != canvas:
            raise ValueError(f'Ruvis {gallery} canvas changed: {im.size}')
        (im if pad else im.crop((8, 8, width+8, height+8))).save(out/'native.png')


def compare(images, gallery='Corners'):
    cols, rows, side, pad = GALLERIES[gallery]
    expected = cols*side+2*pad, rows*side+2*pad
    full_size = cols*side+16, rows*side+16
    size = full_size if pad else expected
    if any(im.size != size for im in images.values()):
        raise ValueError('Unexpected corner grid dimensions')
    if pad:
        # Keep every cell plus the AA fringe. The outside canvas padding
        # includes the rounded frame of the VS Code workbench.
        margin = 8 - pad
        images = {k: im.crop((margin, margin, size[0]-margin, size[1]-margin))
                  for k, im in images.items()}
    diffs = {name: ImageChops.difference(images['chrome'], images[name]) for name in ENGINES}
    rows = {}
    for i, box in enumerate(boxes(gallery)):
        row = rows[f'arc{i}'] = {}
        for name, diff in diffs.items():
            cell = diff.crop(box)
            pixels = cell.get_flattened_data()
            row[name] = [sum(any(v) for v in pixels), sum(sum(v) for v in pixels),
                         max(hi for lo, hi in cell.getextrema())]
    return rows


def unexpected_native_pixel(images, allowed, gallery):
    """Return the first new RGB mismatch in original screenshot coordinates."""
    diff = ImageChops.difference(images['chrome'], images['native'])
    for x, y, r, g, b in allowed:
        if images['native'].getpixel((x, y)) == (r, g, b):
            diff.putpixel((x, y), (0, 0, 0))
    margin = 8 - GALLERIES[gallery][3] if GALLERIES[gallery][3] else 0
    if margin:
        diff = diff.crop((margin, margin, diff.width-margin, diff.height-margin))
    bounds = diff.getbbox()
    if bounds:
        y = bounds[1]
        x = next(x for x in range(bounds[0], bounds[2]) if any(diff.getpixel((x, y))))
        return x + margin, y + margin


def run(cli, executable, reference, plugin_html, gallery='Corners'):
    render(cli, executable, reference, plugin_html, gallery)
    out = OUT.parent/gallery
    app = APP.with_name(gallery+'.rv')
    lock_path = app.with_name(gallery.lower()+'-lock.json')
    images = {k: Image.open(out/f'{k}.png').convert('RGB') for k in ('chrome', *ENGINES)}
    rows = compare(images, gallery)
    hashes = dict(source=hashlib.sha256(app.read_text('utf8').encode()).hexdigest(),
                  chrome=hashlib.sha256(images['chrome'].tobytes()).hexdigest())
    totals = {name: dict(samples=len(rows), identical=sum(r[name][0] == 0 for r in rows.values()),
                         differentPixels=sum(r[name][0] for r in rows.values()),
                         maxChannelError=max(r[name][2] for r in rows.values())) for name in ENGINES}
    (out/'report.json').write_text(json.dumps(dict(**hashes, totals=totals, rows=rows), indent=2))
    print(gallery, totals)
    html = ['<!doctype html><meta charset="utf-8"><title>非对称圆角</title>',
            '<style>body{font:16px system-ui;margin:32px}td,th{padding:8px;text-align:center}'
            'tr:nth-child(even){background:#eef2f6}td div{margin:auto;background-color:white;width:100px;height:100px}</style>',
            f'<h1>非对称圆角 · {len(rows)} 项 · {GALLERIES[gallery][2]}px</h1><p>数字为完整区域统计。数字依次为差异像素、RGB 绝对误差和最大通道误差。</p>',
            '<table><tr><th>样例</th><th>Chrome</th><th>Ruvis</th><th>插件 HTML</th><th>VS Code Webview</th></tr>']
    regions = list(boxes(gallery))
    for i, (key, row) in enumerate(rows.items()):
        html.append(f'<tr><th>{key}</th>')
        x, y, right, bottom = regions[i]
        pad = GALLERIES[gallery][3]
        margin = 8-pad if pad else 0
        for name in ('chrome', *ENGINES):
            label = '基准' if name == 'chrome' else ' / '.join(map(str, row[name]))
            html.append(f'<td><div style="width:{right-x}px;height:{bottom-y}px;background-image:url({name}.png);background-position:-{x+margin}px -{y+margin}px"></div>{label}</td>')
        html.append('</tr>')
    (out/'index.html').write_text(''.join(html)+'</table>', 'utf8')
    lock = json.loads(lock_path.read_text('utf8'))
    errors = [f'{gallery} {k} changed' for k, v in hashes.items() if lock[k] != v]
    unexpected = unexpected_native_pixel(images, lock['nativePixels'], gallery)
    if unexpected is not None:
        errors.append(f'{gallery} new native RGB difference at {unexpected}')
    for key, row in rows.items():
        for name, metrics in row.items():
            if any(v > limit for v, limit in zip(metrics, lock['rows'][key][name], strict=True)):
                errors.append(f'{gallery} {key} {name} regressed to {metrics}')
    return totals, errors
