"""Exercise invalid computed values in unmodified external styles on both hosts and Chrome."""
import argparse
import json
from pathlib import Path
from native_hosts import NativeHosts
import subprocess

from browser_case import chrome, page_for


markup = """<div class="parent">
  <input type="checkbox" aria-label="Toggle" v-model="state"/>
  <button class="probe">Probe</button>
  <span class="label">Legend</span>
<button class="empty">Empty</button>
<button class="typed">Typed</button>
<div class="inner"><button class="scoped">Scoped</button>
<div class="stop"><button class="scoped">Limited</button></div></div>
</div>"""
css = """@property --ratio { syntax:"<percentage>"; inherits:true; initial-value:10%; }
@property --depth { syntax:"<number>"; inherits:false; initial-value:32; }
.parent {width:300px;--ratio:50%;--depth:44;display:flex;flex-direction:column;align-items:flex-start;font-size:20px;color:blue;}
.inner,.stop {display:flex;flex-direction:column;align-items:flex-start;}
.inner {@scope (&) { & :where(:scope > :first-child) {height:28px} }}
@scope (.inner) to (.stop) { .scoped {width:96px} }
@scope (.parent) { .scoped {width:64px} }
@scope (.parent:has(> input:checked)) { .scoped {width:80px} }
.scoped {box-sizing:border-box;width:32px;}
:where(.scoped) {height:24px;}
.typed {--ratio:bad;--copy:var(--ratio);width:var(--copy);height:calc(var(--depth) * 1px);box-sizing:border-box;}
.parent:has(> input:checked) .typed {--ratio:calc(30 * 1%);--depth:inherit;}
.probe {box-sizing:border-box;font-size:16px;width:6em;max-width:82px;height:34px;}
.label {color:red;font-size:16px;}
.empty {--blank: ;font-size:14px;width:5em;height:26px;max-width:60px;box-sizing:border-box;}
.parent:has(> input:checked) .empty {
  font-size:var(--blank,12px);
  max-width:var(--blank,50px);
}
.parent:has(> input:checked) .probe {
  --cycle:var(--cycle);
  max-width:var(--cycle);
  font-size:var(--absent);
  height:var(--cycle,42px);
}
.parent:has(> input:checked) .label {color:var(--lost);font-size:var(--absent);}
"""


def prepare(browser, out):
    (out / "App.rv").write_text(
        '<template><window width="400px" height="300px">' + markup +
        '</window></template><script lang="rust">type State=bool;</script>'
        '<style src="library.css"></style>', encoding="utf8")
    (out / "library.css").write_bytes(css.encode())
    steps = []
    with page_for(browser, 400, 300) as page:
        page.set_content("<!DOCTYPE html><style>" + css + "</style>" + markup)
        for i in range(3):
            if i:
                page.get_by_label("Toggle").click()
                steps.append({"click": "Toggle"})
            width, height, size = (120, 42, 20) if i == 1 else (82, 34, 16)
            box = page.get_by_role("button", name="Probe").bounding_box()
            assert box and (box["width"], box["height"]) == (width, height), box
            for label, sw, sh in (("Scoped", 96, 28), ("Limited", 80 if i == 1 else 64, 24)):
                bounds = page.get_by_role("button", name=label).bounding_box()
                assert bounds and (bounds["width"], bounds["height"]) == (sw, sh), bounds
                steps.append({"assertBounds": dict(label=label, width=sw, height=sh, tolerance=0)})
            typed = page.get_by_role("button", name="Typed").bounding_box()
            tw, th = (90, 44) if i == 1 else (150, 32)
            assert typed and (typed["width"], typed["height"]) == (tw, th), typed
            steps.append({"assertBounds": dict(label="Typed", width=tw, height=th, tolerance=0)})
            width_empty = 100 if i == 1 else 60
            empty = page.get_by_role("button", name="Empty").bounding_box()
            assert empty and (empty["width"],empty["height"]) == (width_empty,26), empty
            steps.append({"assertBounds": dict(label="Empty",width=width_empty,height=26,tolerance=0)})
            paint = page.locator(".label").evaluate("el => [getComputedStyle(el).fontSize, getComputedStyle(el).color]")
            assert paint == [f"{size}px", "rgb(0, 0, 255)" if i == 1 else "rgb(255, 0, 0)"], paint
            steps.append({"assertBounds": dict(label="Probe", width=width, height=height, tolerance=0)})
            steps.append({"assertStyle": dict(label="Legend", fontSize=size, color="#0000ff" if i == 1 else "#ff0000")})
    return steps


def check_warnings(action, warnings):
    for prop in ("font-size","max-width"):
        assert sum(f"Empty computed value for {prop} after substitution:" in w for w in warnings) == 1, warnings
    for token, expected in (("--cycle", 1), ("--absent", 2), ("--lost", 1)):
        matches = [w for w in warnings if "library.css:" in w and f"var({token})" in w]
        assert len(matches) == expected, (action, token, warnings)


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("cli", type=Path)
    parser.add_argument("--browser", type=Path)
    args = parser.parse_args()
    out = Path(__file__).resolve().parents[2] / "target/css-computed"
    out.mkdir(exist_ok=True, parents=True)
    with chrome(args.browser) as browser:
        steps = prepare(browser, out)
    (out / "steps.json").write_text(json.dumps(steps), encoding="utf8")
    cli = args.cli.resolve()
    for action in ("check", "emit"):
        run = subprocess.run([cli, action, "App.rv"], cwd=out, capture_output=True, check=True)
        check_warnings(action, run.stderr.decode().splitlines())
    hosts = NativeHosts()
    for mode in ("required", "off"):
        run = hosts.run(cli, out, mode)
        if run.returncode:
            raise RuntimeError((run.stdout + run.stderr)[:1800])
        print(mode, "computed values, inherited paint, fallback and rollback passed")
    assert (out / "library.css").read_bytes() == css.encode()


if __name__ == "__main__":
    main()
