"""Create a diagnostic variant while keeping the original components and geometry."""
import argparse
from pathlib import Path


def generate(entry, out, rows, changed):
    entry, out = entry.resolve(), out.resolve()
    if entry == out:
        raise ValueError("Use a separate output path")
    source = entry.read_text(encoding="utf8")

    if not 1 <= changed <= rows:
        raise ValueError("Invalid change count")
    out.parent.mkdir(exist_ok=True, parents=True)
    for marker in ('(1..=100)', 'label.ends_with("100")', 'for row in &mut self.rows {'):
        if source.count(marker) != 1:
            raise ValueError("Expected the native performance workload")
    source = source.replace('(1..=100)', f'(1..={rows})')
    source = source.replace('label.ends_with("100")', f'label.ends_with("{rows}")')
    source = source.replace('for row in &mut self.rows {',
        f'let count = if label.ends_with("{rows}") {{ self.rows.len() }} else {{ {changed} }};\n'
        '        for row in self.rows.iter_mut().take(count) {')
    component = entry.with_name("Row.rv")
    dest = out.with_name("Row.rv")
    if out == dest or (dest.exists() and component.read_bytes() != dest.read_bytes()):
        raise ValueError("Conflicting Row.rv")
    if not dest.exists():
        dest.write_bytes(component.read_bytes())
    out.write_text(source, encoding="utf8", newline="\n")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--entry", type=Path, default=Path(__file__).with_name("App.rv"))
    parser.add_argument("--rows", type=int, choices=[100, 1000], required=True)
    parser.add_argument("--changed", type=int, choices=[1, 10, 100], required=True)
    parser.add_argument("--out", type=Path, required=True)
    args = parser.parse_args()
    generate(args.entry, args.out, args.rows, args.changed)
