"""Migration should preserve explicit layouts and the existing cascade."""
from pathlib import Path
import runpy
import unittest


migrate = runpy.run_path(str(Path(__file__).with_name("explicit-flex.py")))["migrate"]


class ExplicitFlex(unittest.TestCase):
    def test_existing_layouts(self):
        source = """<template><div class="one two"><div class="three"/></div></template>
<style scoped>
.one { gap: 4px; }
.two { /* overrides */ display: grid; }
.three { display: block; }
</style>"""
        self.assertEqual(migrate(source), source)

    def test_class_and_media_overrides(self):
        source = """<template><div class="row" :class="{ compact: width > 20 }"/></template>
<style scoped>
.compact { display: grid; }
@media (max-width: 400px) { .row { display: block; } }
.row { gap: 4px; }
</style>"""
        result = migrate(source)
        self.assertIn('class="row flexLayout"', result)
        self.assertLess(result.index("display: flex"), result.index("display: grid"))
        self.assertIn(".row { display: block; }", result)
        self.assertEqual(migrate(result), result)

    def test_static_and_shared_classes(self):
        source = """<template><div class="row">
<div class="action"/><text class="action">A</text>
</div></template><style scoped>
.row { align-items: start; }
.action { color: #123456; }
</style>"""
        result = migrate(source)
        self.assertIn(".row { display: flex; align-items: start; }", result)
        self.assertIn('.action { color: #123456; }', result)
        self.assertIn('<div class="action flexLayout"/><text class="action">', result)
        self.assertEqual(migrate(result), result)

    def test_nested_template_comments_and_quoted_attributes(self):
        source = """<script lang="rust">const VALUE: &str = "<div/>";</script>
<template><Card><template #icon><div v-if="a > b"/></template>
<!-- <div/> --><div :class="{ flexLayout: yes }"/></Card></template>"""
        result = migrate(source)
        self.assertIn('const VALUE: &str = "<div/>";', result)
        self.assertIn("<!-- <div/> -->", result)
        self.assertEqual(result.count('class="flexLayoutBase"'), 2)
        self.assertEqual(migrate(result), result)


if __name__ == "__main__":
    unittest.main()
