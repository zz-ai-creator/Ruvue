"""Generate bilingual reference pages from the built CLI. Python 3.10+."""
import argparse
import json
from pathlib import Path
import re
import subprocess
import sys
import tempfile
from urllib.parse import unquote

ROOT = Path(__file__).resolve().parents[1]
DOC = ROOT / "docs"
REF = DOC / "reference"
counter = (ROOT / "examples/rust-counter/Counter.rv").read_text(encoding="utf8").strip()
parser = argparse.ArgumentParser(description=__doc__)
parser.add_argument("cli", type=Path)
parser.add_argument("--check", action="store_true")
parser.add_argument("--smoke", action="store_true")
args = parser.parse_args()
errors = []


def output(path, text):
    text = text.strip() + "\n"
    if args.check:
        if not path.exists() or path.read_text(encoding="utf8") != text:
            errors.append(f"Stale reference: {path}")
    else:
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_text(text, encoding="utf8", newline="\n")


def cli(*command, diagnostic=False):
    result = subprocess.run([args.cli.resolve(), *command, "--json"], cwd=ROOT,
                            capture_output=True, timeout=600)
    if result.returncode and not diagnostic:
        raise RuntimeError(result.stderr, result.stdout[:900])
    data = json.loads(result.stdout)
    if result.returncode and not data.get("diagnostics"):
        raise RuntimeError(command, data)
    return data


def dump(data):
    return json.dumps(data, ensure_ascii=False, sort_keys=True, indent=2)


cap = cli("capabilities")
host = cap["scriptHost"]
actions = host["element"]["commands"]
params = host["arguments"]
assert set(params) <= set(actions) and len(actions) == len(set(actions))
union = ["{" + name + ": " + params[name] + "}" if name in params else json.dumps(name) for name in actions]
types = (ROOT / "tools/host-types.d.ts.in").read_text(encoding="utf8")
types = types.replace("@ACTIONS@", "\n    | ".join(union))
for name in cap["modules"]["ruvue/host"]:
    if not re.search(r"\b" + name + r"\b", types):
        raise SystemExit(f"Missing host export {name}")
output(ROOT / "types/ruvue.d.ts", types)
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

probes = []
with tempfile.TemporaryDirectory() as tmp:
    path = Path(tmp) / "App.rv"
    for line in samples.strip().splitlines():
        node, declarations = line.split("|")
        for pair in declarations.split(";"):
            key, value = pair.split(":", 1)
            content = {"button": "<button>Test</button>", "text": "<text>Test</text>",
                       "textarea": '<textarea aria-label="Edit" v-model="state"/>'}.get(node, "<div/>")
            path.write_text(f'<template><window>{content}</window></template>\n'
                            '<script lang="rust">type State=String;</script>\n'
                            f'<style>{node} {{ {key}: {value}; }}</style>', encoding="utf8")
            result = cli("context", path, diagnostic=True)
            codes = sorted({d["code"] for d in result["diagnostics"]})
            status = ("warning" if codes else "accepted") if result["ok"] else "rejected"
            probes.append(dict(tag=node, property=key, value=value, status=status, codes=codes))
if not any(p["status"] == "rejected" for p in probes) or not any(
        p["property"] == "width" and p["status"] == "accepted" for p in probes):
    raise SystemExit("CSS probe controls failed")

keys = "schemaVersion contract eventContract elements elementContracts directives cssLite dynamicStyles commands rustView modules scriptHost keyboard complexScripts".split()
data = {k: cap[k] for k in keys}
data["cssProbes"] = probes
output(REF / "capabilities.json", dump(data))
# Keep the target contract separate from currently usable template bindings.
contract = data["eventContract"]
events = contract["events"]
names = [e["name"] for e in events]
assert len(names) == len(set(names)) == 68
assert all(type(e["composed"]) is bool for e in events)
snapshot = contract["standardListenerSnapshot"]
assert next(e for e in events if e["name"]=="input")["editorModelFields"]==["target.value","inputType","isComposing","data"]
assert "composed" in snapshot["fields"] and snapshot["dispatch"] == "queued"
assert snapshot["rust"] == {"parameter":"EventSnapshot","methodReference":True,"explicitArgument":"$event","cancellation":False}
common_fields = ", ".join(f"`{key}`" for key in snapshot["fields"])
controls = ", ".join(f"`$event.{key}()`" for key in snapshot["synchronousTemplateControls"])
assert {e["test"] for e in events} == {"E0.registry." + n for n in names}
assert not {"dragcancel", "viewport", "layout"} & set(names)
assert contract["templateReady"] is False and contract["nativeRouting"] is False
types = ["// E0 contract only. No ambient host bindings. Requires lib.dom.", "export interface NativeEventMap {"]
for e in events:
    interface = e["interface"]
    if interface == "ToggleEvent":
        # lib.dom in TS 5.9 omits source. Keep the correction local to this map.
        interface += " & { readonly source: " + contract["fieldContracts"]["source"]["type"] + " }"
    types.append(f'  {e["name"]}: {interface};')
types.extend(["}", "export type NativeListener<K extends keyof NativeEventMap> = (event: NativeEventMap[K]) => void;"])
output(ROOT / "types/events.d.ts", "\n".join(types))
for lang in ("en", "zh"):
    zh = lang == "zh"
    lines = ["# E0 事件契约" if zh else "# E0 event contract", "",
             "候选宿主仅部分接入。projected 表示编译器可投影列出的字段，native-click 覆盖普通元素、原生控件和显式 ARIA 按钮。div 的独立焦点和键盘行为要求 element-behavior 1，controlled-value 为受控输入。checkbox-radio-editor-single-select 包括复选框、单选按钮、文本编辑器与单选下拉框。焦点和指针边界事件中，Rust 用 `$event.relatedTarget.id` 读取关联节点 ID。没有关联节点或节点无 ID 时都得到空字符串。JS/TS 方法中可用 `event.relatedTarget?.id` 区分 null 目标和空 ID。文本提交用 change 读取 target.value。对复选框与单选按钮，click、input 和 change 的 choiceFields 提供 target.checked、target.indeterminate 和 [target.value](../../tools/events/ChoiceValue.rv)。未指定 value 时提交值为 on，取消选中不改变该值。router-only 仅验证事件管线，details-anchored-popup 覆盖折叠元素和锚定弹层的 toggle，模态对话框的 cancel 与 close 需要 popup-events 1，formdata 模板回调读取有序字符串快照，unverified 尚未确认。原生路由要求 Ruvis 的 raw-input、activation-preview、edit-preview、motion-events 均为版本 1，注册表 0.2.3 不具备。Conditional 取决于来源。" if zh else
             "Partial integration. projected lists compiler projections, native-click covers ordinary elements, native controls and explicit ARIA buttons. Independent focus and keyboard behavior on div requires element-behavior 1, controlled-value covers controlled editors. For focus and pointer boundary events, Rust projects `$event.relatedTarget.id` as an empty string if the node is absent or has no ID. In JS/TS methods, use `event.relatedTarget?.id` to distinguish a null target from an empty ID. For text controls change exposes target.value on commit. For checkboxes and radios, click, input and change expose target.checked, target.indeterminate and [target.value](../../tools/events/ChoiceValue.rv) via choiceFields. The default value is on and stays unchanged when unchecked. router-only verifies dispatch alone and details-anchored-popup covers toggle on disclosures and anchored popups. Modal cancel and close require popup-events 1. Formdata handlers in templates receive ordered string snapshots. Native routing requires revision 1 of raw-input, activation-preview, edit-preview and motion-events, unavailable in registry 0.2.3. Conditional flags depend on the producer.",
             "",
             "图片请求（img-request）成功时派发 load，失败时派发 error。换源或卸载会丢弃过期结果，不会合成 abort。window-size 仅用于窗口。css-motion 表示元素的 CSS 动画和过渡，生成的 ::before 和 ::after 以所属元素为事件目标。延迟动画取消时的浏览器差异见[时序对照](../../tools/events/README.md#generated-boxes)。" if zh else
             "img-request delivers load or error for the current image. Replacing the source or unmounting discards stale results without synthesizing abort. window-size covers the window only. css-motion covers CSS animations and transitions on elements. Generated ::before and ::after boxes target the originating element. See the [delayed cancellation discrepancy](../../tools/events/README.md#generated-boxes).",
             "",
             ("标准监听器的排队快照包含 " if zh else "Queued standard listener snapshots include ") + common_fields + ("。" if zh else "."),
             ("模板中可独立同步调用 " if zh else "Standalone synchronous template calls include ") + controls + ("。" if zh else "."),
             ("当前 isTrusted 为 false。composed 是事件标志。Chrome 的 submit 差异见[实测记录](../../tools/events/README.md#composed-flag)。" if zh else "Currently isTrusted is false. For the Chrome submit difference see [composed flag observations](../../tools/events/README.md#composed-flag)."),
             "",
             'Rust 方法引用 `@click="record"` 将公共事件字段传给 `fn record(&mut self, e: EventSnapshot)`。显式调用可写 `record($event)`，也可将快照与单独的字段组合。用 `e.target_id()`、`e.current_target_id()` 和 `e.composed_path()` 读取派发时的路径。快照不能取消默认动作。需要取消时使用 `.prevent` 或同步控制语句。参见 [Rust 示例](../../tools/events/Snapshot.rv) 和 [TypeScript 对照](../../tools/events/CommonTS.rv)。' if zh else
             'The Rust method reference `@click="record"` passes common event fields to `fn record(&mut self, e: EventSnapshot)`. An explicit call may use `record($event)` or combine the snapshot with scalar projections. Read the dispatch path with `e.target_id()`, `e.current_target_id()` and `e.composed_path()`. A snapshot cannot cancel a default action. Use `.prevent` or synchronous control statements for cancellation. See the [Rust example](../../tools/events/Snapshot.rv) and [TypeScript equivalent](../../tools/events/CommonTS.rv).',
             "",
             '[编辑前事件](../../tools/events/BeforeValue.rv) 的 `target.value` 是本次修改前的已提交文本，`input` 读取修改后文本。密码框不传原文。阻止可取消的 `beforeinput` 后不会产生对应的 `input`。[父容器委托](../../tools/events/EditorParent.rv) 可从 `@input.capture`、`@input` 和 `@change` 读取后代控件的 `target.value`。复选框的 value 是提交值，勾选状态另看 checked。下拉框和复选框触发普通 Event，Rust 委托监听中缺少的 inputType 和 data 投影为空字符串，isComposing 为 false。普通文本框使用 `v-model` 或 [受控 `:value`](../../tools/events/Controlled.rv) 配合 `@input` 时，可读取 `target.value`、`inputType`、`isComposing`、`data`。删除时 `data` 在 Rust 字符串投影中为空，在 JS/TS 中为 null。受控输入由处理函数决定是否写回，处理函数拒绝后恢复原值，失焦不提交被拒绝的修改。[一次性监听](../../tools/events/ControlledOnce.rv) 消耗后，后续输入保留在编辑器中，失焦仍可提交 change。普通模型在目标捕获监听后、普通输入监听前更新，`.lazy` 等到 change。参见 [Rust](../../tools/events/ModelInput.rv) 和 [TS](../../tools/events/ModelInputTS.rv)。[捕获阶段触发界面刷新](../../tools/events/README.md#text-input-and-model-listeners) 仍有时序差异。' if zh else
             '[Beforeinput](../../tools/events/BeforeValue.rv) projects the previous committed text as `target.value`. Input projects the resulting text. Password text stays private. Preventing a cancelable beforeinput suppresses the corresponding input. [Delegated listeners](../../tools/events/EditorParent.rv) on a container read a descendant control’s `target.value` in `@input.capture`, `@input` and `@change`. A checkbox value is its submission value. Its checked state is separate. Selects and checkboxes fire plain Events. Rust projects absent inputType and data as empty strings and isComposing as false in delegated input handlers. Text editors using `@input` with `v-model` or [controlled `:value`](../../tools/events/Controlled.rv) expose `target.value`, `inputType`, `isComposing` and `data`. Deletion projects `data` as an empty Rust string or JS/TS null. For controlled inputs the handler decides whether to update the source. Edits rejected by the handler revert without a change event on blur. After a [once listener](../../tools/events/ControlledOnce.rv) runs, subsequent edits stay in the editor and can trigger change on blur. With `v-model`, the model updates after target capture and before ordinary input listeners. The `.lazy` modifier waits for change. See [Rust](../../tools/events/ModelInput.rv), [TS](../../tools/events/ModelInputTS.rv) and the [reactive capture timing difference](../../tools/events/README.md#text-input-and-model-listeners).',
             "", "| Name | Interface | Target | Bubbles | Cancelable | Composed | Stage | Candidate | Projected fields |", "|---|---|---|---|---|---|---|---|---|"]
    for e in events:
        lines.append("| " + " | ".join(str(e[k]).replace("|", " or ") for k in
                     ("name", "interface", "target", "bubbles", "cancelable", "composed", "stage", "candidateBinding")) + " | " + ", ".join(e["projectedFields"]) + " |")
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
    ("Window and layout", "窗口与布局", "window div section article header footer main aside figure figcaption blockquote address hgroup dl dt dd search ul ol li"),
    ("Text and navigation", "文字与导航", "nav a text span strong b em i u ins small mark code kbd samp var cite abbr time data dfn p br hr h1 h2 h3 h4 h5 h6"),
    ("Forms and state", "表单与状态", "form label input textarea button switch select option progress fieldset legend output details summary"),
    ("Overlays and graphics", "浮层与图形", "dialog img svg canvas drawing surface"),
]
if sorted(t for _, _, tags in groups for t in tags.split()) != sorted(contracts):
    raise SystemExit("Update the tag groups")
notes = {
    "window": "单个根窗口，宽高使用整数像素。",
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
    "img": "提供替代文本。网络图片须显式启用。",
    "svg": "仅单条静态 path，使用 d 和 fill=currentColor。",
    "surface": "外部帧。纹理需兼容的 Windows ANGLE 宿主，离线只验证几何。",
}
for tag in "canvas drawing".split():
    notes[tag] = "绑定 Rust 图形字段，或用 native-ref 提交脚本批次。用 CSS 设置视口，不支持图形子标签。"
for tag in "section article header footer main aside figure figcaption blockquote address hgroup dl dt dd search".split():
    notes[tag] = "提供块布局和类型选择器，无隐式地标角色。"
for tag in "b strong span em i u ins small mark code kbd samp var cite abbr time data dfn".split():
    notes[tag] = "行内文字使用静态类，混排时没有独立布局盒。"
for tag in "p h1 h2 h3 h4 h5 h6".split():
    notes[tag] = "支持文本、嵌套行内强调与 br。"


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
        ("State and click", "状态与点击", "languages/Rust", "languages/TypeScript"),
        ("Text editing and getters", "输入和计算值", "hello-world/Rust", "hello-world/App"),
        ("Boolean models and classes", "布尔模型和动态类", "counter/Rust", "counter/Counter"),
        ("Parent state and child inputs", "父状态和子组件输入", "bindings/Rust", "bindings/Bindings"),
        ("Props", "属性", "bindings/SnapshotRust", "bindings/Snapshot"),
        ("Emit an event", "发送事件", "events/DraftRust", "events/Draft"),
        ("Receive an event", "接收事件", "events/Rust", "events/Events"),
        ("Import and slots", "导入与插槽", "registry/Rust", "registry/RegistryDemo"),
    ]
    syntax = page("syntax", tr("Rust and TypeScript syntax", "Rust 与 TypeScript 语法对照"))
    syntax.append(tr("Each pair comes from real source files. The template is shown once using the Rust import names. "
                     "Follow each link for that version’s imports, styles and parent.",
                     "以下写法从实际工程提取。每组只展示一次模板，沿用 Rust 版本的组件名。点击源码链接查看对应的导入、样式和父组件。"))
    for en, cn, left, right in pairs:
        syntax.append("## " + tr(en, cn))
        for lang, rel in [("Rust", left), ("TypeScript", right)]:
            src = (ROOT / "examples" / (rel + ".rv")).read_text(encoding="utf8")
            if lang == "Rust":
                template = re.search(r"<template>.*?</template>", src, re.S)[0]
                syntax.append("```vue\n" + template + "\n```")
            script_block = re.search(r"<script[^>]*>.*?</script>", src, re.S)[0]
            expected = "rust" if lang == "Rust" else "ts"
            if f'lang="{expected}"' not in script_block:
                raise SystemExit(f"Wrong language {rel}")
            syntax.append(f"**[{lang}](../../examples/{rel}.rv)**\n\n```vue\n{script_block}\n```")
    output(REF / f"syntax{suffix}.md", "\n\n".join(syntax))

    archive = [tr("# Document inventory", "# 文档清单"), tr(
        "Start with [current guides](README.md). Historical milestones describe the revision tested then. "
        "Some records only exist in Chinese. The installed CLI and the current reference take precedence.",
        "先读[当前指南](README.zh-CN.md)。历史里程碑反映当时的版本，部分记录仅有中文。以当前 CLI 与参考手册为准。")]
    files = {}
    for path in sorted(DOC.rglob("*"), key=lambda p: p.as_posix()):
        if not path.is_file() or path.suffix not in (".md", ".csv", ".json"):
            continue
        rel = path.relative_to(DOC).as_posix()
        if rel in ("archive.md", "archive.zh-CN.md"):
            continue
        category = (tr("Evidence and data", "数据和证据") if path.suffix != ".md"
                    else tr("Historical records and plans", "历史记录和计划")
                    if re.match(r"m\d|superpowers/|rust-.*review|.*audit", rel)
                    else tr("Documentation", "使用与工程文档"))
        title = path.name
        if path.suffix == ".md":
            heading = re.search(r"^# (.+)$", path.read_text(encoding="utf8"), re.M)
            if heading:
                title = heading[1].replace("[", "").replace("]", "")
        files.setdefault(category, []).append(f"- [{title}]({rel}) · `{rel}`")
    for section, entries in sorted(files.items()):
        archive.append(f"## {section} ({len(entries)})\n\n" + "\n".join(entries))
    output(DOC / f"archive{suffix}.md", "\n\n".join(archive))

# Resolve local paths relative to each document, skipping code samples.
docs = [*ROOT.glob("README*.md"), *(ROOT / "examples").glob("README*.md"), *DOC.rglob("*.md")]
# Include tracked package, example and editor guides without walking build trees.
tracked = subprocess.check_output(["git", "ls-files", "-z", "*.md"], cwd=ROOT).decode().split("\0")
docs = sorted(set(docs) | {ROOT / name for name in tracked if name})
for name in ("install", "workflow", "components", "graphics", "tooling", "templates", "reload"):
    pair = [DOC / "guide" / f"{name}{suffix}.md" for suffix in ("", ".zh-CN")]
    blocks = [re.findall(r"```.*?```", p.read_text(encoding="utf8"), re.S) for p in pair]
    if blocks[0] != blocks[1]:
        errors.append(f"Translated code drift: {name}")
    text = pair[0].read_text(encoding="utf8")
    if name == "templates":
        for directive in cap["rustView"]["directives"]:
            if f"`{directive}`" not in text:
                errors.append(f"Missing Rust directive: {directive}")
    if name == "workflow":
        steps = json.loads(re.search(r"```json\n(.*?)```", text, re.S)[1])
        if steps != json.loads((ROOT / "examples/rust-tasks/test.json").read_text())[:6]:
            errors.append("Task walkthrough drift")
    if name in ("components", "graphics"):
        file = ("examples/rust-tasks/Entry.rv" if name == "components" else
                "apps/cli/tests/fixtures/rust/graphics/App.rv")
        source = (ROOT / file).read_text(encoding="utf8")
        snippet = source.split("<style")[0].strip() if name == "components" else source[source.index("<script"):source.index("</script>")+9]
        if snippet not in text:
            errors.append(f"Source drift: {file}")
for suffix in ("", ".zh-CN"):
    parser_guide = (REF / f"parser{suffix}.md").read_text(encoding="utf8")
    doctests = (ROOT / "crates/ruvue-parser/README.md").read_text(encoding="utf8")
    if re.findall(r"```rust.*?```", parser_guide, re.S) != re.findall(r"```rust.*?```", doctests, re.S):
        errors.append("Parser guide differs from crate doctests")
for engine, tag in (("native", "input"), ("quickjs", "button"), ("v8", "select")):
    query = json.loads(subprocess.check_output([
        sys.executable, ROOT / "tools/doc_query.py", engine, tag, "--property", "display"
    ]))
    if query["element"] != contracts[tag] or query["samples"] != [
            p for p in probes if p["tag"] == tag and p["property"] == "display"]:
        errors.append(f"Query contract drift: {engine}/{tag}")
    if engine == "native" and query["rustView"] != cap["rustView"]:
        errors.append("Rust contract drift")
    if engine != "native" and query["mixedBoundary"] != cap["rustView"]["scriptAdapter"]:
        errors.append("Mixed contract drift")
for path in docs:
    text = path.read_text(encoding="utf8")
    if path.parent == ROOT / "examples" and "```vue\n" + counter + "\n```" not in text:
        errors.append(f"Counter example out of sync: {path}")
    if path.parent == ROOT and path.name.startswith("README"):
        targets = re.findall(r"docs/reference/elements(?:\.zh-CN)?\.md#([a-z0-9]+)", text)
        if sorted(targets) != sorted(contracts):
            errors.append(f"Element navigation out of sync: {path}")
    if path.parent == DOC / "guide" and path.name.startswith("templates."):
        for file in ("Rust.rv", "Counter.rv"):
            example = (ROOT / "examples/counter" / file).read_text(encoding="utf8")
            for section in ("script", "template"):
                snippet = re.search(fr"<{section}\b.*?</{section}>", example, re.S)
                if not snippet or snippet[0] not in text:
                    errors.append(f"{file} {section} out of sync: {path}")
    if path.parent == ROOT / "examples" or (path.parent == DOC / "guide" and path.name.startswith("scripts.")) or (
            path.parent == DOC and path.name.startswith("language.")):
        for lang in ("Rust", "TypeScript"):
            if (ROOT / f"examples/languages/{lang}.rv").read_text(encoding="utf8").strip() not in text:
                errors.append(f"{lang} example out of sync: {path}")
    clean = re.sub(r"```.*?```", "", text, flags=re.S)
    clean = re.sub(r"`[^`\n]*`", "inline", clean)
    links = re.findall(r"\]\(([^)\s]+)\)", clean) + re.findall(r'<img [^>]*src="([^"]+)"', clean)
    for url in links:
        if re.match(r"^[a-z]+:", url):
            continue
        loc, _, anchor = unquote(url).partition("#")
        target = (path.parent / loc).resolve() if loc else path
        if not target.exists():
            errors.append(f"{path.relative_to(ROOT)} -> {url}")
        elif anchor and target.suffix == ".md":
            headings = re.findall(r"^#+ (.+)$",target.read_text(encoding="utf8"),re.M)
            ids = [re.sub(r"[^\w -]", "", h.lower()).strip().replace(" ", "-") for h in headings]
            if anchor not in ids:
                errors.append(f"{path.relative_to(ROOT)} -> {url} (anchor)")
print(len(docs), "documents checked")
if errors:
    raise SystemExit("\n".join(errors))

if args.smoke:
    examples = {
        "hello-world": "App", "counter": "Counter", "bindings": "Bindings",
        "events": "Events", "registry": "RegistryDemo", "people": "People",
        "layouts": "LayoutDemo", "images": "App", "languages": "TypeScript",
        "rust-counter": None, "rust-tasks": None, "template-syntax": None,
    }
    runs = actions = 0
    for folder, alt in examples.items():
        base = ROOT / "examples" / folder
        scenario = base / ("test.json" if folder in ("languages", "rust-counter", "rust-tasks") else "smoke.json")
        for engine in (("native", "quickjs", "v8") if alt else ("native",)):
            stem = ({"rust-counter":"Counter", "rust-tasks":"App"}.get(folder, "Rust")
                    if engine == "native" else alt)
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
