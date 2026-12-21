"""Compare constraint pseudo-classes with Chrome, independent of ARIA hints."""
import argparse
import json
from pathlib import Path

from playwright.sync_api import sync_playwright
from native_hosts import NativeHosts

parser = argparse.ArgumentParser()
parser.add_argument("cli", type=Path)
parser.add_argument("--browser", type=Path)
parser.add_argument("--focus-chain",action="store_true")
args = parser.parse_args()
out = Path(__file__).resolve().parents[2] / ("target/css-constraint-focus" if args.focus_chain else "target/css-constraints")
out.mkdir(parents=True, exist_ok=True)
markup = """<div class="form">
<input aria-label="Email" type="email" required aria-invalid="false" v-model="state.email"/>
<input aria-label="Consent" type="checkbox" required v-model="state.consent"/>
<input aria-label="Optional" aria-required="true" aria-invalid="true" v-model="state.other"/>
<input aria-label="Locked" readonly required v-model="state.locked"/>
<input aria-label="Unavailable" disabled required v-model="state.disabled"/>
<button>Report</button>
</div>"""
css = """.form {display:flex;flex-direction:column;align-items:flex-start}
input,button {box-sizing:border-box;width:80px;height:30px}
input:required {height:36px}
input:optional {height:32px}
input:valid {width:148px}
input:invalid {width:112px}
.form:has(> input:invalid) > button {width:162px}
"""
if args.focus_chain:
    css += """
input:focus:invalid:focus {width:136px}
input:focus:invalid {width:124px}
"""
script = """<script lang="rust">
#[derive(Default)]
struct State {email:String,consent:bool,other:String,locked:String,disabled:String}
</script>"""
(out / "App.rv").write_text('<template><window width="400px" height="320px">' +
                            markup + '</window></template>' + script +
                            '<style>' + css + '</style>', encoding="utf8")
steps = []
with sync_playwright() as pw:
    browser = pw.chromium.launch(executable_path=args.browser)
    page = browser.new_page(viewport={"width": 400, "height": 320})
    page.set_content("<!doctype html><style>" + css + "</style>" + markup)

    def check(email, consent):
        for label, width, height in [
            ("Email", 148 if email else 112, 36),
            ("Consent", 148 if consent else 112, 36),
            ("Optional", 148, 32), ("Locked", 80, 36), ("Unavailable", 80, 36),
            ("Report", 80 if email and consent else 162, 30),
        ]:
            box = page.get_by_role("button", name=label) if label == "Report" else page.get_by_label(label)
            if args.focus_chain and label=="Email" and not email and box.evaluate("el=>el.matches(':focus')"):
                width=136
            bounds = box.bounding_box()
            assert bounds and (bounds["width"], bounds["height"]) == (width, height), (label, bounds)
            steps.append({"assertBounds": dict(label=label, width=width, height=height, tolerance=0)})

    check(False, False)
    page.keyboard.press("Tab")
    steps.append({"key": "Tab"})
    for part, valid in (("a@", False), ("b.co", True)):
        page.keyboard.type(part)
        steps.append({"type": part})
        check(valid, False)
    page.get_by_label("Consent").click()
    steps.append({"click": "Consent"})
    check(True, True)
    page.get_by_label("Email").focus()
    page.get_by_label("Email").press("End")
    steps.extend([{"click": "Email"}, {"key": "End"}])
    for _ in "a@b.co":
        page.keyboard.press("Backspace")
        steps.append({"key": "Backspace"})
    check(False, True)
    browser.close()
(out / "steps.json").write_text(json.dumps(steps), encoding="utf8")
hosts = NativeHosts()
for mode in ("required", "off"):
    run = hosts.run(args.cli.resolve(), out, mode)
    if run.returncode:
        raise RuntimeError((run.stdout + run.stderr)[:2000])
    print(mode, "constraint validation and ancestor rollback passed")
