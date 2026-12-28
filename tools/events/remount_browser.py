"""Compare retained detached nodes with newly mounted nodes sharing an ID."""
import argparse
import json
from pathlib import Path

from boundary import VUE, sync_playwright


SETUP = """vue => {
    const root = document.querySelector("main");
    const log = window.log = [];
    const ids = new WeakMap();
    let old, serial = 0;
    function mount(node) {
        if (!node || ids.has(node)) return;
        const id = ++serial;
        ids.set(node, id);
        node.addEventListener("notify", event => {
            log.push(["target", id, event.detail, node.isConnected, event.isTrusted]);
            event.preventDefault();
        });
    }
    root.addEventListener("notify", e => log.push(["parent", ids.get(e.target)]));
    const find = () => document.getElementById("port");
    const toggle = () => {
        const current = find();
        if (current) old = current;
        if (vue) shown.value = !shown.value;
        else if (current) current.remove();
        else {
            const node = document.createElement("button");
            node.id = "port";
            node.textContent = "Target";
            root.prepend(node);
            mount(node);
        }
    };
    function check(e) {
        if (!e.isTrusted || old.isConnected || find() === old) throw Error("Wrong identity");
        for (const node of [old, find()]) {
            if (!node) continue;
            const event = new CustomEvent("notify", {
                bubbles: true, cancelable: true, detail: node === old ? "old" : "new"
            });
            const ok = node.dispatchEvent(event);
            log.push(["return", ids.get(node), ok, event.defaultPrevented,
                      event.currentTarget, event.eventPhase, e.currentTarget.id]);
        }
    }
    const shown = vue && Vue.ref(true);
    if (vue) {
        Vue.createApp({setup: () => ({shown, mount, toggle, check})}).mount(root);
    } else {
        mount(find());
        document.querySelector("#swap").addEventListener("click", toggle);
        document.querySelector("#check").addEventListener("click", check);
    }
}"""


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--browser", required=True)
    parser.add_argument("--vue", type=Path, default=VUE)
    parser.add_argument("--out", type=Path, required=True)
    args = parser.parse_args()
    steps = json.loads(Path(__file__).with_name("syncremount.json").read_bytes())
    if not __debug__:
        raise RuntimeError("Enable assertions")
    result = {}
    with sync_playwright() as driver:
        browser = driver.chromium.launch(executable_path=args.browser)
        result["browser"] = browser.version
        for mode in ("html", "vue"):
            page = browser.new_page(offline=True)
            errors = []
            page.on("pageerror", lambda e: errors.append(str(e)))
            page.set_content("""<main>
                <button v-if="shown" :ref="mount" id="port">Target</button>
                <button id="swap" @click="toggle">Toggle</button>
                <button id="check" @click="check">Check</button></main>""")
            if mode == "vue":
                page.add_script_tag(path=str(args.vue))
                result["vue"] = page.evaluate("Vue.version")
                assert result["vue"] == "3.5.22"
            page.evaluate(SETUP, mode == "vue")
            for step in steps:
                if "click" in step:
                    page.get_by_role("button", name=step["click"]).click()
                elif step.get("assertHidden") == "Target":
                    assert page.locator("#port").count() == 0
                elif step.get("assertVisible") == "Target":
                    assert page.locator("#port").count() == 1
                elif not step.get("assertVisible", "").startswith("Log "):
                    raise ValueError(step)
            assert not errors, errors
            result[mode + "Trace"] = page.evaluate("window.log")
            page.close()
        browser.close()
    with args.out.open("x", encoding="utf8") as stream:
        json.dump(result, stream, indent=2)
    expected = []
    for old in (1, 2):
        for node in (old, old, old + 1):
            connected = node != old
            expected.append(["target", node, "new" if connected else "old", connected, False])
            if connected:
                expected.append(["parent", node])
            expected.append(["return", node, False, True, None, 0, "check"])
    assert result["htmlTrace"] == result["vueTrace"] == expected, result
    print(result["browser"], result["vue"], len(expected), "rows per runtime")


if __name__ == "__main__":
    main()
