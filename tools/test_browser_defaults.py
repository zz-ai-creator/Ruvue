"""Exercise the gate without launching Chrome or changing a reference."""
import json
from pathlib import Path
import runpy
import tempfile
import unittest

gate = runpy.run_path(str(Path(__file__).with_name('browser-defaults.py')))


class InventoryGate(unittest.TestCase):
    def test_live_contract_and_frozen_gallery(self):
        elements = json.loads((gate['ROOT'] / 'docs/reference/capabilities.json').read_bytes())['elements']
        check = gate['check_inventory']
        for folder in ('App', 'Css'):
            with self.subTest(folder=folder):
                tags = gate['sample_tags']((gate['EXAMPLES'] / (folder + '.rv')).read_text('utf8'))
                self.assertEqual(check(folder, elements, tags), [])
                self.assertTrue(check(folder, elements[:-1], tags))
                self.assertTrue(check(folder, elements + ['unknown'], tags))
                self.assertTrue(check(folder, elements, tags[:-1]))
                self.assertTrue(check(folder, elements, tags + ['unknown']))


class CornerGate(unittest.TestCase):
    def test_corner_budget_cannot_move_or_change_channel(self):
        from PIL import Image
        check = runpy.run_path(str(Path(__file__).with_name('visual_corners.py')))['unexpected_native_pixel']
        ref = Image.new('RGB', (736, 736), (100, 100, 100))
        native = ref.copy()
        images = dict(chrome=ref, native=native)
        allowed = [[7, 7, 101, 100, 100]]
        native.putpixel((6, 6), (0, 0, 0))  # Outside the measured fringe.
        self.assertIsNone(check(images, allowed, 'Corners72'))
        native.putpixel((7, 7), (101, 100, 100))
        self.assertIsNone(check(images, allowed, 'Corners72'))
        native.putpixel((7, 7), (100, 101, 100))
        self.assertEqual(check(images, allowed, 'Corners72'), (7, 7))
        native.putpixel((7, 7), ref.getpixel((7, 7)))
        native.putpixel((8, 7), (101, 100, 100))
        self.assertEqual(check(images, allowed, 'Corners72'), (8, 7))

    def test_frozen_random_grids_match_their_seeds(self):
        import random
        import re
        root = Path(__file__).resolve().parents[1] / 'examples/browser-defaults'
        for prefix, seed in [('Corners', 81623), ('CornersExtra', 277143)]:
            for side in (72, 96, 112):
                gallery = f'{prefix}{side}'
                with self.subTest(gallery=gallery):
                    source = (root / (gallery + '.rv')).read_text('utf8')
                    actual = re.findall(r'background: #([0-9a-f]{6}); border-radius: ([^;]+);', source)
                    rng = random.Random(seed + side)
                    expected = []
                    for _ in range(100):
                        radii = rng.sample(range(3, side // 2), 4)
                        expected.append((f'{rng.randrange(1 << 24):06x}',
                                         ' '.join(f'{r}px' for r in radii)))
                    self.assertEqual(actual, expected)

    def test_random_grids_include_the_fringe_once(self):
        from PIL import Image
        module = runpy.run_path(str(Path(__file__).with_name('visual_corners.py')))
        grids = module['GALLERIES']
        self.assertEqual(sum(c*r for c, r, _, _ in grids.values()), 720)
        for name, (_, _, side, pad) in grids.items():
            if not pad:
                continue
            with self.subTest(gallery=name):
                width = side * 10 + 16
                base = Image.new('RGB', (width, width))
                native = base.copy()
                native.paste((1, 0, 0), (7, 7, width-7, width-7))
                native.putpixel((width-1, width-1), (255, 255, 255))
                rows = module['compare'](dict(chrome=base, native=native,
                                               plugin=base, webview=base), name)
                self.assertEqual(len(rows), 100)
                self.assertEqual(sum(r['native'][0] for r in rows.values()), (width-14)**2)
                self.assertEqual(rows['arc99']['native'], [(side+1)**2, (side+1)**2, 1])


    def test_all_boundary_pixels_and_channels_are_counted(self):
        from PIL import Image
        module = runpy.run_path(str(Path(__file__).with_name('visual_corners.py')))
        images = {name: Image.new('RGB', module['SIZE']) for name in ('chrome', *module['ENGINES'])}
        for point in [(0, 0), (99, 99), (100, 99), (99, 100), (1199, 999)]:
            images['native'].putpixel(point, (1, 2, 3))
        rows = module['compare'](images)
        self.assertEqual(len(rows), 120)
        self.assertEqual(rows['arc0']['native'], [2, 12, 3])
        for key in ['arc1', 'arc12', 'arc119']:
            self.assertEqual(rows[key]['native'], [1, 6, 3])
        self.assertEqual(sum(r['native'][0] for r in rows.values()), 5)
        images['plugin'] = Image.new('RGB', (1199, 1000))
        with self.assertRaises(ValueError):
            module['compare'](images)


class Gate(unittest.TestCase):
    def setUp(self):
        self.lock = {'App': dict(order=['a'], chromeRGB='hash', fonts=['ArialMT'],
                                 native={'a': 1}, plugin={}, rgbError={'a': [3, 2]})}
        self.result = dict(fonts=dict(chrome=['ArialMT'], plugin=['ArialMT']),
                           rgbHashes=dict(chrome='hash', plugin='hash'),
                           rows={'a': dict(native=dict(differentPixels=1, rgbError=[3, 2]),
                                           plugin=dict(differentPixels=0))})

    def errors(self):
        return gate['check_pixels']('App', self.result, self.lock)

    def test_budget_and_improvement(self):
        self.assertEqual(self.errors(), [])
        self.result['rows']['a']['native'].update(differentPixels=0, rgbError=[0, 0])
        self.assertEqual(self.errors(), [])

    def test_drift(self):
        for key, value in [('differentPixels', 2), ('rgbError', [4, 2]), ('rgbError', [3, 3])]:
            with self.subTest(key=key, value=value):
                self.setUp()
                self.result['rows']['a']['native'][key] = value
                self.assertTrue(self.errors())

    def test_changed_reference_even_if_plugin_matches(self):
        self.result['rgbHashes'] = dict(chrome='changed', plugin='changed')
        self.assertTrue(self.errors())

    def test_plugin_outside_cells(self):
        self.result['rgbHashes']['plugin'] = 'changed'
        self.assertTrue(self.errors())

    def test_substitution(self):
        self.result['fonts']['chrome'] = ['Fallback']
        self.assertTrue(self.errors())

    def add_webview(self):
        self.lock['App'].update(webview={}, webviewError={}, webviewOutside=1)
        self.result['webviewOutside'] = 1
        row = self.result['rows']['a']
        for name in ('chrome', 'webview'):
            row[name] = dict(box=[0, 0, 60, 21], style=dict(fontSize='16px', lineHeight='normal'))
        row['webview'].update(differentPixels=0, rgbError=[0, 0])
        self.assertEqual(self.errors(), [])
        return row

    def test_webview_capture_required(self):
        del self.add_webview()['webview']
        self.assertTrue(self.errors())

    def test_webview_typography(self):
        for prop in ('fontSize', 'lineHeight'):
            with self.subTest(prop=prop):
                self.add_webview()['webview']['style'][prop] = '19px'
                self.assertTrue(self.errors())

    def test_webview_geometry(self):
        self.add_webview()['webview']['box'][3] += 1
        self.assertTrue(self.errors())

    def test_webview_pixels(self):
        self.add_webview()['webview']['differentPixels'] = 1
        self.assertTrue(self.errors())

    def test_webview_outside(self):
        self.add_webview()
        self.result['webviewOutside'] += 1
        self.assertTrue(self.errors())

    def test_changed_font_file(self):
        with tempfile.TemporaryDirectory() as root:
            file = Path(root) / 'font.ttf'
            file.write_bytes(b'initial')
            locked = {file.name: gate['digest'](file)}
            file.write_bytes(b'changed')
            with self.assertRaises(SystemExit):
                gate['verify_files'](Path(root), locked)


class MatrixGate(unittest.TestCase):
    def setUp(self):
        import copy
        self.check = runpy.run_path(str(Path(__file__).with_name('visual_matrix.py')))['check']
        row = dict(chrome='reference', native=[2, 5, 2], plugin=[0, 0, 0], webview=[1, 3, 2])
        self.expected = {'1.5': {'focus': row}}
        self.actual = copy.deepcopy(self.expected)

    def test_missing_dpi_or_interaction(self):
        self.assertTrue(self.check({}, self.expected))
        self.assertTrue(self.check({'1.5': {}}, self.expected))

    def test_reference_change(self):
        self.actual['1.5']['focus']['chrome'] = 'changed'
        self.assertTrue(self.check(self.actual, self.expected))

    def test_budget_per_engine(self):
        for engine in ('native', 'plugin', 'webview'):
            for index in range(3):
                values = self.actual['1.5']['focus'][engine]
                values[index] += 1
                self.assertTrue(self.check(self.actual, self.expected))
                values[index] -= 1
        self.actual['1.5']['focus']['native'] = [0, 0, 0]
        self.assertFalse(self.check(self.actual, self.expected))


if __name__ == '__main__':
    unittest.main()
