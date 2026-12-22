"""Capture the actual extension panel in a disposable VS Code development host."""
import base64
import json
from io import BytesIO
from PIL import Image
import os
from pathlib import Path
import subprocess
import tempfile
import time
from playwright.sync_api import sync_playwright, Error

ROOT = Path(__file__).resolve().parents[1]


def capture(page, session, folder, dest, measure, settings):
    corners = folder.startswith('Corners')
    width, height = (1200, 1000) if corners else (1040, 1072)
    viewport, host_height = 2400, 1350
    selector, count, marker = ('.corners .patch', 120, '#arc119') if corners else (
        '.gallery .sample', 28, '#h6' if folder == 'App' else '#ellipsis')
    if corners and folder != 'Corners':
        side = int(folder.removeprefix('Corners').removeprefix('Extra'))
        width = height = side * 10
        count, marker = 100, f'#grid{side}'
    deadline = time.monotonic() + 45
    last = None
    ready = session / 'ready'
    cdp = page.context.new_cdp_session(page)
    def resize():
        cdp.send('Emulation.setDeviceMetricsOverride',
                 dict(width=viewport, height=host_height, deviceScaleFactor=1, mobile=False))

    def match_canvas(frame):
        # The two editor groups share horizontal space, but not vertical space.
        nonlocal viewport, host_height
        w, h = frame.evaluate('[innerWidth,innerHeight]')
        if (w, h) == canvas:
            return True
        viewport += 2 * (canvas[0] - w)
        host_height += canvas[1] - h
        resize()
        return False

    resize()
    if corners:
        # Match the renderer viewport, not just the screenshot crop. Measure
        # editor chrome before opening the panel to avoid a partial reraster.
        canvas = (width + 16, height + 16)
        panel = next((f for f in page.frames if f.url.startswith('vscode-webview:')
                      and f.locator('window').count()), None)
        if panel:
            page.wait_for_timeout(500)
            match_canvas(panel)
    (session / 'request').write_text(folder)
    while time.monotonic() < deadline:
        page.wait_for_timeout(400)
        if not ready.exists() or not ready.read_text().startswith(folder + ' '):
            continue
        if ready.read_text().split()[1] != settings['version']:
            raise RuntimeError('Unexpected VS Code build: ' + ready.read_text())
        try:
            frame = next((f for f in page.frames if f.url.startswith('vscode-webview:')
                          and f.locator(selector).count() == count
                          and f.locator(marker).count()), None)
            if frame is None:
                continue
            frame.evaluate('document.fonts.ready')
            if not frame.evaluate('Array.from(document.images).every(i=>i.complete && i.naturalWidth)'):
                continue
            info = frame.evaluate('''() => [devicePixelRatio,navigator.language,document.body.className]''')
            if info != [1, 'zh-CN', 'vscode-dark']:
                raise RuntimeError(f'Unexpected Webview environment {info}')
            if corners:
                if page.locator('.notifications-toasts .notification-toast').count():
                    page.keyboard.press('Escape')
                    page.wait_for_timeout(600)
                    last = None
                    continue
                if not match_canvas(frame):
                    last = None
                    continue
            box = frame.locator('.corners' if corners else '.gallery').bounding_box(timeout=1500)
            if not box or box['width'] != width or box['height'] != height:
                continue
            if box['x'] < 0 or box['y'] < 0 or box['x']+width > viewport or box['y']+height > host_height:
                continue
            if corners and folder != 'Corners':
                # Capture the original full canvas, including the AA guard.
                box = dict(x=box['x']-8, y=box['y']-8, width=canvas[0], height=canvas[1])
            rows = frame.evaluate(measure)
            png = base64.b64decode(cdp.send('Page.captureScreenshot', dict(
                format='png', fromSurface=True, captureBeyondViewport=False, clip=dict(**box, scale=1)))['data'])
            # DOM readiness can precede the Webview compositor surface.
            # An editor background and a vertical divider have identical
            # scanlines throughout. Wait for actual content before stability.
            with Image.open(BytesIO(png)) as shot:
                if shot.crop((0, 0, shot.width, 1)).resize(
                        shot.size, Image.Resampling.NEAREST).tobytes() == shot.tobytes():
                    last = None
                    continue
            if last == (png, rows):
                (dest / 'webview.png').write_bytes(png)
                cdp.detach()
                return rows
            last = (png, rows)
        except Error:
            if page.is_closed():
                raise
            last = None
    raise RuntimeError(f'{folder} Webview not ready or unstable; see webview-host.log')


def webviews(out, measure, settings, extra=None, galleries=True, scale=1, corners=()):
    exe = Path(os.environ.get('RUVUE_CODE_EXE', Path(os.environ['LOCALAPPDATA']) /
                               'Programs/Microsoft VS Code/Code.exe'))
    out.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory(dir=out, ignore_cleanup_errors=True) as temp:
        session = Path(temp).resolve()
        profile = session / 'profile'
        (profile / 'User').mkdir(parents=True)
        (profile / 'User/settings.json').write_text(json.dumps({
            'workbench.startupEditor': 'none', 'workbench.colorTheme': settings['theme'],
            'update.mode': 'none', 'telemetry.telemetryLevel': 'off', 'workbench.tips.enabled': False,
            'workbench.secondarySideBar.defaultVisibility': 'hidden'}))
        (session / 'request').write_text('App' if galleries else 'Matrix')
        args = [exe, '--user-data-dir='+str(profile), '--extensions-dir='+str(session/'ext'),
                '--extensionDevelopmentPath='+str(ROOT/'editors/vscode'),
                '--extensionTestsPath='+str(ROOT/'tools/webview-host.cjs'),
                '--disable-extensions', '--skip-welcome', '--skip-release-notes',
                '--locale=zh-cn', f'--force-device-scale-factor={scale}', '--remote-debugging-port=0']
        env = dict(os.environ, RUVUE_VISUAL_SESSION=str(session))
        env.pop('ELECTRON_RUN_AS_NODE', None)
        with (out/'webview-host.log').open('w') as log:
            proc = subprocess.Popen(args, stdout=log, stderr=log, env=env,
                                    creationflags=subprocess.CREATE_NO_WINDOW)
        try:
            port = profile / 'DevToolsActivePort'
            for _ in range(150):
                if port.exists() and port.stat().st_size:
                    break
                if proc.poll() is not None:
                    raise RuntimeError('Development host exited; see webview-host.log')
                time.sleep(.2)
            with sync_playwright() as pw:
                browser = pw.chromium.connect_over_cdp('http://127.0.0.1:'+port.read_text().splitlines()[0])
                if browser.version != settings['chromium']:
                    raise RuntimeError('Unexpected VS Code Chromium version ' + browser.version)
                context = browser.contexts[0]
                page = context.pages[0] if context.pages else context.wait_for_event('page')
                results = {}
                for folder in (('App', 'Css') if galleries else ()):
                    (out/folder).mkdir(exist_ok=True)
                    results[folder] = capture(page, session, folder, out/folder, measure, settings)
                for gallery in corners:
                    dest = out / gallery
                    dest.mkdir(exist_ok=True)
                    capture(page, session, gallery, dest, '() => null', settings)
                if extra:
                    extra(page, session, scale)
                    if (session/'ready').read_text().split() != ['Matrix', settings['version']]:
                        raise RuntimeError('Matrix host version or document mismatch')
                return results
        finally:
            (session/'request').write_text('done')
            try:
                proc.wait(timeout=10)
            except subprocess.TimeoutExpired:
                proc.terminate()
                proc.wait(timeout=10)
