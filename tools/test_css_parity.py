"""A changing Web reference must fail before any native comparison."""
from pathlib import Path
import runpy
import tempfile
import unittest


class LogicalBoxes(unittest.TestCase):
    def test_layout_without_png(self):
        compare = runpy.run_path(str(Path(__file__).with_name("css-parity.py")))["compare_boxes"]
        item = dict(label="Field", bounds={"x": 10}, background="white")
        self.assertEqual(compare([item], [item]), ([], 0))
        errors, delta = compare([item], [dict(label="Row", bounds={"x": 12}, background="red")])
        self.assertEqual([row[1] for row in errors], ["identity", "x", "background"])
        self.assertEqual(delta, 2)
        with self.assertRaises(ValueError):
            compare([item], [])


class InlineWidths(unittest.TestCase):
    def test_intrinsic_bounds_are_not_pixel_bounds(self):
        compare = runpy.run_path(str(Path(__file__).with_name("css-parity.py")))["inline_deltas"]
        web = [{"text": "a", "x": 0, "width": 3.25}, {"text": "b", "x": 3.25, "width": 4.5}]
        nodes = [{"text": item["text"], "layoutBounds": dict(item)} for item in web]
        self.assertEqual([r["rightDelta"] for r in compare(web, nodes)], [0, 0])
        nodes[0]["layoutBounds"]["width"] = 4
        nodes[1]["layoutBounds"].update(x=4, width=5)
        rows = compare(web, nodes)
        self.assertEqual([r["rightDelta"] for r in rows], [0.75, 1.25])
        with self.assertRaises(ValueError):
            compare(web, nodes[::-1])
        with self.assertRaises(ValueError):
            compare(web, nodes[:1])


class Hosted(unittest.TestCase):
    def test_independent_exact_references(self):
        import hashlib
        oracle = runpy.run_path(str(Path(__file__).with_name("css-parity.py")))["oracle"]
        refs = {"frame": dict(desktop=hashlib.sha256(b"a").hexdigest(), hosted=hashlib.sha256(b"b").hexdigest())}
        self.assertEqual(oracle("frame", b"a", b"b", refs)[0], [])
        for native, web in [(b"b", b"b"), (b"a", b"a"), (b"c", b"c")]:
            self.assertTrue(oracle("frame", native, web, refs)[0])
        with self.assertRaises(KeyError):
            oracle("missing", b"a", b"b", refs)


class Stability(unittest.TestCase):
    def test_unstable_pixels(self):
        tools = runpy.run_path(str(Path(__file__).with_name("css-parity.py")))
        reference = tools["reference"]
        with tempfile.TemporaryDirectory() as folder, tools["sync_playwright"]() as pw:
            directory = Path(folder)
            reference.__globals__["EVIDENCE"] = directory
            browser = pw.chromium.launch(channel="chrome")
            page = browser.new_page(viewport={"width": 50, "height": 50})
            page.set_content("""<body><script>
                let a=0
                function draw(){
                    document.body.style.background="rgb("+a++%255+",0,0)"
                    requestAnimationFrame(draw)
                }
                draw()
            </script>""")
            path = directory / "control.png"
            with self.assertRaisesRegex(RuntimeError, "Unstable Web reference"):
                reference(page, path)
            browser.close()
            self.assertFalse(path.exists())
            self.assertEqual(len(list((directory / "control").glob("[0-4].png"))), 5)
            self.assertTrue(list((directory / "control").glob("delta-*.png")))
            self.assertFalse(tools["REFERENCES"][path.name]["stable"])


class ReferenceKey(unittest.TestCase):
    def test_all_inputs_invalidate(self):
        tools = runpy.run_path(str(Path(__file__).with_name("css-parity.py")))
        key = tools["reference_key"]
        values = [["os", "fonts"], ["version", "channel"], "markup/css", 320, 1, "dark"]
        for i in range(len(values)):
            changed = values.copy()
            changed[i] = "different"
            self.assertNotEqual(key(*values), key(*changed))


if __name__ == "__main__":
    unittest.main()
