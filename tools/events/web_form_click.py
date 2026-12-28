"""Compare programmatic submit/reset activation against native HTML controls."""
import argparse
import json
from pathlib import Path

from boundary import OUT, sync_playwright


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--browser", required=True)
    args = parser.parse_args()
    steps = json.loads(Path(__file__).with_name("activationform.json").read_bytes())
    with sync_playwright() as pw:
        browser = pw.chromium.launch(executable_path=args.browser)
        page = browser.new_page(offline=True)
        page.set_content("""<!doctype html><form>
            <input id="first" aria-label="First" required>
            <input id="last" aria-label="Last" required>
            <button id="send" type="submit">Send</button>
            <button id="stop" type="submit">Stop</button>
            <button id="reset" type="reset">Reset</button>
        </form>""")
        page.evaluate("""() => {
            const form = document.querySelector("form");
            window.log = "Log";
            form.addEventListener("keyup", e => {
                if (e.key === "a") log += " K";
            });
            form.addEventListener("invalid", e => log += " I" + e.target.id, true);
            form.querySelector("#first").addEventListener("invalid", e => {
                e.preventDefault();
                log += " C";
            });
            form.addEventListener("submit", e => {
                e.preventDefault();
                log += " S" + e.submitter.id;
            });
            form.addEventListener("reset", e => {
                e.preventDefault();
                log += " R";
            });
            for (const button of form.querySelectorAll("button")) {
                button.addEventListener("keyup", e => {
                    if (e.key === "a") e.currentTarget.click();
                });
                button.addEventListener("click", e => {
                    if (button.id === "stop") e.preventDefault();
                    log += " C";
                });
            }
        }""")
        trace = []
        for step in steps:
            action, value = next(iter(step.items()))
            if action == "focus":
                page.get_by_role("button" if value in ("Send","Reset","Stop")
                                 else "textbox", name=value).focus()
            elif action == "key":
                page.keyboard.press(value)
            elif action == "type":
                page.keyboard.type(value)
            elif action == "assertVisible":
                assert page.evaluate("log+'!'") == value, trace
            elif action == "assertFocused":
                assert page.evaluate("document.activeElement.getAttribute('aria-label')") == value, trace
            else:
                raise ValueError(step)
            trace.append(page.evaluate("({log,focus:document.activeElement.id})"))
        OUT.mkdir(parents=True, exist_ok=True)
        path = OUT / f"web-form-click-{browser.version}.json"
        path.write_text(json.dumps(trace,indent=2), encoding="utf8")
        print(browser.version,len(trace),trace[-1])
        browser.close()


if __name__ == "__main__":
    main()
