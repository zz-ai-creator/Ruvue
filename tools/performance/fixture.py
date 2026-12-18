"""Create a diagnostic variant while keeping the original components and geometry."""
import argparse
import os
from pathlib import Path
import re


def generate(entry, out, rows, changed):
    entry, out = entry.resolve(), out.resolve()
    if entry == out:
        raise ValueError("Use a separate output path")
    source = entry.read_text(encoding="utf8")

    def relative_import(match):
        component = (entry.parent / match[1]).resolve(strict=True)
        relative = Path(os.path.relpath(component, out.parent)).as_posix()
        if not relative.startswith("."):
            relative = "./" + relative
        return f"from '{relative}'"

    source = re.sub(r"from '([^']+\.(?:rv|vue|ruvue))'", relative_import, source)
    start = source.index("const rows = ref([") + len("const rows = ref([")
    end = source.index("\n])", start)
    labels = ",\n".join(f'  {{ id: "{i}", title: "Row {i:03}" }}' for i in range(1, rows + 1))
    source = source[:start] + "\n" + labels + source[end:]
    old = "rows.value.map(row => ("
    if source.count(old) != 1 or source.count("label.endsWith('100')") != 1:
        raise ValueError("Expected the reference performance workload")
    source = source.replace("label.endsWith('100')", f"label.endsWith('{rows}')")
    if changed < rows:
        # Preserve all untouched row objects. The separate stall action must
        # still update the last visible row so its recovery can be verified.
        source = source.replace(old, f"rows.value.map((row, index) => index >= {changed} "
                                f"&& !label.endsWith('{rows}') ? row : (")
    out.parent.mkdir(exist_ok=True, parents=True)
    out.write_text(source, encoding="utf8", newline="\n")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--entry", type=Path, default=Path(__file__).with_name("App.rv"))
    parser.add_argument("--rows", type=int, choices=[100, 1000], required=True)
    parser.add_argument("--changed", type=int, choices=[1, 10, 100], required=True)
    parser.add_argument("--out", type=Path, required=True)
    args = parser.parse_args()
    generate(args.entry, args.out, args.rows, args.changed)
