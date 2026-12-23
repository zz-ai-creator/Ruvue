"""Compile the machine-readable event contract against TypeScript's DOM library."""
import json
from pathlib import Path
import subprocess
import sys

root = Path(__file__).resolve().parents[2]
out = root / "target" / "event-matrix"
out.mkdir(parents=True, exist_ok=True)
contract = json.loads((root / "docs/reference/capabilities.json").read_bytes())["eventContract"]
checks = [
    '/// <reference path="../../types/ruvue.d.ts" />',
    'import { document as doc, type PlatformEvent, type EventTarget as HostTarget } from "ruvue/host";',
    'import type { NativeEventMap } from "../../types/events";',
    'type Assert<T extends true> = T;',
    'const bus = new doc.defaultView.EventTarget();',
    'const target: HostTarget = bus;',
    'bus.addEventListener("custom", function(e) { const current: typeof bus = this; const leaf: HostTarget = e.target; e.preventDefault(); }, {once:true});',
    'const accepted: boolean = bus.dispatchEvent(new doc.defaultView.CustomEvent("custom",{detail:target}));',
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
                 'declare module "*.rv" { const component:unknown; export default component; }\n',
                 encoding="utf-8")
scripts = []
for name in ("Toolbar", "DetachedPath", "EventBus", "GlobalPhase", "ListenerErrors", "MountLeaf", "RemountPath"):
    fixture = Path(__file__).with_name(name + "TS.rv").read_text(encoding="utf-8")
    body = fixture.split('<script setup lang="ts">', 1)[1].split("</script>", 1)[0]
    source = out / (name + ".ts")
    source.write_text("export {};\n" + body, encoding="utf-8")
    scripts.append(str(source))
subprocess.run(["node", sys.argv[1], "--strict", "--noEmit", "--lib", "es2022,dom", str(path), str(setup), *scripts],
               cwd=root, check=True)
print(len(contract["events"]), "events,", count, "field checks,", subscriptions, "global listener checks")
