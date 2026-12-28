"""Compile the machine-readable event contract against TypeScript's DOM library."""
import json
from pathlib import Path
import shutil
import subprocess
import sys

from matrix import ADAPTER_CASES

root = Path(__file__).resolve().parents[2]
out = root / "target" / "event-matrix"
out.mkdir(parents=True, exist_ok=True)
contract = json.loads((root / "docs/reference/capabilities.json").read_bytes())["eventContract"]
if len(sys.argv) == 3:
    live = json.loads(subprocess.check_output([str(Path(sys.argv[2]).resolve()), "capabilities", "--json"], cwd=root))
    if live["eventContract"] != contract:
        raise RuntimeError("CLI eventContract differs from docs/reference/capabilities.json")
checks = [
    '/// <reference path="../../types/ruvue.d.ts" />',
    'import { document as doc, type PlatformEvent, type EventTarget as HostTarget } from "ruvue/host";',
    'import type { NativeEventMap } from "../../types/events";',
    'type Assert<T extends true> = T;',
    'const bus = new doc.defaultView.EventTarget();',
    'const target: HostTarget = bus;',
    'bus.addEventListener("custom", function(e) { const current: typeof bus = this; const leaf: HostTarget = e.target; e.preventDefault(); }, {once:true});',
    'const accepted: boolean = bus.dispatchEvent(new doc.defaultView.CustomEvent("custom",{detail:target}));',
    'const box = doc.getElementById("box");',
    'const size = new doc.defaultView.ResizeObserver(entries => {',
    '  const width: number | undefined = entries[0].contentRect?.width;',
    '});',
    'new doc.defaultView.IntersectionObserver(() => {}, {root:box});',
    'if (box) {',
    '  const inputType: string = box.type;',
    '  const authoredType: string | null = box.getAttribute("type");',
    '  // @ts-expect-error The bridge exposes a read-only type.',
    '  box.type = "radio";',
    '  size.observe(box, {box:"device-pixel-content-box"});',
    '  // @ts-expect-error The runtime rejects unknown box names.',
    '  size.observe(box, {box:"padding-box"});',
    '}',
    'new doc.defaultView.FocusEvent("focus",{relatedTarget:bus});',
]
count = subscriptions = 0
for event in contract["events"]:
    name = event["name"]
    # Compile actual listener overloads as well as the corresponding DOM types.
    for site in ("doc", "doc.defaultView"):
        if name == "resize" or (site == "doc.defaultView" and name == "load"):
            continue
        checks.append(f'{site}.addEventListener("{name}", e => {{ const event: PlatformEvent<"{name}", typeof {site}, HostTarget> = e; }});')
        subscriptions += 1
    fields = contract["fieldContracts"] | event.get("fieldOverrides", {})
    for field in event["fields"]:
        ty = fields[field]["type"]
        # DOM enums and literal unions can be more specific than the public scalar.
        checks.append(f'type Check_{name}_{field} = Assert<NativeEventMap["{name}"]["{field}"] extends {ty} ? true : false>;')
        count += 1
path = out / "event-fields.ts"
path.write_text("\n".join(checks) + "\n", encoding="utf-8")
setup = out / "event-setup.d.ts"
setup.write_text('declare function ref<T>(value:T):{value:T};\n'
                 'declare function defineModel<T>(options:{default:T}):{value:T};\n'
                 'declare function defineEmits<T extends Record<string,unknown[]>>():'
                 '<K extends keyof T>(name:K,...args:T[K])=>void;\n'
                 'declare module "*.rv" { const component:unknown; export default component; }\n',
                 encoding="utf-8")
# Retain the original required fixtures and include every TypeScript setup script.
required = {*ADAPTER_CASES, "CompositionCancel", "CompositionKeys", "DynamicDir", "Toolbar",
            "DetachedPath", "EventBus", "GlobalPhase", "ListenerErrors", "MountLeaf", "RemountPath"}
fixtures = {Path(__file__).with_name(name + "TS.rv") for name in required}
fixtures.add(root / "tools/m35/Keyboard-ts.rv")
fixtures.update(p for p in Path(__file__).parent.glob("*.rv")
                if '<script setup lang="ts">' in p.read_text(encoding="utf-8"))
scripts = []
for fixture_path in sorted(fixtures):
    name = fixture_path.stem
    fixture = fixture_path.read_text(encoding="utf-8")
    body = fixture.split('<script setup lang="ts">', 1)[1].split("</script>", 1)[0]
    source = out / (name + ".ts")
    source.write_text("export {};\n" + body, encoding="utf-8")
    scripts.append(str(source))
# Avoid Windows command length limits when tsc resolves to a command shim.
config = out / "tsconfig.fields.json"
config.write_text(json.dumps({
    "compilerOptions": {"strict": True, "noEmit": True, "target": "ES2022",
                        "lib": ["es2022", "dom", "dom.iterable"]},
    "files": [path.name, setup.name, *(Path(script).name for script in scripts)],
}), encoding="utf-8")
tsc = [shutil.which("tsc") or "tsc"] if sys.argv[1] == "-" else ["node", sys.argv[1]]
subprocess.run([*tsc, "--project", str(config)], cwd=root, check=True)
print(len(scripts), "fixtures,", len(contract["events"]), "events,", count, "field checks,", subscriptions, "global listener checks")
