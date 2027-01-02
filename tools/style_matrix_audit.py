"""Offline RA audit. Evidence only. Never an API permission source."""
import json
import re
from collections import Counter
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
OUT = ROOT / "docs/architecture/style-matrix.json"


def read(path):
    return (ROOT / path).read_text(encoding="utf8")


def build():
    cap = json.loads(read("docs/reference/capabilities.json"))
    probes = json.loads(read("docs/reference/css-probes.json"))
    assert probes["count"] == len(probes["probes"]) == cap["cssContract"]["count"]
    live = read("crates/ruvue-backend-ruvis/src/emit/live.rs")
    block = live.split("const INLINE_STYLE_KEYS:", 1)[1].split("];", 1)[0]
    dynamic = set(re.findall(r'"([a-z-]+)"', block))
    assert "background" in dynamic and "background-color" in read("crates/ruvue-compiler/src/template.rs")
    dynamic.add("background-color")
    motion = cap["cssLite"]
    allowed = set(cap["liteContract"]["allowedMembers"])
    rows = []
    def add(kind, name, static="-", reactive="-", web="-", animation="-", hmr="-", **extra):
        rows.append(dict(kind=kind, name=name, static=static, reactive=reactive,
                         web=web, animation=animation, hmr=hmr, **extra))

    assert set(cap["elements"]) == set(cap["elementContracts"])
    for tag, contract in sorted(cap["elementContracts"].items()):
        attrs = set(contract["attributes"])
        for key in sorted({a.removeprefix(":") for a in attrs}):
            binding = ":" + key in attrs
            special = key.startswith(("@", "v-"))
            add("element", key, "listed" if key in attrs and not special else "?",
                "colon" if binding else "syntax" if special else "?", "?", "?",
                "inline-subset" if key == "class" else "?", tag=tag)

    rust = cap["rustView"]
    for name in sorted(set(cap["directives"]) | set(rust["directives"]) |
                       {"v-html", "v-once", "v-pre", "v-memo", "v-cloak"}):
        add("vue", name, reactive="listed" if name in rust["directives"] else "?",
            topLevel=name in cap["directives"])
    for name in ("props", "attribute-fallthrough", "class", "style", "interpolation"):
        add("vue", name, reactive="subset", hmr="inline-subset" if name == "class" else "?")

    slots = {"background", "background-color", "min-width", "min-height", "gap",
             "column-gap", "row-gap", "margin", "padding"}
    slots.update(f"{k}-{side}" for k in ["margin", "padding"] for side in ["left", "right", "top", "bottom"])
    custom = set(rust["customPropertyBindings"]["targets"])
    all_css = custom | dynamic | slots | set(motion["animations"]) | set(motion["transitions"])
    evidence = {}
    for source, entries, field in [("frozen", probes["probes"], "outcome"),
                                   ("examples", cap["cssProbes"], "status")]:
        for index, p in enumerate(entries):
            evidence.setdefault(p["property"], []).append([source, index, p[field]])
    for prop in sorted(all_css | set(evidence) | {"--*", "z-index"}):
        refs = evidence.get(prop, [])
        anim = [k for k in ("animations", "transitions") if prop in motion[k]]
        add("css", prop, sorted({r[2] for r in refs}) or "?",
            "key" if prop in dynamic else "custom-subset" if prop == "--*" else "?",
            "snapshot" if prop in {"width", "height", "opacity", "z-index"} else "?",
            anim or "?", "slot-candidate" if prop in slots else "?", refs=refs, variableTarget=prop in custom)

    targets = {
        "DOM": {"Element": "classList className getAttribute setAttribute removeAttribute",
                "DOMTokenList": "value length item contains add remove toggle replace supports"},
        "CSSOM": {"Window": "getComputedStyle", "HTMLElement": "style", "SVGElement": "style",
                  "CSSStyleDeclaration": "cssText length item getPropertyValue getPropertyPriority setProperty removeProperty parentRule",
                  "CSSStyleSheet": "cssRules insertRule deleteRule replace replaceSync",
                  "CSSStyleRule": "style selectorText", "CSSStyleProperties": "*"},
        "TypedOM": {"Element": "computedStyleMap", "HTMLElement": "attributeStyleMap",
                    "SVGElement": "attributeStyleMap", "StylePropertyMapReadOnly": "size get getAll has",
                    "StylePropertyMap": "set append delete clear", "CSSStyleValue": "parse parseAll",
                    "CSSUnitValue": "value unit", "CSSKeywordValue": "value",
                    "CSSNumericValue": "to toSum add sub mul div min max equals type",
                    "CSSUnparsedValue": "length", "CSSTransformValue": "length is2D toMatrix"}}
    for group, objects in targets.items():
        for owner, members in objects.items():
            for member in members.split():
                name = owner + "." + member
                add(group, name, web="listed" if "web." + name in allowed else "not-listed")
    assert not any("web." + r["name"] in allowed for r in rows if r["web"] == "not-listed")
    assert sum(len(r.get("refs", [])) for r in rows) == probes["count"] + len(cap["cssProbes"])
    assert len(set((r["kind"], r.get("tag"), r["name"]) for r in rows)) == len(rows)
    return dict(scope="audit-only", grantsAccess=False,
                counts=dict(Counter(r["kind"] for r in rows)), rows=rows)


if __name__ == "__main__":
    report = build()
    OUT.write_bytes((json.dumps(report, ensure_ascii=False, separators=(",", ":")).replace(
        '},{"kind":', '},\n{"kind":') + "\n").encode())
    print(report["counts"])
