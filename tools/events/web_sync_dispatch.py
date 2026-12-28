"""Exercise nested CustomEvent dispatch from a physical click in HTML and Vue."""
import argparse
import json
from pathlib import Path

from boundary import VUE, sync_playwright


SCRIPT = """mode => {
  const host = document.querySelector("main");
  const log = window.steps = [];
  let trace = "";
  const mark = (letter, event, accepted = null) => {
    trace += letter;
    log.push([trace, event.type, event.currentTarget.id, event.eventPhase,
              event.defaultPrevented, event.isTrusted, accepted]);
  };
  const methods = {
    send(e) {
      trace = "";
      mark("S", e);
      const port = document.getElementById("port");
      for (const detail of ["block", "pass"]) {
        const accepted = port.dispatchEvent(new CustomEvent("notify", {
          detail, bubbles: true, cancelable: true
        }));
        mark(accepted ? "A" : "C", e, accepted);
      }
    },
    receive(e) {
      mark("T", e);
      const result = e.target.dispatchEvent(new CustomEvent("probe", {
        detail: "inner", cancelable: true
      }));
      mark("R", e, result);
      if (e.detail === "block") e.preventDefault();
    },
    probe(e) { e.preventDefault(); mark("P", e); },
    bubble(e) { mark("B", e); },
    outer(e) { mark("O", e); },
  };
  if (mode === "vue") {
    Vue.createApp({methods, template: `<div id="parent" @notify="bubble" @click="outer">
      <button id="port" @notify="receive" @probe="probe">Port</button>
      <button id="send" @click="send">Send</button>
    </div>`}).mount(host);
  } else {
    host.innerHTML = '<div id="parent"><button id="port">Port</button><button id="send">Send</button></div>';
    for (const [id, kind, name] of [
      ["parent","notify","bubble"],["parent","click","outer"],
      ["port","notify","receive"],["port","probe","probe"],["send","click","send"]
    ]) document.getElementById(id).addEventListener(kind, methods[name]);
  }
}"""


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--browser", type=Path, required=True)
    parser.add_argument("--vue", type=Path, default=VUE)
    parser.add_argument("--out", type=Path, required=True)
    args = parser.parse_args()
    scenario = json.loads(Path(__file__).with_name("syncdispatch.json").read_bytes())
    result = {}
    with sync_playwright() as pw:
        browser = pw.chromium.launch(executable_path=str(args.browser))
        result["browser"] = browser.version
        for mode in ("html", "vue"):
            page = browser.new_page(offline=True)
            page.set_content("<main></main>")
            if mode == "vue":
                page.add_script_tag(path=str(args.vue))
                result["vueVersion"] = page.evaluate("Vue.version")
            page.evaluate(SCRIPT, mode)
            checks = []
            for step in scenario:
                if "click" in step:
                    page.get_by_role("button", name=step["click"]).click()
                else:
                    checks.append([page.evaluate("steps.at(-1)[0]"), step["assertVisible"]])
            result[mode] = dict(events=page.evaluate("steps"), checks=checks)
            page.close()
        browser.close()
    with args.out.open("x", encoding="utf8") as stream:
        json.dump(result, stream, indent=2)
    if result["vueVersion"] != "3.5.22" or result["html"] != result["vue"]:
        raise AssertionError("HTML and Vue event traces differ or Vue version changed")
    rows = result["html"]["events"]
    if len(rows) != 24 or rows[:12] != rows[12:]:
        raise AssertionError("Expected two identical click sequences")
    for trace, expected in result["html"]["checks"]:
        if "Log " + trace + "." != expected:
            raise AssertionError((trace, expected))
    if [row[-1] for row in rows[:12] if row[-1] is not None] != [False, False, False, True]:
        raise AssertionError("Unexpected cancellation result")
    for row in rows:
        if row[5] != (row[1] == "click"):
            raise AssertionError("Only the physical click should be trusted")
    print(result["browser"], result["vueVersion"], rows[11][0], len(rows))


if __name__ == "__main__":
    main()
