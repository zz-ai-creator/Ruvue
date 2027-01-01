"""Verify the public CLI rejects retired Rust event forms for the right reason."""
import argparse
import json
from pathlib import Path
import subprocess
import tempfile

ROOT = Path(__file__).resolve().parents[2]


def check(cli, source, renderer, error=None):
    cmd = [cli, "check", source, "--engine", "native", "--json"]
    if renderer is None:
        cmd.append("--fast")
    elif renderer != "crates.io":
        cmd.extend(["--ruvis-path", str(Path(renderer).resolve())])
    result = subprocess.run(cmd, cwd=ROOT, capture_output=True, timeout=600)
    if result.returncode != int(error is not None):
        raise RuntimeError((cmd, result.returncode, result.stdout[-2000:], result.stderr[-2000:]))
    record = json.loads(result.stdout)
    if record["ok"] is not (error is None):
        raise RuntimeError(record)
    if error is None:
        if record["diagnostics"]:
            raise RuntimeError(record["diagnostics"])
        return
    code, message, anchor = error
    diagnostic, = record["diagnostics"]
    lines = source.read_text(encoding="utf-8").splitlines()
    if (diagnostic["code"] != code or diagnostic["message"] != message
            or Path(diagnostic["file"]).resolve() != source.resolve()
            or not 1 <= diagnostic["line"] <= len(lines)
            or anchor not in lines[diagnostic["line"] - 1]):
        raise RuntimeError(diagnostic)


def replace_region(source, begin, end, replacement):
    text = source.read_text(encoding="utf-8")
    if text.count(begin) != 1 or text.count(end) != 1:
        raise ValueError(f"Update migration fixture for {source}")
    start = text.index(begin)
    return text[:start] + replacement + text[text.index(end, start):]


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("cli", type=Path)
    parser.add_argument("--renderer", help="Include full Rust method-body checking")
    args = parser.parse_args()
    cli = args.cli.resolve()
    root = ROOT / "target"
    root.mkdir(exist_ok=True)
    with tempfile.TemporaryDirectory(dir=root) as folder:
        if args.renderer is not None:
            current = ROOT / "tools/events/SyncImplicit.rv"
            old = Path(folder) / "DispatchOnly.rv"
            old.write_text(replace_region(
                current, "        for cancelable", "    }\n    fn receive",
                '        let _ = node.dispatch_event("notify", "same".to_string(), true);\n'
            ), encoding="utf-8")
            check(cli, current, args.renderer)
            check(cli, old, args.renderer, (
                "RV9002", "E0599 no method named `dispatch_event` found for struct `ruvue_runtime::web::Element` in the current scope",
                "node.dispatch_event("))
        else:
            current = ROOT / "tools/m35/Keyboard.rv"
            old = Path(folder) / "OldKey.rv"
            old.write_text(replace_region(current, "    fn down", "    fn up", """    fn down(&mut self, key:String, code:String, shift:bool, ctrl:bool, alt:bool, meta:bool, repeat:bool) {
        self.message=format!("{key}/{code}/{shift}/{ctrl}/{alt}/{meta}/{repeat}");
    }
"""), encoding="utf-8")
            check(cli, current, None)
            check(cli, old, None, (
                "RV9001", "A native Rust method listener requires one Event parameter. Use an explicit call for other arguments",
                '@keydown.prevent="down"'))


if __name__ == "__main__":
    main()
