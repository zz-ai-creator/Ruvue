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
    'import type { NativeEventMap } from "../../types/events";',
    'type Assert<T extends true> = T;',
]
count = 0
for event in contract["events"]:
    name = event["name"]
    fields = contract["fieldContracts"] | event.get("fieldOverrides", {})
    for field in event["fields"]:
        ty = fields[field]["type"]
        # DOM enums and literal unions can be more specific than the public scalar.
        checks.append(f'type Check_{name}_{field} = Assert<NativeEventMap["{name}"]["{field}"] extends {ty} ? true : false>;')
        count += 1
path = out / "event-fields.ts"
path.write_text("\n".join(checks) + "\n", encoding="utf-8")
subprocess.run(["node", sys.argv[1], "--strict", "--noEmit", "--lib", "es2022,dom", str(path)],
               cwd=root, check=True)
print(len(contract["events"]), "events,", count, "field checks")
