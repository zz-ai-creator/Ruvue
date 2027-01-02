"""Measure the unstyled control gallery against Chrome, without a CSS reset on controls."""
import argparse
import base64
import ctypes
import hashlib
from importlib.metadata import version
import os
import shutil
import tempfile
import runpy
from html import escape
import re
import json
import subprocess
import xml.etree.ElementTree as ET
from pathlib import Path
from playwright.sync_api import sync_playwright
from PIL import Image, ImageChops

ROOT = Path(__file__).resolve().parents[1]
EXAMPLES = ROOT / "examples/browser-defaults"
OUT = ROOT / "target/browser-defaults"
MEASURE = """() => Object.fromEntries([...document.querySelectorAll('.sample [id]')].map(el=>{
    const box=el.getBoundingClientRect(), cell=el.closest('.sample').getBoundingClientRect()
    const css=getComputedStyle(el)
    return [el.id,{box:[box.x-cell.x,box.y-cell.y,box.width,box.height],
        style:Object.fromEntries(['fontSize','fontFamily','lineHeight','fontWeight','color',
        'backgroundColor','padding','margin','border','boxSizing','overflow','display',
        'appearance','textDecorationLine'].map(k=>[k,css[k]]))}]
}))"""


def reference(source):
    window = ET.fromstring(('<template'+source.split('<template',1)[1].split('</template>')[0]+'</template>').replace(' disabled>', ' disabled="">'))
    window.tag = 'body'
    for el in window.iter():
        el.attrib.pop('v-model', None)
        if el.tag == 'text':
            el.tag = 'span'
        if el.tag == 'switch':
            el.tag = 'div'
        if el.tag == 'img':
            el.set('src', (EXAMPLES / el.get('src')).as_uri())
    css = source.split('<style scoped>')[1].split('</style>')[0]
    return ('<!doctype html><meta charset="utf-8"><style>body{margin:0}'
            'body{width:1040px;height:1072px}.gallery,.cell{box-sizing:border-box}'
            + css + '</style>' + ET.tostring(window, encoding='unicode', method='html'))


LOCK = json.loads((EXAMPLES / 'visual-lock.json').read_text(encoding='utf8'))


def digest(path):
    with path.open('rb') as file:
        return hashlib.file_digest(file, 'sha256').hexdigest()


def verify_files(root, files):
    for name, expected in files.items():
        path = root / name
        if not path.is_file() or digest(path) != expected:
            raise SystemExit(f'Visual environment mismatch: {path} missing or changed')


def pinned_browser():
    env = LOCK['environment']
    if os.name != 'nt' or ctypes.windll.kernel32.GetUserDefaultUILanguage() != env['uiLanguage']:
        raise SystemExit('Visual regression requires Windows with zh-CN UI')
    for name in ('playwright', 'Pillow'):
        if version(name) != env[name]:
            raise SystemExit(f"Visual regression requires {name}=={env[name]}")
    win = Path(os.environ['WINDIR'])
    verify_files(win / 'Fonts', env['fonts'])
    verify_files(win / 'System32', {'dwrite.dll': env['dwrite']})
    build = LOCK['browser']
    cache = ROOT / 'target' / 'visual-chrome' / build
    if not cache.exists():
        source = Path(os.environ.get('RUVUE_CHROME_DIR',
                      Path(os.environ['ProgramFiles']) / 'Google/Chrome/Application'))
        verify_files(source, env['chromeFiles'])
        cache.parent.mkdir(parents=True, exist_ok=True)
        # Never launch the updater or copy a user profile. Publish only a complete copy.
        with tempfile.TemporaryDirectory(dir=cache.parent) as tmp:
            stage = Path(tmp) / 'Application'
            stage.mkdir()
            shutil.copy2(source / 'chrome.exe', stage)
            shutil.copytree(source / build, stage / build, ignore=shutil.ignore_patterns('Installer'))
            verify_files(stage, env['chromeFiles'])
            stage.rename(cache)
    verify_files(cache, env['chromeFiles'])
    return cache / 'chrome.exe'


def rendered_fonts(page):
    session = page.context.new_cdp_session(page)
    session.send('DOM.enable')
    session.send('CSS.enable')
    root = session.send('DOM.getDocument')['root']['nodeId']
    nodes = session.send('DOM.querySelectorAll', {'nodeId': root, 'selector': '*'})['nodeIds']
    fonts = {face['postScriptName'] for node in nodes
             for face in session.send('CSS.getPlatformFontsForNode', {'nodeId': node})['fonts']}
    session.detach()
    return sorted(fonts)


def plugin_html(app):
    return subprocess.check_output(['node', '-e', """
        const fs=require('fs'),path=require('path')
        const {preview}=require('./editors/vscode/preview.cjs')
        const src=fs.readFileSync(process.argv[1],'utf8')
        process.stdout.write(preview(src, name=>require('url').pathToFileURL(
          path.resolve(path.dirname(process.argv[1]),name)).href,'file:'))
    """, app], cwd=ROOT, encoding='utf8')


def measure(cli, app, out, executable=None, webview=None):
    out.mkdir(exist_ok=True, parents=True)

    def run(*params):
        result = subprocess.run([cli, *params, '--json'], capture_output=True, encoding='utf8')
        if result.returncode:
            raise RuntimeError(result.stdout + result.stderr)
        return json.loads(result.stdout)

    source = app.read_text(encoding='utf8')
    tree = run('tree', app)['elements']
    run('render', app, '--scale', '1', '--output', out / 'native.png')
    native = {e['elementId']: e['layoutBounds'] for e in tree if e['elementId']}
    html = plugin_html(app)
    with sync_playwright() as pw:
        browser = (pw.chromium.launch(executable_path=str(executable)) if executable
                   else pw.chromium.launch(channel='chrome'))
        if executable and browser.version != LOCK['browser']:
            raise SystemExit(f'Unexpected Chrome version {browser.version}')
        result = dict(browser=browser.version, elements=run('capabilities')['elements'], rows={})
        for name, content in [('chrome', reference(source)), ('plugin', html)]:
            file = out / (name + '.html')
            file.write_text(content, encoding='utf8')
            page = browser.new_page(viewport=dict(width=1040, height=1072), device_scale_factor=1,
                                    **({'locale': LOCK['environment']['locale']} if executable else {}))
            page.goto(file.as_uri())
            page.evaluate('document.fonts.ready')
            actual = page.evaluate('() => [innerWidth, innerHeight, devicePixelRatio, navigator.language]')
            if executable:
                env = LOCK['environment']
                if actual != [*env['viewport'], env['scale'], env['locale']]:
                    raise SystemExit(f'Unexpected browser geometry or locale: {actual}')
            result.setdefault('surfaces', {})[name] = actual
            page.screenshot(path=out / (name + '.png'))
            for key, data in page.evaluate(MEASURE).items():
                result['rows'].setdefault(key, {})[name] = data
            if executable:
                result.setdefault('fonts', {})[name] = rendered_fonts(page)
            page.close()
        browser.close()
    result['properties'] = sorted(set(re.findall(r'([a-z-]+)\s*:', source.split('<style scoped>')[1])))
    result['tags'] = sample_tags(source)
    if len(result['rows']) != 28 or set(result['rows']) != set(native):
        raise ValueError("Gallery IDs or sample count changed. Check the two render trees.")
    images = {k: Image.open(out / (k + '.png')).convert('RGB') for k in ['chrome','plugin','native']}
    if webview is not None:
        if list(webview) != list(result['rows']):
            raise ValueError('Webview sample IDs or order changed')
        for key, item in webview.items():
            result['rows'][key]['webview'] = item
        images['webview'] = Image.open(out / 'webview.png').convert('RGB')
        result['webviewHost'] = LOCK['webview']
    engines = [name for name in images if name != 'chrome']
    if any(im.size != (1040, 1072) for im in images.values()):
        raise ValueError("Unexpected viewport")
    result['rgbHashes'] = {k: hashlib.sha256(im.tobytes()).hexdigest() for k, im in images.items()}
    for i, (key, row) in enumerate(result['rows'].items()):
        x, y = 26 + i % 4 * 256, 50 + i // 4 * 152
        if key in native:
            b = native[key]
            row['native'] = dict(box=[b['x']-x, b['y']-y, b['width'], b['height']])
        rect = (x, y, x+220, y+92)
        for name in engines:
            if name not in row:
                continue
            diff = ImageChops.difference(images[name].crop(rect),images['chrome'].crop(rect))
            row[name]['differentPixels'] = sum(any(px) for px in zip(*[b.tobytes() for b in diff.split()]))
            raw = diff.tobytes()
            row[name]['rgbError'] = [sum(raw), max(raw)]
            row[name]['delta'] = [a-b for a,b in zip(row[name]['box'],row['chrome']['box'],strict=True)]
    if webview is not None:
        frame = ImageChops.difference(images['chrome'], images['webview'])
        result['webviewOutside'] = sum(any(px) for px in zip(*(b.tobytes() for b in frame.split()))) - sum(
            row['webview']['differentPixels'] for row in result['rows'].values())
    for name in engines:
        rows = result['rows']
        equal = sum(row.get(name, {}).get('differentPixels') == 0 for row in rows.values())
        print(app.name, name, equal, 'pixel-identical samples out of', len(rows))
    (out / 'report.json').write_text(json.dumps(result, indent=2), encoding='utf8')


def check_pixels(folder, result, limits):
    expected = limits[folder]
    errors = []
    for engine in ('chrome', 'plugin'):
        if result['fonts'][engine] != expected['fonts']:
            errors.append(f"{folder}/{engine} rendered fonts changed: {result['fonts'][engine]}")
    if list(result['rows']) != expected['order']:
        errors.append(folder + ' sample order changed')
    if result['rgbHashes']['chrome'] != expected['chromeRGB']:
        errors.append(folder + ' Chrome reference changed; inspect fonts, browser and fixtures')
    if result['rgbHashes']['plugin'] != result['rgbHashes']['chrome']:
        errors.append(folder + ' plugin full frame differs from Chrome')
    engines = ['native', 'plugin']
    if 'webview' in expected:
        engines.append('webview')
        if result.get('webviewOutside', float('inf')) > expected['webviewOutside']:
            errors.append(folder + ' Webview outside sample budget exceeded')
    for key, row in result['rows'].items():
        for name in engines:
            sample = row.get(name, {})
            actual = sample.get('differentPixels')
            limit = expected[name].get(key, 0)
            if actual is None or actual > limit:
                errors.append(f"{folder}/{key}/{name}: {actual} > {limit}")
            if name == 'webview' and actual is not None:
                if sample['box'] != row['chrome']['box']:
                    errors.append(f'{folder}/{key} Webview layout changed')
                for prop in ('fontSize', 'lineHeight'):
                    if sample['style'][prop] != row['chrome']['style'][prop]:
                        errors.append(f'{folder}/{key} Webview {prop} changed')
            if name in ('native', 'webview') and actual is not None:
                budget = expected['rgbError' if name == 'native' else 'webviewError']
                for metric, value, cap in zip(('total RGB error', 'max channel error'),
                                              sample['rgbError'], budget.get(key, [0, 0]), strict=True):
                    if value > cap:
                        errors.append(f'{folder}/{key}/{name} {metric}: {value} > {cap}')
    return errors


def sample_tags(source):
    template = source.split('<template',1)[1].split('>',1)[1].split('</template>')[0]
    return sorted(set(re.findall(r'<([a-z0-9]+)\b', template)))


def check_inventory(folder, elements, tags):
    current = json.loads((ROOT / 'docs/reference/capabilities.json').read_bytes())['elements']
    frozen = set(LOCK['elements'])
    errors = []
    if sorted(elements) != sorted(current) or not frozen.issubset(current):
        errors.append(folder + ' component inventory changed')
    # path is an SVG child, not a standalone Ruvue component.
    expected = {'div', 'text', 'img', 'textarea'} if folder == 'Css' else (
        (frozen - {'dialog', 'surface'}) | {'path'})
    if sorted(tags) != sorted(expected):
        errors.append(folder + ' sample inventory changed')
    return errors


def report(strict, check=False, matrix=None, corners=None):
    limits = LOCK
    regressions = []
    totals = {}
    pages = []
    mismatches = []
    for folder, title in [('App', '基础控件'), ('Css', 'CSS Lite')]:
        root = OUT / folder
        result = json.loads((root / 'report.json').read_text(encoding='utf8'))
        if check:
            expected = limits[folder]
            regressions.extend(check_inventory(folder, result['elements'], result['tags']))
            if result['properties'] != expected['properties'] or sorted(result['rows']) != expected['samples']:
                regressions.append(folder + " coverage changed")
            regressions.extend(check_pixels(folder, result, limits))
        summary = []
        labels = {'native': 'Ruvis', 'plugin': '插件 HTML'}
        if 'webviewHost' in result:
            labels['webview'] = 'VS Code Webview'
        for engine, label in labels.items():
            total = sum(row[engine]['differentPixels'] for row in result['rows'].values() if engine in row)
            totals.setdefault(folder, {})[engine] = dict(
                samples=len(result['rows']), differentPixels=total,
                identical=sum(row.get(engine, {}).get('differentPixels') == 0 for row in result['rows'].values()))
            before = sum(limits[folder][engine].values())
            summary.append(f'{label}　{before:,} → {total:,} px')
        if 'webview' in labels:
            totals[folder]['webview']['outsideSamples'] = result['webviewOutside']
            summary.append(f"Webview 样例外另有 {result['webviewOutside']:,} px 差异")
        images = {}
        for name in ('chrome', *labels):
            images[name] = base64.b64encode((root / (name + '.png')).read_bytes()).decode()
        rows = []
        for i, (key, row) in enumerate(result['rows'].items()):
            x, y = 26 + i % 4 * 256, 50 + i // 4 * 152
            changed = any(row.get(n, {}).get('differentPixels') != 0 for n in labels)
            if changed:
                mismatches.append(key)
            details = '<br>'.join(escape(k + ' = ' + v) for k,v in row['chrome']['style'].items())
            cells = []
            for name in images:
                item = row.get(name)
                if not item:
                    cells.append('<td>未生成</td>')
                    continue
                size = ' × '.join(f'{v:.2f}' for v in item['box'][2:])
                count = item.get('differentPixels', 0)
                status = '基准'
                if name != 'chrome':
                    before = limits[folder][name].get(key, 0)
                    status = f'{before:,} → {count:,} px' if before or count else '一致'
                cells.append(f'<td><div class="{name}" style="background-position:-{x}px -{y}px"></div>'
                             f'{size} <b class="diff{bool(count)}">{status}</b></td>')
            rows.append(f'<tr class="changed{changed}"><td><details><summary>{escape(key)}</summary>'
                        f'{details}</details></td>{"".join(cells)}</tr>')
        images_css = ''.join(f'#{folder} .{name}{{background-image:url(data:image/png;base64,{data})}}'
                             for name,data in images.items())
        pages.append(f'<section id="{folder}"><style>{images_css}</style><h2>{title}</h2>'
                     + '<p>差异像素合计　' + '　　 '.join(summary) + '</p>' +
                     f'<details><summary>声明清单</summary>{escape(", ".join(result["properties"]))}</details>'
                     '<table><thead><tr><th>样例 / Chrome 样式</th><th>Chrome</th>'
                     + ''.join(f'<th>{label}</th>' for label in labels.values())
                     + '</tr></thead><tbody>' + ''.join(rows) + '</tbody></table></section>')
    html = """<!doctype html><meta charset="utf-8"><title>Ruvue · Chrome 对照</title>
<style>
body{max-width:1370px;margin:32px auto;padding:0 20px;font:14px/1.6 system-ui;color:#183438}
table{border-collapse:collapse;width:100%;margin-top:14px}td,th{text-align:left;padding:10px;border-bottom:1px solid #d8e3e2}
th{position:sticky;top:0;background:#e2efee}td{font-size:12px}td:first-child{width:24%}
td div{width:220px;height:92px;background-repeat:no-repeat}b{margin-left:8px;color:#147163}
.diffTrue{color:#ae4810}summary,label,a{cursor:pointer;color:#11645b}summary{font-size:14px;font-weight:600}
#changes:checked~section .changedFalse{display:none}section{margin-top:28px}
</style><h1>Ruvue · Chrome 默认样式对照</h1>"""
    if 'webviewHost' in result:
        host = result['webviewHost']
        html += f"<p>真实 VS Code {host['version']} · Chromium {host['chromium']} · {host['theme']} · zh-CN</p>"
    html += (f'<p>Chrome {result["browser"]}　1040 × 1072　1×　每格比较 220 × 92 RGB 像素。'
             '尺寸单位为 CSS px。变换样例的原生尺寸取布局框，浏览器取变换后的外接框。</p>'
             '<p>箭头表示锁定基准的差异像素数 → 当前差异像素数，越低越好。插件列用 Chrome 加载插件生成的 HTML。switch 仅比较静态文字。'
             '此表不包含弹窗和原生表面。点击样例名可看 Chrome 计算样式。</p>'
             '<input type="checkbox" id="changes"><label for="changes">只看差异</label>'
             '　<a href="#App">控件</a>　<a href="#Css">CSS Lite</a>')
    if matrix:
        totals['matrix'], failures = matrix
        regressions.extend(failures)
        if strict and any(v['differentPixels'] for group in totals['matrix'].values() for v in group.values()):
            mismatches.append('matrix')
        html += '<p><a href="matrix/index.html">查看新增 39 项 · 不同 DPI、字体、尺寸、嵌套布局和动态交互</a></p>'
    for gallery, (counts, failures) in (corners or {}).items():
        totals[gallery] = counts
        regressions.extend(failures)
        if strict and any(v['differentPixels'] for v in counts.values()):
            mismatches.append(gallery)
        html += f'<p><a href="{gallery}/index.html">{gallery} · 非对称圆角 {counts["native"]["samples"]} 项</a></p>'
    (OUT / 'index.html').write_text(html + ''.join(pages), encoding='utf8')
    print(OUT / 'index.html')
    if check:
        if strict and mismatches:
            regressions.append('RGB mismatch: ' + ', '.join(mismatches))
        summary = dict(browser=limits['browser'], environment=limits['environment'],
                       webview=limits['webview'], results=totals, passed=not regressions, regressions=regressions)
        (OUT / 'regression.json').write_text(json.dumps(summary, indent=2), encoding='utf8')
    if regressions:
        raise SystemExit("Review against the reference machine:\n" + "\n".join(regressions))
    if strict and mismatches:
        raise SystemExit('RGB mismatch: ' + ', '.join(mismatches))



if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--cli', default='ruvue')
    parser.add_argument('--check', action='store_true', help='Flag new or larger differences against the recorded environment')
    parser.add_argument('--strict', action='store_true', help='Fail on any RGB mismatch')
    args = parser.parse_args()
    (OUT / 'regression.json').unlink(missing_ok=True)
    executable = pinned_browser() if args.check else None
    panels = {}
    if args.check:
        capture = runpy.run_path(str(Path(__file__).with_name('webview_capture.py')))['webviews']
        grids = runpy.run_path(str(Path(__file__).with_name('visual_corners.py')))
        panels = capture(OUT, MEASURE, LOCK['webview'], corners=tuple(grids['GALLERIES']))
    for name in ['App', 'Css']:
        measure(args.cli, EXAMPLES / (name + '.rv'), OUT / name, executable, panels.get(name))
    corners = matrix = None
    if args.check:
        corners = {name: grids['run'](args.cli, executable, reference, plugin_html, name)
                   for name in grids['GALLERIES']}
        run = runpy.run_path(str(Path(__file__).with_name('visual_matrix.py')))['run']
        matrix = run(args.cli, executable, reference, plugin_html, capture, LOCK['webview'])
    report(args.strict, args.check, matrix, corners)
