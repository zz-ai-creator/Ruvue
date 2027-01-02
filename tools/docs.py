"""Generate bilingual reference pages from the built CLI. Python 3.10+."""
import argparse
import csv
import io
import json
import os
from pathlib import Path
import re
import subprocess
import sys
import tempfile

from doc_pages import check_pages, document_index

ROOT = Path(__file__).resolve().parents[1]
DOC = ROOT / "docs"
REF = DOC / "reference"
parser = argparse.ArgumentParser(description=__doc__)
parser.add_argument("cli", type=Path)
parser.add_argument("--check", action="store_true")
parser.add_argument("--smoke", action="store_true")
parser.add_argument("--webref-inputs", action="store_true", help="Refresh source snapshots before regenerating WebRef")
args = parser.parse_args()
if args.webref_inputs and (args.check or args.smoke):
    parser.error("--webref-inputs is only for regeneration")
errors = []


def output(path, text):
    text = text.strip() + "\n"
    if args.check:
        if not path.exists() or path.read_text(encoding="utf8") != text:
            errors.append(f"Stale reference: {path}")
    else:
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_text(text, encoding="utf8", newline="\n")


# The published reference always describes the locked Cargo renderer.
# Developer overrides remain active for separate runtime and desktop checks.
reference_env = os.environ.copy()
reference_env.pop("RUVIS_PATH", None)


def cli(*command, diagnostic=False):
    result = subprocess.run([args.cli.resolve(), *command, "--json"], cwd=ROOT,
                            capture_output=True, timeout=600, env=reference_env)
    if result.returncode and not diagnostic:
        raise RuntimeError(result.stderr, result.stdout[:900])
    data = json.loads(result.stdout)
    if result.returncode and not data.get("diagnostics"):
        raise RuntimeError(command, data)
    return data


def dump(data):
    return json.dumps(data, ensure_ascii=False, sort_keys=True, indent=2)


cap = cli("capabilities")
host = cap["nativeHost"]
release = cap["rustView"]["release"]
if release["viewFormats"] != [release["viewFormat"]]:
    raise SystemExit("A single RVUI format is required")
if cap["elements"] != list(dict.fromkeys(cap["elements"])) or set(cap["elements"]) != set(cap["elementContracts"]):
    raise SystemExit("Element vocabulary and inspect contracts differ")
required = dict.fromkeys(host["document"]["events"]["requires"], 1)
if required != cap["eventContract"]["candidateRequires"]:
    raise SystemExit("Host and event subscription requirements differ")
document = host["document"]
inventory = cli("api")
records = inventory["contracts"]
if any(inventory.get(k) != v for k,v in document.items()):
    raise SystemExit("CLI and capability inventories differ")
for key, record in records.items():
    if record["level"] not in document["contractLevels"] or record["level"] == "unsupported":
        raise SystemExit(f"Invalid support level for {key}")
    if record["name"] in document["unsupported"] or key in document["unsupported"]:
        raise SystemExit(f"Contradictory support for {key}")
    if "." in key and key.partition(".")[0] != record["owner"]:
        raise SystemExit(f"Wrong owner for {key}")
    if not record["timing"] or not record["rust"] or "jsTs" in record or not (ROOT / record["reference"]).is_file():
        raise SystemExit(f"Incomplete contract for {key}")
    if record["requiresVm"] != {"rust": False}:
        raise SystemExit(f"VM mismatch for {key}")
rust_methods = set()
rust_fields = set()
for name in document["members"]:
    record = records[name]
    if "rustOverload" in record:
        rust_methods.add(record["rustOverload"])
    method = record["rust"]
    if method and "." in method:
        receiver, field = method.split(".")
        rust_fields.add(f"    let _ = |value: {receiver}| value.{field};\n")
    elif method and "::" in method and method.startswith(("Abort","Dom","CssStyleDeclaration::","Element::style","Canvas","Layout","Web","Html","Path")):
        rust_methods.add(method)
# Resolve the actual CLI mapping, including exceptions such as selectionStart.
# Compile against the declared owner, not a same-named method elsewhere.
for owner, names in (
        ("Document",document["queries"]),
        ("Element",document["elementQueries"] + document["properties"] +
         document["style"] + document["events"]["methods"] + document["commands"] +
         ["getBoundingClientRect","overlayGeometry","selectedOverlayCandidate","getContext","animate"] + document["canvasExport"]),
        ("CanvasRenderingContext2D",document["canvas"]["methods"] + document["canvas"]["state"]),
        ("Window",document["window"]["methods"] + document["window"]["properties"])):
    for name in sorted(set(names)):
        key = {"Element":"Element","Window":"Window"}.get(owner,owner) + "." + name
        if name.startswith("performance."):
            key = "Performance." + name.split(".",1)[1]
        if name == "getComputedStyle":
            key = "Window.getComputedStyle"
        record = records[key]
        rust = record.get("rust")
        if rust:
            symbol = re.split(r"::|\.",rust)[-1]
            rust_methods.add(rust if rust.startswith("Tasks::") else f"{owner}::{symbol}")
        if "rustOverload" in record:
            rust_methods.add(record["rustOverload"])
for key, record in records.items():
    if key in document["members"]:
        continue
    name, owner = record["name"], record["owner"]
    method = record.get("rust")
    if method and method.startswith(("Host::","Window::","Element::","Tasks::")):
        rust_methods.add(method)
    elif method in ("tasks.host().take_web_error()", "tasks.host().document()"):
        rust_methods.add("Host::" + method.split(".")[-1][:-2])
def rust_probe(method):
    if method == "DomException::new":
        return '    let _ = DomException::new("stop", "AbortError");\n'
    if method == "Tasks::dispatch_event":
        return ("    let _ = |tasks: &mut ruvue_runtime::tasks::Tasks<()>, el: &Element| {\n"
                '        tasks.dispatch_event(el, "notice", String::new(), Default::default(), |_, _| {})\n'
                "    };\n")
    if method.startswith("Tasks::"):
        args = {"Tasks::after": '"probe", 10, |_| {}', "Tasks::every": '"probe", 10, |_| {}',
                "Tasks::cancel": '"probe"', "Tasks::watch_host": '"probe", 10, |_| Some(0), |_, _| {}'}
        call = f"tasks.{method.split('::')[1]}({args[method]})"
        if method == "Tasks::watch_host":
            call = "{\n        " + call + "\n    }"
        return f"    let _ = |tasks: &mut ruvue_runtime::tasks::Tasks<()>| {call};\n"
    if method == "Element::animate":
        return "    let _ = |el: &Element| el.animate(Vec::<OpacityKeyframe>::new(), 1);\n"
    return f"    let _ = {method};\n"


# Compile the snippets printed in both language editions, with the real owners.
def contract_examples(lang):
    page = (DOC / ("web-api" + lang + ".md")).read_text(encoding="utf8")
    block = page.split("<!-- mounted-example -->")
    if len(block) != 3:
        raise SystemExit("Missing mounted API example " + lang)
    return block[1].strip()

example = contract_examples("")
if example != contract_examples(".zh-CN"):
    raise SystemExit("Mounted API examples differ between languages")
rust_example = re.search(r"\x60\x60\x60rust\n(.*?)\n\x60\x60\x60", example, re.S)[1]
output(ROOT / "crates/ruvue-runtime/tests/web_members.rs",
       "// Generated by tools/docs.py. Check the Rust owner and member together.\n"
       "use ruvue_runtime::app::*;\nuse ruvue_runtime::events::{AbortController, AbortSignal, DomException};\nuse ruvue_runtime::web::{Document, Element, Window};\n\n#[test]\nfn registered_members() {\n" +
       "".join(rust_probe(method) for method in sorted(rust_methods)) + "".join(sorted(rust_fields)) + "}\n\n#[allow(dead_code)]\n" + rust_example)
contracts = cap["elementContracts"]
if set(cap["elements"]) != set(contracts) or cli("list")["registered"] != cap["elements"]:
    raise SystemExit("Inconsistent element registry")
for tag, contract in contracts.items():
    info = cli("inspect", tag)
    for key in ("ok", "schemaVersion"):
        del info[key]
    if info != contract:
        raise SystemExit(f"Inconsistent inspect {tag}")

# Each declaration runs in isolation. Values are samples, not a grammar.
samples = """
div|display:flex;display:grid;display:block;display:inline-block;display:none;position:relative;top:2px;bottom:0;left:0;right:0;inset:2px;z-index:2;box-sizing:border-box;direction:rtl;float:left;clear:both
div|width:50%;height:20px;min-width:2rem;min-height:10vh;max-width:90vw;max-height:100%;aspect-ratio:2 / 1;width:calc(100% - 4px);width:2em
div|padding:4px 8px;margin:-2px;gap:4px;row-gap:4px;column-gap:4px;overflow:hidden;overflow-x:scroll;overflow-y:auto;visibility:hidden
div|flex:1;flex-direction:column;flex-wrap:wrap;flex-grow:1;flex-shrink:0;flex-basis:12px;order:1;align-items:center;align-self:stretch;align-content:center;justify-items:center;justify-content:space-between;justify-self:center
div|grid-template-columns:1fr 1fr;grid-template-rows:20px 30px;grid-auto-flow:row;grid-column:1 / 2;grid-row:1;grid-area:1 / 1 / 2 / 2
div|background:#123456;background-color:rgba(0,0,0,0.5);background-image:linear-gradient(to right, red, transparent, blue);border:1px solid #000;border-width:1px;border-style:solid;border-color:#123456;border-radius:6px;outline:2px solid #000;outline-offset:2px;box-shadow:0 2px 4px #000;opacity:0.5
text|color:#123456;font-size:16px;font-family:Arial;font-weight:600;font-style:italic;line-height:20px;letter-spacing:1px;word-spacing:1px;text-align:center;text-decoration:underline;text-overflow:ellipsis;white-space:nowrap;text-shadow:0 1px 2px black;overflow-wrap:anywhere
div|transform:translateX(4px);translate:0 0.5px;transition:opacity 200ms;transition-property:opacity;cursor:pointer;pointer-events:none;filter:blur(1px);mask-image:radial-gradient(circle at bottom 6px right 6px, transparent 6.75px, white 7.25px)
button|appearance:none;outline-offset:0px
textarea|resize:none
div|grid-gap:normal 2pt;grid-column-gap:1pc;grid-row-gap:1mm;gap:normal;outline:0;padding:clamp(2px,1cm,3in);margin:max(1q,min(2pc,4px))
div|place-items:center end;place-self:auto;place-content:space-between center;flex-flow:wrap column;rotate:.25turn;scale:125%;transform:rotate(100grad)
div|cursor:crosshair;overscroll-behavior:contain;overscroll-behavior:auto contain;cursor:progress
text|user-select:text;-webkit-user-select:none;user-select:all
button|-webkit-appearance:button
"""
for side in ("top", "left", "right", "bottom"):
    samples += f"div|padding-{side}:2px;margin-{side}:2px;border-{side}:1px solid #000\n"

for edge in ("top", "right", "bottom", "left", "inline", "block",
             "inline-start", "inline-end", "block-start", "block-end"):
    if edge.startswith(("inline", "block")):
        samples += f"div|border-{edge}:2px solid red\n"
    samples += f"div|border-{edge}-width:3px;border-{edge}-style:solid;border-{edge}-color:red\n"

samples += "div|overflow-inline:hidden;overflow-block:auto\ntext|text-wrap:wrap;text-wrap-mode:nowrap\n"
samples += "div|filter:invert(100%);backdrop-filter:blur(2px);mix-blend-mode:multiply\n"
probes = []
with tempfile.TemporaryDirectory() as tmp:
    path = Path(tmp) / "App.rv"
    for line in samples.strip().splitlines():
        node, declarations = line.split("|")
        for pair in declarations.split(";"):
            key, value = pair.split(":", 1)
            content = {"button": "<button>Test</button>", "text": "<text>Test</text>",
                       "textarea": '<textarea aria-label="Edit" v-model="state"/>'}.get(node, "<div/>")
            path.write_text(f'<template>{content}</template>\n'
                            '<script lang="rust">type State=String;</script>\n'
                            f'<style>{node} {{ {key}: {value}; }}</style>', encoding="utf8")
            result = cli("context", path, diagnostic=True)
            codes = sorted({d["code"] for d in result["diagnostics"]})
            status = ("warning" if codes else "accepted") if result["ok"] else "rejected"
            probes.append(dict(tag=node, property=key, value=value, status=status, codes=codes))
if not any(p["status"] == "rejected" for p in probes) or not any(
        p["property"] == "width" and p["status"] == "accepted" for p in probes):
    raise SystemExit("CSS probe controls failed")

keys = "schemaVersion propertyRegistry liteContract contract displayResources eventContract elements elementContracts directives cssLite dynamicStyles commands rustView nativeHost keyboard complexScripts".split()
data = {k: cap[k] for k in keys}
css_contract = cap["cssContract"]
records = css_contract["probes"]
if len(records) != 496 or len({r["property"] for r in records}) != len(records):
    raise SystemExit("CSS contract requires 496 distinct declaration probes")
data["cssContract"] = {k: v for k, v in css_contract.items() if k != "probes"}
data["cssContract"]["reference"] = "css-probes.json"
output(REF / "css-probes.json", dump(css_contract))
matrix = io.StringIO()
writer = csv.writer(matrix, lineterminator="\n")
writer.writerow(["property", "tag", "value", "expected", "diagnostic"])
for probe in records:
    writer.writerow([probe[key] for key in ("property", "tag", "value", "outcome")] +
                    [probe.get("diagnostic", "")])
output(ROOT / "tools/css-compat/properties.csv", matrix.getvalue())
data["cssProbes"] = probes
output(REF / "capabilities.json", dump(data))
if args.webref_inputs:
    raise SystemExit(0)
# Keep the target contract separate from currently usable template bindings.
contract = data["eventContract"]
events = contract["events"]
names = [e["name"] for e in events]
assert len(names) == len(set(names)) == 76
# The input event has two native payloads. Count dispatch pairs separately.
payloads = {(e["name"], ty) for e in events for ty in e["corePayloads"]}
assert len(payloads) == 77 and all(e["corePayloads"] for e in events)
assert {ty for name, ty in payloads if name == "input"} == {"InputEvent", "Event"}
search = next(e for e in events if e["name"] == "search")
assert search["interface"] == "Event" and search["projectedFields"] == ["target.value"]
assert search["bubbles"] == "Yes" and search["cancelable"] == "No" and search["composed"] is False
assert all(type(e["composed"]) is bool for e in events)
snapshot = contract["standardListener"]
assert next(e for e in events if e["name"]=="input")["editorModelFields"]==["target.value","inputType","isComposing","data"]
assert "composed" in snapshot["fields"] and snapshot["dispatch"] == "synchronous"
assert {"Event","PointerEvent","InputEvent","KeyboardEvent"} <= set(snapshot["rust"]["interfaces"])
assert snapshot["rust"] == {
    "interfaces": snapshot["rust"]["interfaces"], "parameter": "Event",
    "methodReference": True, "explicitArgument": "$event", "cancellation": True,
    "dispatch": "synchronous",
    "nestedCustomEvent": {
        "entry": "element.dispatch_event(CustomEvent)",
        "requires": ["liveEvent", "mutableState", "recognizedElement"],
        "detail": "String", "init": ["bubbles", "cancelable", "composed"],
        "trusted": False, "return": "Result<bool, WebError>",
        "canceled": "Ok(false)", "disconnected": "Err(WebError::Disconnected)",
        "unrecognizedCalls": "noIntrinsic", "queuedAlternative": "tasks.dispatch_event",
    },
    "nestedClick": {
        "receiver": "&mut self", "requires": ["liveEvent"],
        "elementLookup": [
            "get_element_by_id", "query_selector", "query_selector_all", "closest",
            "active_element", "target().as_element", "current_target", "related_target",
            "submitter", "source", "composed_path", "parent_element", "first_element_child",
            "last_element_child", "previous_element_sibling", "next_element_sibling",
            "owner_document", "children().item", "children().named_item", "children().iter",
        ],
        "elementTransforms": ["Option.and_then(method)", "sharedBorrow", "integerLiteralIndex"],
        "controlFlow": ["if", "match", "for", "while", "loop", "break", "continue"],
        "returns": ["()", "Emit", "Vec<Emit>"],
        "parametersAtEntry": ["Props", "Models", "Inject", "Refs"],
        "unrecognizedCalls": "queued", "afterActivation": "tasks.click",
    },
}
common_fields = ", ".join(f"`{key}`" for key in snapshot["fields"])
controls = ", ".join(f"`$event.{key}()`" for key in snapshot["synchronousTemplateControls"])
assert len(events) == len(set(names)) and all("stage" not in e and "test" not in e for e in events)
assert not {"dragcancel", "viewport", "layout"} & set(names)
assert contract["templateReady"] is False and contract["nativeRouting"] is False
for lang in ("en", "zh"):
    zh = lang == "zh"
    heading = "# DOM 事件与组件通信" if zh else "# DOM events and component communication"
    guide = [
        "在 HTML 元素上，`@input=\"observe\"` 是 `v-on:input=\"observe\"` 的简写。方法接收事件对象。显式调用时用 `observe($event)` 传递事件，用 `save($event.target.value)` 只传值。",
        "在[文本编辑示例](../../tools/events/BeforeValue.rv)中，beforeinput 发生在更改之前。用 `prevent_default()` 取消可取消的默认动作。停止冒泡是独立操作。文本框的 input 表示实际编辑，change 表示提交。请按下表选择具体事件类型。",
        "组件声明的事件由直接父组件接收。组件发出通知不会再次触发 DOM 冒泡。[原事件转发](../../tools/events/LiveParent.rv)保留原事件类型和取消状态。需要同步模型时使用 `v-model` 或 `v-model:checked`。",
        "Rust [集合示例](../../tools/events/CollectionHost.rv)使用 `Vec<(String, String)>` 传入有序键值对，并以 `Vec<String>` 返回选项。可选输入区分缺省、空集合和显式值。[多层转发](../../tools/events/OptionalForward.rv)区分缺省和 false。集合参数限 Rust 组件之间使用。",
    ] if zh else [
        'On an HTML element, `@input="observe"` is shorthand for `v-on:input="observe"`. A method receives the event. In an explicit call, use `observe($event)` to pass the event or `save($event.target.value)` to pass just the value.',
        "In the [text editing example](../../tools/events/BeforeValue.rv), beforeinput runs before the edit. Call `prevent_default()` in Rust or `preventDefault()` in script to cancel a cancelable default action. Stopping propagation is a separate operation. For text inputs, input reports a change to the text and change reports a commit. Use the table below to select the event interface.",
        "A declared component event goes to the direct parent. Emitting it does not start a second DOM propagation. [Forwarding the original event](../../tools/events/LiveParent.rv) preserves its type and cancellation state. Use `v-model` or `v-model:checked` for two-way binding.",
        "The Rust [collection example](../../tools/events/CollectionHost.rv) passes ordered pairs as `Vec<(String, String)>` and returns selected values as `Vec<String>`. Optional inputs distinguish omission from an empty list. [Forwarding an optional prop](../../tools/events/OptionalForward.rv) preserves explicit false. Collection arguments currently require Rust components on both sides.",
    ]
    lines = [heading, "", *[line for paragraph in guide for line in (paragraph, "")],
             "候选宿主仅部分接入。projected 表示编译器可投影列出的字段，native-click 覆盖普通元素、原生控件和显式 ARIA 按钮。div 的独立焦点和键盘行为要求 element-behavior 1，controlled-value 为受控输入。checkbox-radio-editor-single-select 包括复选框、单选按钮、文本编辑器与单选下拉框。焦点和指针边界事件中，Rust 用 `$event.relatedTarget.id` 读取关联节点 ID。没有关联节点或节点无 ID 时都得到空字符串。文本提交用 change 读取 target.value。对复选框与单选按钮，click、input 和 change 的 choiceFields 提供 target.checked、target.indeterminate 和 [target.value](../../tools/events/ChoiceValue.rv)。未指定 value 时提交值为 on，取消选中不改变该值。abort 仅投递至仍订阅已中止加载的图片。普通元素 popover 的 beforetoggle 仅在打开时可取消，状态切换后排队发送 toggle。details 只发送 toggle。模态对话框的 cancel 与 close 需要 popup-events 1，formdata 模板回调读取有序字符串快照，unverified 尚未确认。原生路由要求 Ruvis 的 raw-input、activation-preview、edit-preview、motion-events 均为版本 1，注册表 0.2.6 已提供。Conditional 取决于来源。" if zh else
             "Partial integration. projected lists compiler projections, native-click covers ordinary elements, native controls and explicit ARIA buttons. Independent focus and keyboard behavior on div requires element-behavior 1, controlled-value covers controlled editors. For focus and pointer boundary events, Rust projects `$event.relatedTarget.id` as an empty string if the node is absent or has no ID. For text controls change exposes target.value on commit. For checkboxes and radios, click, input and change expose target.checked, target.indeterminate and [target.value](../../tools/events/ChoiceValue.rv) via choiceFields. The default value is on and stays unchanged when unchecked. abort targets live subscribers of an aborted image load. On ordinary elements with popover, beforetoggle is cancelable only when opening. A state change queues toggle. The details element fires only toggle. Modal cancel and close require popup-events 1. Formdata handlers in templates receive ordered string snapshots. Native routing requires revision 1 of raw-input, activation-preview, edit-preview and motion-events, available in registry 0.2.6. Conditional flags depend on the producer.",
             "",
             "主指针在可选文本上开始新选区前派发可取消的 selectstart。触摸事件的 touches、targetTouches 和 changedTouches 按起始目标跟踪，取消或结束的触点只出现在 changedTouches 中。触点坐标相对于宿主视图，宿主没有独立的屏幕原点。见[触摸](../../tools/events/Touch.rv)。" if zh else
             "A primary press on selectable text can cancel a new selection through selectstart. Touch events track touches, targetTouches and changedTouches by initial target. Ended and canceled contacts appear only in changedTouches. Coordinates use the host viewport without a separate screen origin. See [touch](../../tools/events/Touch.rv).",
             "",
             "窗口根元素在原生全屏状态实际改变时派发 fullscreenchange，进入全屏请求被拒绝时派发 fullscreenerror。两者冒泡且不可取消。document.fullscreenElement 在全屏时指向窗口根元素，其他情况下为 null。仅支持整个窗口，未实现任意子元素全屏。" if zh else
             "The window root emits fullscreenchange on a confirmed native state change and fullscreenerror on a rejected entry request. Both bubble and neither is cancelable. document.fullscreenElement returns the root in fullscreen and null otherwise. Only whole-window fullscreen is supported.",
             "",
             "图片传输成功派发 load，失败派发 error。加载器主动中止当前请求时只派发 abort。换源或卸载会丢弃过期结果，不会合成 abort。window-size 仅用于窗口。css-motion 表示元素的 CSS 动画和过渡，生成的 ::before 和 ::after 以所属元素为事件目标。延迟动画取消时的浏览器差异见[时序对照](../../tools/events/README.md#generated-boxes)。" if zh else
             "An image request delivers load on success, error on failure, or abort when its loader cancels the current transfer. Replacing the source or unmounting discards stale results without synthesizing abort. window-size covers the window only. css-motion covers CSS animations and transitions on elements. Generated ::before and ::after boxes target the originating element. See the [delayed cancellation discrepancy](../../tools/events/README.md#generated-boxes).",
             "",
             ("标准监听器在同步派发时可读取 " if zh else "Synchronous standard listeners receive ") + common_fields + ("。" if zh else "."),
             ("模板中可独立同步调用 " if zh else "Standalone synchronous template calls include ") + controls + ("。" if zh else "."),
             ("当前 isTrusted 为 false。composed 是事件标志。Chrome 的 submit 差异见[实测记录](../../tools/events/README.md#composed-flag)。" if zh else "Currently isTrusted is false. For the Chrome submit difference see [composed flag observations](../../tools/events/README.md#composed-flag)."),
             "",
             'Rust 方法引用 `@click="record"` 同步调用 `fn record(&mut self, e: Event)`。可用 `record($event)` 混合传入标量。监听期间通过 `e.target()`、`e.current_target()` 和 `e.composed_path()` 读取路径，通过 `e.prevent_default()` 取消可取消的非被动事件。参见 [Rust 示例](../../tools/events/Snapshot.rv) 和 [组件透传](../../tools/events/LiveParent.rv)。' if zh else
             'Rust method listeners such as `@click="record"` call `fn record(&mut self, e: Event)` synchronously. Use `record($event)` for explicit calls. During dispatch read `e.target()`, `e.current_target()` and `e.composed_path()`. Non-passive listeners can call `e.prevent_default()` on cancelable events. See [Rust](../../tools/events/Snapshot.rv) and [component forwarding](../../tools/events/LiveParent.rv).',
             "",
             '在 Rust 活动监听器中，[CurrentClick](../../tools/events/CurrentClick.rv) 通过当前目标的同级元素与父元素的子集合找到同一控件。[LookupClick](../../tools/events/LookupClick.rv) 使用 `and_then` 的单参数方法调用及字面量下标取得元素引用。点击结束后即可读取取消或提交的结果。编译器无法跟踪元素来源时，使用 `tasks.click` 的回调读取结果。详见[同步边界](../architecture/events-review.zh-CN.md#同步边界)。' if zh else
             'In a Rust listener, [CurrentClick](../../tools/events/CurrentClick.rv) finds one control through a sibling and through the parent’s children. [LookupClick](../../tools/events/LookupClick.rv) uses a single-argument `and_then` method projection and a borrowed literal index. Each click returns after cancellation or activation. If the compiler cannot trace the element to the current listener, read the outcome in a `tasks.click` callback.',
             "",
             '组件可同步转发活动事件。[受控组件](../../tools/events/ControlledField.rv) 使用 `Emit::Change(event, value)`，父级获取原事件和单独的值，组件通知不向祖先冒泡。' if zh else
             'Components can forward an active event synchronously. The [controlled component](../../tools/events/ControlledField.rv) uses `Emit::Change(event, value)`. The immediate subscriber receives the original event plus a separate value. The component notification does not bubble. JS and TS retain event identity across phases and clear the path after dispatch.',
             "",
             '原生派发的监听顺序、取消和重入由 [EventTarget 测试](../../crates/ruvue-runtime/tests/event_target.rs) 覆盖。' if zh else
             'The [EventTarget tests](../../crates/ruvue-runtime/tests/event_target.rs) cover native listener order, cancellation and reentrancy.',
             "",
             '脚本端 `addEventListener` 和 `removeEventListener` 返回 `undefined`。`dispatchEvent` 在事件被取消时返回 false。方法监听支持有序字符串表单、纯文本剪贴板和受保护的拖放数据。自定义复制或剪切须取消默认动作。仅 dragstart 可改载荷，仅 dragstart 和 drop 可读字符串，不传原生文件路径。见[数据用例](../../tools/events/LiveStores.rv)与[拖放用例](../../tools/events/LiveDrag.rv)。脚本的 `Element.addEventListener` 同步参与派发，非被动监听器可以取消可取消事件。Rust 的 `Subscription::drain` 只读取事后通知。' if zh else
             'Method listeners support ordered form strings, plain-text clipboard operations and a protected drag store. Cancel the default action to replace copy or cut. Only dragstart can change the payload. Only dragstart and drop can read strings. Native file paths stay private. See [listener data](../../tools/events/LiveStores.rv) and [drag](../../tools/events/LiveDrag.rv). Script `addEventListener` and `removeEventListener` return `undefined`. Only `dispatchEvent` reports whether the event was canceled, returning false on cancellation. `Element.addEventListener` callbacks run during dispatch. A non-passive listener can prevent a cancelable default action. Rust `Subscription::drain` reads notifications after dispatch.',
             "",
             '[编辑前事件](../../tools/events/BeforeValue.rv) 的 `target.value` 是本次修改前的已提交文本，`input` 读取修改后文本。密码框不传原文。阻止可取消的 `beforeinput` 后不会产生对应的 `input`。[父容器委托](../../tools/events/EditorParent.rv) 可从 `@input.capture`、`@input` 和 `@change` 读取后代控件的 `target.value`。复选框的 value 是提交值，勾选状态另看 checked。下拉框和复选框触发普通 Event，Rust 委托监听中缺少的 inputType 和 data 投影为空字符串，isComposing 为 false。普通文本框使用 `v-model` 或 [受控 `:value`](../../tools/events/Controlled.rv) 配合 `@input` 时，可读取 `target.value`、`inputType`、`isComposing`、`data`。删除时 `data` 在 Rust 字符串投影中为空。受控输入由处理函数决定是否写回，处理函数拒绝后恢复原值，失焦不提交被拒绝的修改。[一次性监听](../../tools/events/ControlledOnce.rv) 消耗后，后续输入保留在编辑器中，失焦仍可提交 change。普通模型在目标捕获监听后、普通输入监听前更新，`.lazy` 等到 change。参见 [Rust](../../tools/events/ModelInput.rv) 和 [TS](../../tools/events/ModelInput.rv)。[捕获阶段触发界面刷新](../../tools/events/README.md#text-input-and-model-listeners) 仍有时序差异。' if zh else
             '[Beforeinput](../../tools/events/BeforeValue.rv) projects the previous committed text as `target.value`. Input projects the resulting text. Password text stays private. Preventing a cancelable beforeinput suppresses the corresponding input. [Delegated listeners](../../tools/events/EditorParent.rv) on a container read a descendant control’s `target.value` in `@input.capture`, `@input` and `@change`. A checkbox value is its submission value. Its checked state is separate. Selects and checkboxes fire plain Events. Rust projects absent inputType and data as empty strings and isComposing as false in delegated input handlers. Text editors using `@input` with `v-model` or [controlled `:value`](../../tools/events/Controlled.rv) expose `target.value`, `inputType`, `isComposing` and `data`. Deletion projects `data` as an empty Rust string. For controlled inputs the handler decides whether to update the source. Edits rejected by the handler revert without a change event on blur. After a [once listener](../../tools/events/ControlledOnce.rv) runs, subsequent edits stay in the editor and can trigger change on blur. With `v-model`, the model updates after target capture and before ordinary input listeners. The `.lazy` modifier waits for change. See [Rust](../../tools/events/ModelInput.rv), [TS](../../tools/events/ModelInput.rv) and the [reactive capture timing difference](../../tools/events/README.md#text-input-and-model-listeners).',
             "", "| Name | Interface | Target | Bubbles | Cancelable | Composed | Requires | Candidate | Projected fields |", "|---|---|---|---|---|---|---|---|---|"]
    for e in events:
        lines.append("| " + " | ".join(str(e[k]).replace("|", " or ") for k in
                     ("name", "interface", "target", "bubbles", "cancelable", "composed", "requires", "candidateBinding")) + " | " + ", ".join(e["projectedFields"]) + " |")
    lines += ["", "## 事件字段类型与单位" if zh else "## Event field types and units", "",
              "下表描述接口契约。模板可读字段见上表 Projected fields。deltaMode 为 0、1、2 时分别按 CSS 像素、行、页计算。" if zh else
              "These types describe the interface. See Projected fields above for template access. A deltaMode of 0, 1 or 2 selects CSS pixels, lines or pages respectively.",
              "", "| Field | Type | Unit |", "|---|---|---|"]
    fields = dict(contract["fieldContracts"])
    for e in events:
        for name, field in e.get("fieldOverrides", {}).items():
            fields[e["interface"] + "." + name] = field
    for name, field in sorted(fields.items()):
        ty = field["type"].replace("|", "or")
        lines.append(f"| {name} | {ty} | {field['unit'] or '—'} |")
    output(REF / ("events.zh-CN.md" if zh else "events.md"), "\n".join(lines))

print("Tags", len(contracts), "CSS", len(probes), {s: sum(p["status"] == s for p in probes)
      for s in ("accepted", "warning", "rejected")})

groups = [
    ("Window and layout", "窗口与布局", "div section article header footer main aside figure figcaption blockquote address hgroup dl dt dd search ul ol li"),
    ("Text and navigation", "文字与导航", "nav a text span strong b em i u ins small mark code kbd samp var cite abbr time data dfn p br hr h1 h2 h3 h4 h5 h6"),
    ("Tables", "表格", "table thead tbody tr th td"),
    ("Forms and state", "表单与状态", "form label input textarea button switch select option progress fieldset legend output details summary"),
    ("Overlays and graphics", "浮层与图形", "dialog img svg canvas drawing surface"),
]
if sorted(t for _, _, tags in groups for t in tags.split()) != sorted(contracts):
    raise SystemExit("Update the tag groups")
notes = {
    "div": "默认块布局。弹性布局需声明 display:flex，控件旁的独立文字用 text。",
    "nav": "默认 Navigation，禁止重复指定角色和直接激活。",
    "a": "href 使用静态值，应用负责导航。",
    "text": "内容或 text 属性提供一个文字值。",
    "br": "空节点，在行内换行。", "hr": "空节点，表示分隔线。",
    "label": "用 for 指向控件 id，检查点击后焦点。",
    "form": "命名处理器处理本地提交，不支持嵌套或网络提交。",
    "button": "用内容或无障碍标签提供名称。禁止嵌套交互控件。提交、重置按钮需在表单内。",
    "input": "按类型选择模型。使用关联标签或无障碍名称。",
    "textarea": "不指定 type，使用纯文本初值或可写字符串，提供无障碍名称。",
    "switch": "绑定可写布尔模型，由开关处理激活。",
    "select": "Rust 需要可写字符串模型。仅静态单选，change 可接收提交值。",
    "option": "只在 select 内使用静态文字。受控值由模型决定。",
    "progress": "提供名称。省略 value 表示进度未知。",
    "dialog": "布尔模型。全屏模态宽高均设 100%，锚定弹层可使用自动尺寸。",
    "img": "提供替代文本。外部图片须由应用注册 ImageLoader 或 ResourceProvider，框架不联网。",
    "svg": "仅单条静态 path，使用 d 和 fill=currentColor。",
    "surface": "外部帧。位图支持界面合成，原生子窗口需要 Windows 桌面。",
}
for tag in "canvas drawing".split():
    notes[tag] = "绑定 Rust 图形字段，或用 id 提交脚本批次。用 CSS 设置视口，不支持图形子标签。"
for tag in "section article header footer main aside figure figcaption blockquote address hgroup dl dt dd search".split():
    notes[tag] = "提供块布局和类型选择器，无隐式地标角色。"
for tag in "b strong span em i u ins small mark code kbd samp var cite abbr time data dfn".split():
    notes[tag] = "行内文字使用静态类，混排时没有独立布局盒。"
for tag in "p h1 h2 h3 h4 h5 h6".split():
    notes[tag] = "支持文本、嵌套行内强调与 br。"


notes.update(
    table="需 fixed-table=1、显式宽度、table-layout: fixed 和 border-collapse: collapse。列宽等分，暂不按内容分配列宽。",
    thead="表头行组，直接容纳 tr。保留布局容器，无独立行组角色。",
    tbody="数据行组，直接容纳 tr。保留布局容器，无独立行组角色。",
    tr="按挂载顺序登记行索引。仅支持折叠行底实线，不支持通用边框冲突解析。",
    th="列头可写 scope=col，行头须写 scope=row。默认取后代文字为名称。使用 aria-sort 或 :aria-sort 标记排序方向，需 aria-sort=1。支持 none、ascending、descending、other。tree 与 inspect 的 ariaSort 保留显式 none，缺省返回 null。内含 button 时可在 th 上监听冒泡 click，排序和数据更新由应用执行。暂不支持跨行或跨列。",
    td="单元格按行内顺序登记列索引，内容垂直居中。暂不支持跨行或跨列。",
)
for tag in "ul ol li".split():
    notes[tag] = "复用列表或列表项角色，暂不生成项目符号和编号。"
notes.update(details="首个元素须为 summary，内容使用独立元素。支持静态 open，不支持分组或循环行。",summary="折叠触发器，自动管理激活和展开状态，暂无默认标记。")
notes.update(fieldset="分组角色，名称需显式关联，无禁用传播。",legend="普通块，不自动关联分组。",output="普通块，不自动计算或播报。")


def code(value):
    return "`" + (value if isinstance(value, str) else json.dumps(value, ensure_ascii=False)) + "`"


def codes(values):
    return " ".join(map(code, values)) or "—"


def page(name, title):
    other = f"{name}.md" if zh else f"{name}.zh-CN.md"
    return [f"# {title}", f"[{tr('简体中文', 'English')}]({other}) · "
            f"[{tr('Docs','文档')}](../README{suffix}.md) · [JSON](capabilities.json)"]


def lite_reference():
    # Pin the discovery target for reproducibility. Keep all driver matrices, never a host grant.
    catalog = cli("api", "lite", "--platform", "windows")
    upstream = json.loads((ROOT / "apps/cli/src/webref.json").read_bytes())
    policy = data["liteContract"]
    allowed = policy["allowedMembers"]
    if (catalog["decision"] != "deny" or catalog["liteContract"] != policy
            or policy["defaultDecision"] != "deny" or upstream["grantsAccess"] is not False
            or len(set(allowed)) != len(allowed) or set(catalog["members"]) != set(allowed)
            or catalog["indexHash"] != upstream["indexHash"]
            or set(upstream["web"]) != {n[4:] for n in allowed if n.startswith("web.")}):
        raise SystemExit("Lite policy, CLI or generated WebRef index differs")
    members = {}
    for name, row in catalog["members"].items():
        binding = row["nativeBinding"]
        if (row["decision"] != "deny" or not binding["reviewed"] or not binding["overloads"]
                or name.startswith("web.") and row["standard"] != upstream["web"][name[4:]]):
            raise SystemExit(f"Unreviewed or stale Lite member {name}")
        members[name] = dict(module=row["module"], declaredBy=row["declaredBy"],
                             standard=row.get("standard"), drivers=row["platform"]["matrix"],
                             requires=row["platform"]["requires"], nativeBinding=binding)
    if set(catalog["events"]) != set(names) or set(upstream["events"]) != set(names):
        raise SystemExit("Event inventory differs")
    by_name = {}
    for event in events:
        name = event["name"]
        row = catalog["events"][name]
        if row["dispatch"] != event or row["standard"] != upstream["events"][name]:
            raise SystemExit(f"Event contract differs for {name}")
        by_name[name] = dict(dispatch={k: event[k] for k in (
            "target", "interface", "corePayloads", "bubbles", "cancelable", "composed", "requires")},
            standard=row["standard"])
    return dict(schemaVersion=1, decision="deny", grantsAccess=False, indexHash=catalog["indexHash"],
                instructions=policy["instructions"], profiles=policy["profiles"],
                validate="ruvue api MEMBER --platform PLATFORM --arguments JSON_ARRAY --json",
                eventQuery="ruvue api event.NAME --json",
                scope="Discovery only. Driver prerequisites do not prove availability. WebRef evidence lists UI candidates across targets. Null means unknown.",
                members=members, events=by_name)


lite = lite_reference()
output(REF / "lite.json", dump(lite))


def tr(en, cn):
    return cn if zh else en


for zh in (False, True):
    suffix = ".zh-CN" if zh else ""
    guide = DOC / "guide" / f"templates{suffix}.md"
    source = guide.read_text(encoding="utf8")
    start, end = "<!-- native-tags -->", "<!-- /native-tags -->"
    before, sep, rest = source.partition(start)
    _, close, after = rest.partition(end)
    if not sep or not close:
        raise SystemExit(f"Missing tag inventory in {guide}")
    inventory = [tr("| Category | Native tags |", "| 类别 | 原生标签 |"), "| --- | --- |"]
    for en, cn, tags in groups:
        links = " ".join(f"[`{tag}`](../reference/elements{suffix}.md#{tag})"
                         for tag in tags.split())
        inventory.append(f"| {tr(en, cn)} | {links} |")
    output(guide, before + start + "\n\n" + "\n".join(inventory) + "\n\n" + end + after)
    documented = re.findall(r"^\| `(v-[a-z-]+)` \|", after, re.M)
    if sorted(documented) != sorted(cap["rustView"]["directives"]):
        errors.append(f"Update the Rust directive inventory in {guide}")
    lines = page("elements", tr("Element reference", "标签参考"))
    lines.append(tr("Generated from `ruvue inspect`. Content flags describe the grammar. "
                    "See each restriction before combining children. The CLI examples are fragments.",
                    "由 `ruvue inspect` 生成。内容标志描述语法入口，组合子节点还须遵循各项限制。示例为片段，英文限制原文与 CLI 一致。"))
    for en, cn, tags in groups:
        lines.append(tr(en, cn) + " · " + " ".join(f"[{t}](#{t})" for t in tags.split()))
    for en, cn, tags in groups:
        lines.append("## " + tr(en, cn))
        for tag in tags.split():
            c = contracts[tag]
            lines.extend(["### " + tag, tr("Attributes", "属性") + " · " + codes(c["attributes"])])
            if zh:
                lines.append(notes[tag])
            rows = []
            for key, label in [("defaults", "默认值"), ("content", "内容"), ("types", "类型"),
                               ("models", "模型"), ("events", "事件"), ("requiredAttributes", "必需属性"),
                               ("activation", "激活"), ("sourceType", "来源"), ("layoutTag","布局分类"), ("attributeAliases","属性别名"), ("headingLevels","标题级别"),
                               ("pointerGestures","指针手势"), ("viewport","视口观察"), ("scrollbars","滚动条"), ("windowing","窗口化")]:
                if c.get(key):
                    rows.append("- " + tr(key, label) + " · " + code(c[key]))
            lines.append("\n".join(rows))
            lines.extend(x.replace("<text>", "`<text>`") for x in c.get("limitations", []))
            if "example" in c and c["example"].startswith("<" + tag):
                lines.append("```vue\n" + c["example"] + "\n```")
    output(REF / f"elements{suffix}.md", "\n\n".join(filter(None, lines)))

    lines = page("css", tr("CSS reference", "CSS 支持参考"))
    lines.append(tr(
        "The [496 declaration probes](css-probes.json) record compile outcomes on the locked renderer. "
        "Each value is scoped to its sample tag. `wideAccepted` lists accepted CSS-wide keywords. "
        "A `renderer` entry specifies an additional capability requirement.",
        "[496 项声明探针](css-probes.json) 记录锁定渲染器的编译结果。取值限于样例标签。"
        "`wideAccepted` 列出可编译的全局关键字，`renderer` 指出附加能力要求。"))
    lines.append(tr("Each row is one isolated Rust component checked with `ruvue context`. "
                    "Accepted means no diagnostic for this combination. A warning needs inspection. "
                    "Rejection applies to this sample. No row certifies painting or browser parity.",
                    "每行是一份 Rust 组件的 `ruvue context` 独立探测。接受仅表示该组合无诊断，警告需核查，拒绝仅针对所列样例。绘制效果和浏览器一致性另验。"))
    lines.append(tr("For example, flex-direction alone warns on a block. Set display:flex on the container.",
                    "例如块容器单设 flex-direction 会有警告，同时声明 display:flex 可启用弹性布局。"))
    lines.append(f"[{tr('Values and limits','取值和限制')}](../css-scope{suffix}.md) · "
                 f"[{tr('Library comparisons','六库对照')}](../compatibility/libraries{suffix}.md)")
    lines.append("## " + tr("CLI declarations", "CLI 声明的能力"))
    lines.append("\n".join("- " + k + " · " + (codes(v) if isinstance(v, list) else code(v))
                           for k, v in {**cap["cssLite"], "dynamicStyles": cap["dynamicStyles"]}.items()))
    rows = [tr("| Element | Property | Value | Result |", "| 元素 | 属性 | 取值 | 结果 |"), "|---|---|---|---|"]
    for p in sorted(probes, key=lambda p: p["property"]):
        status = tr(p["status"], {"accepted":"接受", "warning":"警告", "rejected":"拒绝"}[p["status"]])
        rows.append(f'| {p["tag"]} | `{p["property"]}` | `{p["value"]}` | {status} {" ".join(p["codes"])} |')
    lines.extend(["## " + tr("Declaration probes", "声明探测"), "\n".join(rows)])
    output(REF / f"css{suffix}.md", "\n\n".join(lines))

    pairs = [
        ("State and click", "状态与点击", "languages/Rust"),
        ("Text editing and getters", "输入和计算值", "hello-world/Rust"),
        ("Boolean models and classes", "布尔模型和动态类", "counter/Rust"),
        ("Parent state and child inputs", "父状态和子组件输入", "bindings/Rust"),
        ("Props", "属性", "bindings/SnapshotRust"),
        ("Emit an event", "发送事件", "events/DraftRust"),
        ("Receive an event", "接收事件", "events/Rust"),
        ("Import and slots", "导入与插槽", "registry/Rust"),
    ]
    syntax = page("syntax",tr("Rust component syntax","Rust 组件语法"))
    for en, cn, left in pairs:
        syntax.append("## " + tr(en, cn))
        for lang,rel in [("Rust",left)]:
            src = (ROOT / "examples" / (rel + ".rv")).read_text(encoding="utf8")
            if lang == "Rust":
                template = re.search(r"<template\b[^>]*>.*?</template>", src, re.S)[0]
                syntax.append("```vue\n" + template + "\n```")
            script_block = re.search(r"<script[^>]*>.*?</script>", src, re.S)[0]
            expected="rust"
            if f'lang="{expected}"' not in script_block:
                raise SystemExit(f"Wrong language {rel}")
            syntax.append(f"**[{lang}](../../examples/{rel}.rv)**\n\n```vue\n{script_block}\n```")
    output(REF / f"syntax{suffix}.md", "\n\n".join(syntax))

    lines = [
        "# " + tr("Lite API and event index", "Lite API 与事件索引"),
        tr("Generated from the CLI. [AI contract](lite.json) · [Capabilities](capabilities.json)",
           "由 CLI 生成。[AI 机器契约](lite.json) · [能力清单](capabilities.json)"),
        tr("Discovery grants no access. Validate the complete call on the target platform. Driver prerequisites alone do not prove runtime support.",
           "查询不授予调用权限。请验证目标平台上的完整参数。驱动条件满足仍需检查实际宿主。"),
        "```sh\nruvue api lite --json\nruvue api web.Document.querySelector --platform windows --arguments '[\".item\"]' --json\nruvue api event.input --json\n```",
        tr("| Member | Module | Rust binding | WebRef relation |",
           "| 成员 | 模块 | Rust 绑定 | WebRef 关系 |") + "\n|---|---|---|---|",
    ]
    for name, item in lite["members"].items():
        bindings = ", ".join("`" + b["binding"] + "`" for b in item["nativeBinding"]["overloads"])
        lines[-1] += f"\n| `{name}` | {item['module']} | {bindings} | {(item['standard'] or {}).get('status', '—')} |"
    lines += [
        "## " + tr("Events", "事件"),
        tr("Flags come from Rust dispatch. WebRef lists candidate UI targets only. Payload matches do not establish behavior. Compare flags per target using the AI contract.",
           "传播与取消标志来自 Rust 派发契约。WebRef 提供候选 UI 目标，载荷名称匹配不能证明行为一致。逐目标标志比较见 AI 机器契约。"),
        tr("| Event | Target | Payload | Bubbles | Cancelable | Composed | WebRef |",
           "| 事件 | 目标 | 载荷 | 冒泡 | 可取消 | 跨边界 | WebRef |") + "\n|---|---|---|---|---|---|---|",
    ]
    for name, item in lite["events"].items():
        e = item["dispatch"]
        lines[-1] += (f"\n| `{name}` | {e['target']} | {', '.join(e['corePayloads'])} | "
                      f"{e['bubbles']} | {e['cancelable']} | {e['composed']} | {item['standard']['status']} |")
    output(REF / f"lite{suffix}.md", "\n\n".join(lines))
    document_index(suffix, output)

for tag in ("input","button","select"):
    engine="native"
    query = json.loads(subprocess.check_output([
        sys.executable, ROOT / "tools/doc_query.py", engine, tag, "--property", "display"
    ]))
    if query["declarationProbes"] != [
            r for r in records if r["tag"] == tag and r["property"] == "display"]:
        errors.append(f"CSS probe drift: {engine}/{tag}")
    if query["element"] != contracts[tag] or query["samples"] != [
            p for p in probes if p["tag"] == tag and p["property"] == "display"]:
        errors.append(f"Query contract drift: {engine}/{tag}")
    if engine == "native" and query["rustView"] != cap["rustView"]:
        errors.append("Rust contract drift")
check_pages(cap, errors)
if errors:
    raise SystemExit("\n".join(errors))

if args.smoke:
    examples = ("hello-world", "counter", "bindings", "events", "registry", "people",
                "layouts", "images", "languages", "rust-counter", "rust-tasks", "template-syntax")
    runs = actions = 0
    for folder in examples:
        base = ROOT / "examples" / folder
        scenario = base / ("test.json" if folder in ("languages", "rust-counter", "rust-tasks") else "smoke.json")
        for engine in ("native",):
            stem = {"rust-counter":"Counter", "rust-tasks":"App"}.get(folder, "Rust")
            result = cli("test", base / f"{stem}.rv", "--engine", engine, "--scenario", scenario)
            if (not result["ok"] or result["engine"] != engine
                    or result["requiresVm"] != (engine != "native")
                    or len(result["steps"]) != len(json.loads(scenario.read_text(encoding="utf8")))
                    or not all(step["ok"] for step in result["steps"])):
                raise SystemExit(f"Smoke failed: {folder}/{stem} {engine}")
            runs += 1
            actions += len(result["steps"])
            print(folder, engine, len(result["steps"]), flush=True)
    print(runs, "runs", actions, "steps")
