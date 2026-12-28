"""Compare the Rust key-filter corpus with actual Vue-compiled DOM listeners."""
import argparse
import json
from pathlib import Path

from boundary import VUE, sync_playwright


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--browser", type=Path, required=True)
    parser.add_argument("--vue", type=Path, default=VUE)
    args = parser.parse_args()
    path = Path(__file__).resolve().parents[2] / "crates/ruvue-runtime/tests/key_filters.json"
    cases = json.loads(path.read_text(encoding="utf8"))
    with sync_playwright() as pw:
        browser = pw.chromium.launch(executable_path=str(args.browser))
        page = browser.new_page(offline=True)
        page.add_script_tag(path=str(args.vue))
        version = page.evaluate("Vue.version")
        if version != "3.5.22":
            raise RuntimeError(f"Unexpected Vue version {version}")
        result = page.evaluate("""cases => cases.map(([modifier,key]) => {
          const root = document.createElement('div');
          let count = 0;
          const app = Vue.createApp({
            template: `<button @keyup.${modifier}.prevent="hit">Test</button>`,
            methods: {hit(){ count++ }}
          });
          app.mount(root);
          const event = new KeyboardEvent('keyup', {key, bubbles:true, cancelable:true});
          const allowed = root.firstElementChild.dispatchEvent(event);
          app.unmount();
          return [count, event.defaultPrevented, allowed];
        })""", cases)
        mismatches = [(case, row) for case, row in zip(cases, result, strict=True)
                      if row != [int(case[2]), case[2], not case[2]]]
        if mismatches:
            raise RuntimeError(mismatches)
        print(browser.version, version, len(cases), "key filters passed")
        browser.close()


if __name__ == "__main__":
    main()
