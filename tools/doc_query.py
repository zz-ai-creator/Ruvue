"""Print the relevant slice of the generated Ruvue contract."""
import argparse
import json
from pathlib import Path

data = json.loads((Path(__file__).resolve().parents[1] / "docs/reference/capabilities.json")
                  .read_text(encoding="utf8"))
parser = argparse.ArgumentParser(description=__doc__)
parser.add_argument("engine", choices=["native", "quickjs", "v8"])
parser.add_argument("tag", choices=sorted(data["elementContracts"]))
parser.add_argument("--property")
args = parser.parse_args()
output = {"schemaVersion": data["schemaVersion"], "engine": args.engine,
          "element": data["elementContracts"][args.tag], "tag": args.tag,
          "verify": "Check the actual entry and exercise the chosen engine."}
if args.engine == "native":
    output["rustView"] = data["rustView"]
else:
    output["generalInventory"] = data["directives"]
    output["mixedBoundary"] = data["rustView"]["scriptAdapter"]
    output["scriptWatch"] = data["rustView"]["scriptWatch"]
if args.property:
    reference = Path(__file__).resolve().parents[1] / "docs/reference" / data["cssContract"]["reference"]
    records = json.loads(reference.read_bytes())["probes"]
    output["declarationProbes"] = [r for r in records
                                   if r["tag"] == args.tag and r["property"] == args.property]
    output["samples"] = [probe for probe in data["cssProbes"]
                         if probe["tag"] == args.tag and probe["property"] == args.property]
print(json.dumps(output, indent=2, ensure_ascii=True))
