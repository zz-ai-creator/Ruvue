"""Render fixed-size CSS cells and replay the same native control gestures on four surfaces."""
import base64
import hashlib
import json
from pathlib import Path
import io
import subprocess
import time

from PIL import Image, ImageChops
from playwright.sync_api import sync_playwright

ROOT = Path(__file__).resolve().parents[1]
APP = ROOT / 'examples/browser-defaults/Matrix.rv'
OUT = ROOT / 'target/browser-defaults/matrix'
SCALES = (1, 1.5, 2)
CELLS = ('Arial 12', 'Times New Roman 24', '微软雅黑 18', 'Consolas 16',
         '104 × 32', '288 × 64', 'Grid / Flex')
CONTROLS = ('first', 'second', 'locked')
STEPS = [('初始', None, '000'), ('选中 A', 0, '100'), ('同时选中', 1, '110'),
         ('取消 A', 0, '010'), ('空格键恢复 A', 'Space', '110'), ('点击禁用项', 2, '110')]
ENGINES = ('chrome', 'native', 'plugin', 'webview')


def folder(scale):
    path = OUT / str(scale)
    path.mkdir(exist_ok=True, parents=True)
    return path


def replay(page, frame, cdp, scale, engine):
    frame.evaluate('document.fonts.ready')
    root = frame.locator('.matrix')
    box = root.bounding_box()
    if frame.evaluate('devicePixelRatio') != scale or (box['width'], box['height']) != (640, 384):
        raise ValueError(f'{engine} device scale or canvas size changed: {box} DPR {frame.evaluate("devicePixelRatio")}')
    for i, (_, target, expected) in enumerate(STEPS):
        if target == 'Space':
            page.keyboard.press('Space')
        elif target is not None:
            point = frame.locator('#'+CONTROLS[target]).bounding_box()
            page.mouse.click(point['x'] + point['width']/2, point['y'] + point['height']/2)
            page.mouse.move(box['x']+310, box['y']+300)
        state = frame.evaluate("Array.from(document.querySelectorAll('.matrix input'), e => +e.checked).join('')")
        if state != expected or not frame.locator('#locked').is_disabled():
            raise ValueError(f'{engine} {scale} step {i}: {state} != {expected}')
        prev = None
        for _ in range(12):
            page.wait_for_timeout(150)
            if engine == 'webview':
                png = base64.b64decode(cdp.send('Page.captureScreenshot', dict(
                    format='png', fromSurface=True, captureBeyondViewport=False, clip=dict(**box, scale=1)))['data'])
            else:
                png = page.screenshot()
            if png == prev:
                break
            prev = png
        else:
            raise RuntimeError('Unstable capture: '+engine)
        (folder(scale)/f'{engine}-{i}.png').write_bytes(png)


def webview(page, session, scale):
    (session/'request').write_text('Matrix')
    cdp = page.context.new_cdp_session(page)
    cdp.send('Emulation.setDeviceMetricsOverride', dict(width=2404, height=1350,
                                                       deviceScaleFactor=scale, mobile=False))
    page.wait_for_timeout(3800)
    deadline = time.monotonic()+35
    while time.monotonic() < deadline:
        page.wait_for_timeout(400)
        frame = next((f for f in page.frames if f.url.startswith('vscode-webview:')
                      and f.locator('.matrix #locked').count()), None)
        if frame:
            break
    else:
        raise RuntimeError('Matrix panel not found')
    page.wait_for_timeout(800)
    print('Webview',scale,frame.evaluate('devicePixelRatio'),flush=True)
    replay(page, frame, cdp, scale, 'webview')
    print('Image',Image.open(folder(scale)/'webview-0.png').size,flush=True)
    cdp.detach()


def native(cli, scale):
    path = folder(scale)
    actions = []
    for i, (_, target, _) in enumerate(STEPS):
        if target == 'Space':
            actions.append({'key':'Space'})
        elif target is not None:
            point = [340+40*target, 336]
            actions.extend([{'pointerDown':point}, {'pointerUp':point}, {'pointerMove':[310, 300]}])
        actions.extend({'inspect':name.title()} for name in CONTROLS)
        actions.append({'screenshot':str(path/f'native-{i}.png')})
    scenario = path/'scenario.json'
    scenario.write_text(json.dumps(actions, indent=2))
    result = subprocess.run([cli, 'test', APP, '--scale', str(scale), '--scenario', scenario, '--json'],
                            capture_output=True, encoding='utf8')
    if result.returncode:
        raise RuntimeError(result.stdout+result.stderr)
    steps = json.loads(result.stdout)['steps']
    checks = [step['semantics'] for step in steps if step['action']=='inspect']
    for i, (_, _, expected) in enumerate(STEPS):
        group = checks[i*3:i*3+3]
        if ''.join(str(int(item['checked'])) for item in group) != expected or not group[2]['disabled']:
            raise ValueError(f'Ruvis state mismatch: {scale} step {i}')


def render(cli, executable, reference, plugin_html):
    source = APP.read_text('utf8')
    chrome = reference(source).replace('main{width:1040px;height:1072px}', 'main{width:640px;height:384px}')
    with sync_playwright() as pw:
        browser = pw.chromium.launch(executable_path=str(executable))
        for scale in SCALES:
            native(cli, scale)
            for engine, html in [('chrome',chrome), ('plugin',plugin_html(APP))]:
                page = browser.new_page(viewport=dict(width=640,height=384), device_scale_factor=scale, locale='zh-CN')
                page.set_content(html)
                replay(page, page, None, scale, engine)
                page.close()
        browser.close()



def compare():
    """Compare edge-inset cells. A state only counts its interactive cell once."""
    result = {}
    for scale in SCALES:
        entries = {}
        for i, name in enumerate((*CELLS, *(step[0] for step in STEPS))):
            index = min(i, len(CELLS))
            frame = i-index
            x, y = (index%2)*320, (index//2)*96
            region = tuple(int(scale*v) for v in (x+4, y+4, x+316, y+92))
            images = {}
            for engine in ENGINES:
                with Image.open(folder(scale)/f'{engine}-{frame}.png') as image:
                    if image.size != (640*scale, 384*scale):
                        raise ValueError(f'{engine} {scale}x unexpected physical size {image.size}')
                    images[engine] = image.convert('RGB').crop(region)
            ref = images['chrome']
            sample = dict(chrome=hashlib.sha256(ref.tobytes()).hexdigest())
            for engine in ENGINES[1:]:
                diff = ImageChops.difference(ref, images[engine])
                raw = diff.tobytes()
                count = sum(any(px) for px in zip(*(b.tobytes() for b in diff.split())))
                sample[engine] = [count, sum(raw), max(raw)]
            entries[name] = sample
        result[str(scale)] = entries
    return result


def check(actual, expected):
    failures = []
    if actual.keys() != expected.keys():
        return ['DPI inventory changed']
    for scale, rows in actual.items():
        if list(rows) != list(expected[scale]):
            failures.append(f'{scale}x matrix cases changed')
            continue
        for name, sample in rows.items():
            limit = expected[scale][name]
            if sample['chrome'] != limit['chrome']:
                failures.append(f'{scale}x {name} reference changed')
            for engine in ENGINES[1:]:
                if any(a>b for a,b in zip(sample[engine], limit[engine], strict=True)):
                    failures.append(f'{scale}x {name} {engine}: {sample[engine]} exceeds {limit[engine]}')
    return failures

def report(data):
    expected = json.loads((APP.parent/'matrix-lock.json').read_text('utf8'))
    errors = check(data, expected)
    totals = {}
    html = ['''<!doctype html><meta charset="utf-8"><title>Ruvue · 缩放与交互</title>
<style>
body{max-width:1480px;margin:28px auto;padding:0 16px;color:#213849;font:14px/1.55 system-ui}
table{width:100%;border-collapse:collapse}th,td{text-align:left;padding:8px;border-bottom:1px solid #d9e3ec}
th{background:#deedf3;position:sticky;top:0}td img{display:block;width:312px;height:88px}
b{color:#ab4317}small{color:#647684}a{color:#006a67}h2{margin-top:32px}
#diff:checked~section .same{display:none}</style>
<h1>多倍率、排版与原生交互</h1>
<p>每档 7 个静态区域和 6 个复选框状态。每格按 312 × 88 CSS 像素展示，点击图片可查看原始分辨率。差异按物理像素计算。</p>
<p>复选框从左到右为 A、B、禁用项。四端使用相同的鼠标和空格键操作，逐步检查选中状态。插件仅使用浏览器原生交互，不运行组件脚本。</p>
<a href="../index.html">返回基础样例</a>　<input type="checkbox" id="diff"><label for="diff">只显示差异</label>''']
    for scale in SCALES:
        rows = data[str(scale)]
        summary = {}
        for name in ENGINES[1:]:
            values = [v[name][0] for v in rows.values()]
            summary[name] = dict(samples=len(values), identical=values.count(0), differentPixels=sum(values))
        totals[str(scale)] = summary
        print(f'{scale}x', summary, flush=True)
        html.append(f'<section><h2>{scale*100:g}% · {scale*96:g} DPI</h2><table><thead><tr><th>样例</th>'
                    '<th>Chrome</th><th>Ruvis</th><th>插件 HTML</th><th>VS Code Webview</th></tr></thead><tbody>')
        for i, (label, row) in enumerate(rows.items()):
            idx = min(i,len(CELLS))
            x, y = idx%2*320, idx//2*96
            box = tuple(int(scale*v) for v in (x+4,y+4,x+316,y+92))
            changed = any(row[n][0] for n in ENGINES[1:])
            html.append(f'<tr class="{"changed" if changed else "same"}"><td>{label}</td>')
            for name in ENGINES:
                with Image.open(folder(scale)/f'{name}-{i-idx}.png') as im:
                    encoded = io.BytesIO()
                    im.crop(box).save(encoded, format='PNG')
                src = 'data:image/png;base64,'+base64.b64encode(encoded.getvalue()).decode()
                status = '基准'
                if name != 'chrome':
                    count, _, peak = row[name]
                    status = f'<b>{count:,} px</b> <small>最大通道差 {peak}</small>' if count else '一致'
                html.append(f'<td><a href="{scale}/{name}-{i-idx}.png"><img src="{src}" alt="{name}"></a>{status}</td>')
            html.append('</tr>')
        html.append('</tbody></table></section>')
    (OUT/'index.html').write_text(''.join(html),'utf8')
    (OUT/'report.json').write_text(json.dumps(dict(rows=data, totals=totals, errors=errors),
                                             indent=2, ensure_ascii=False),'utf8')
    return totals, errors


def run(cli, executable, reference, plugin_html, capture, settings):
    render(cli, executable, reference, plugin_html)
    for scale in SCALES:
        capture(folder(scale), None, settings, extra=webview, galleries=False, scale=scale)
    return report(compare())
