"""Build an independent official Tailwind fixture and exercise both native hosts."""
import hashlib
import json
from pathlib import Path
from native_hosts import NativeHosts, rust_fixture
import shutil
import subprocess
import sys

root = Path(__file__).resolve().parent
from browser_case import chrome, page_for


def bounds(label, width, height):
    return {"assertBounds": dict(label=label, width=width, height=height, tolerance=0)}


def compare_browser(browser, out, steps, label, linked=False):
    if browser is None:
        return
    sheet = out / "library.css"
    source = (out / "App.rv").read_text(encoding="utf8")
    markup = source.split("<template",1)[1].split(">",1)[1].split("</template>")[0]
    with page_for(browser, 400, 240) as page:
        page.set_content("<!doctype html><style>" + sheet.read_text(encoding="utf8") + "</style>" + markup)
        if linked:
            # Mirror the two inputs bound to the same boolean model in Drawer.rv.
            page.evaluate("""() => {
                const [source, toggle] = document.querySelectorAll("input");
                source.addEventListener("change", () => {toggle.checked = source.checked});
            }""")
        for step in steps:
            if "key" in step:
                page.keyboard.press(step["key"])
            elif "click" in step:
                # Named activation uses the keyboard in both native hosts.
                page.get_by_label(step["click"], exact=True).press("Space")
            elif "pointerDown" in step:
                page.mouse.move(*step["pointerDown"])
                page.mouse.down()
            elif "pointerUp" in step:
                page.mouse.up()
            elif "assertFocused" in step:
                assert page.locator(":focus").evaluate("e => e.ariaLabel || e.textContent") == step["assertFocused"]
            else:
                ref = step["assertBounds"]
                box = page.get_by_role("button", name=ref["label"], exact=True).bounding_box()
                assert all(box[k] == ref[k] for k in ("width", "height")), (ref, box)


def prepare(browser, out, slot):
    sheet = out / "library.css"
    if slot == "states":
        subprocess.run(["node", "node_modules/@tailwindcss/cli/dist/index.mjs", "-i", "states.css",
                        "-o", sheet], cwd=root, check=True)
        assert hashlib.sha256(sheet.read_bytes()).hexdigest() == (
            "48abc453841aa196fb5ecbf008fc5992b6c596fd5b30ab46d58bc85fc8d95bfa")
        shutil.copyfile(root / "States.rv", out / "App.rv")
        steps = [bounds("Action", 160, 48), {"key": "Tab"}, {"assertFocused": "Ready"},
                 bounds("Action", 160, 64), {"key": "Tab"}, {"assertFocused": "Action"},
                 bounds("Action", 160, 64), {"key": "Tab"}, {"assertFocused": "Exit"},
                 bounds("Action", 160, 48), bounds("Exit", 112, 32),
                 # The named activation goes through keyboard focus. Use pointer events
                 # separately to exercise the actual input modality transition.
                 {"click": "Ready"}, {"assertFocused":"Ready"}, bounds("Action", 192, 64),
                 {"click": "Ready"}, bounds("Action", 160, 64),
                 {"pointerDown":[350,200]}, {"pointerUp":[350,200]}, bounds("Action",160,48)]
    elif slot == "variants":
        subprocess.run(["node", "node_modules/@tailwindcss/cli/dist/index.mjs", "-i", "variants.css",
                        "-o", sheet], cwd=root, check=True)
        assert hashlib.sha256(sheet.read_bytes()).hexdigest() == (
            "a9204ffc582e82d8c07a5006ff22e9e6718212227ce825a3efd65637a1438871")
        shutil.copyfile(root / "Variants.rv", out / "App.rv")
        steps = [bounds("Action", 80, 32), bounds("Group", 80, 32),
                {"key": "Tab"}, bounds("Action", 80, 56), bounds("Group", 128, 32),
                {"click": "Ready"}, bounds("Action", 112, 56),
                {"key": "Tab"}, bounds("Action", 112, 32), bounds("Group", 128, 32),
                {"key": "Tab"}, {"key": "Tab"}, {"assertFocused": "Exit"},
                bounds("Group", 80, 32), {"click": "Ready"}, bounds("Action", 80, 56)]
    elif slot == "drawer":
        # An empty custom property removes the fallback term from the width.
        # The same inline expression is used in both the browser and native hosts.
        drawer = (root / "node_modules/daisyui/components/drawer.css").read_bytes()
        assert hashlib.sha256(drawer).hexdigest() == (
            "b9d12bae7fbfb2624158d75bfce6c23a0f3b987562c643f8b9e5576774fe24b0")
        sheet.write_bytes(drawer)
        shutil.copyfile(root / "Drawer.rv", out / "App.rv")
        steps = [bounds("Token", 160, 40), {"key": "Tab"}, {"assertFocused": "Model"},
                {"key": "Space"}, bounds("Token", 120, 40),
                {"key": "Space"}, bounds("Token", 160, 40)]
    else:
        raise ValueError(slot)
    compare_browser(browser, out, steps, slot, slot == "drawer")
    return steps


if __name__ == "__main__":
    out = root.parents[1] / "target/css-states"
    out.mkdir(exist_ok=True, parents=True)
    path = sys.argv[sys.argv.index("--browser") + 1] if "--browser" in sys.argv else None
    with chrome(path) as browser:
        for slot in ("states", "variants", "drawer"):
            steps = prepare(browser, out, slot)
            hosts = NativeHosts()
            for mode in ("required", "off"):
                fixture = rust_fixture(out, mode, slot)
                css = (out / "library.css").read_bytes()
                if fixture != out:
                    for name in ("App.rv", "library.css"):
                        shutil.copyfile(out / name, fixture / name)
                (fixture / "steps.json").write_text(json.dumps(steps), encoding="utf8")
                hosts.run(Path(sys.argv[1]).resolve(), fixture, mode).check_returncode()
                assert (fixture / "library.css").read_bytes() == css
        if "--drawer-focus" in sys.argv:
            steps = [dict(key="Tab"), dict(assertFocused="Model"), dict(key="Tab"),
                     dict(assertFocused="Toggle"), dict(key="Space"), bounds("Token",120,40),
                     dict(key="Space"), bounds("Token",160,40)]
            compare_browser(browser, out, steps, "drawer-focus", True)
            hosts = NativeHosts()
            for mode in ("required", "off"):
                fixture = rust_fixture(out, mode, "drawer")
                (fixture / "steps.json").write_text(json.dumps(steps), encoding="utf8")
                hosts.run(Path(sys.argv[1]).resolve(), fixture, mode).check_returncode()
    if path:
        subprocess.run([sys.executable, "-X", "utf8", root / "filter.py", sys.argv[1],
                        "--browser", path, "--drawer"], check=True)
