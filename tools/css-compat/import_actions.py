"""Run the full import check and materialize the ordinary check and emit outputs."""
import hashlib
import json
import os
import subprocess

from audit_warnings import shared_trace


def compile_case(cli, directory, css, *, serial=False, worker=None):
    """css is literal control data or the original sheet path and its pinned SHA-256."""
    row = {"case": directory.name}
    sheet = directory / "library.css"

    def unchanged():
        if isinstance(css, bytes):
            return sheet.read_bytes() == css
        # Compare against the original file byte for byte and recheck its
        # digest. No large Python input buffer remains live during compilation.
        source, expected = css
        digest = hashlib.sha256()
        with source.open("rb") as original, sheet.open("rb") as staged:
            while chunk := original.read(65536):
                if staged.read(len(chunk)) != chunk:
                    return False
                digest.update(chunk)
            return not staged.read(1) and digest.hexdigest() == expected

    def invoke(*args):
        result = subprocess.run([cli, *args], cwd=directory, capture_output=True, timeout=60,
                                env={**os.environ, "RUVUE_CSS_TRACE": "1"})
        if not unchanged():
            raise ValueError(f"Stylesheet changed during {args[0]} in {directory}")
        return result

    # A reused output directory must never expose a previous successful artifact.
    for filename in ("check.out", "emit.out", "check.log", "emit.log", "compile.log"):
        (directory / filename).unlink(missing_ok=True)
    if serial:
        for action, flags in (("check", ["--json"]), ("emit", [])):
            result = invoke(action, "App.rv", *flags)
            (directory / (action + ".log")).write_bytes(result.stderr)
            (directory / (action + ".out")).write_bytes(result.stdout)
            row[action] = result.returncode
            if action == "check" and not result.returncode:
                assert json.loads(result.stdout)["ok"]
        code, trace = result.stdout, result.stderr
    else:
        if worker is None:
            result = invoke("check", "App.rv", "--emit-rust", "--json")
            trace = result.stderr
            if result.returncode:
                (directory / "compile.log").write_bytes(trace)
                (directory / "check.out").write_bytes(result.stdout)
                raise RuntimeError(f"Full check or emission failed in {directory}: {result.stdout[:512]!r}")
            check = json.loads(result.stdout)
            rust = check.pop("rust", None)
            if not isinstance(rust, str) or not rust.strip():
                raise ValueError(f"Missing emitted Rust in {directory}")
            code = (rust if rust.endswith("\n") else rust + "\n").encode()
        else:
            check, code, trace = worker(directory)
            if not unchanged():
                raise ValueError(f"Stylesheet changed during batch check in {directory}")
        (directory / "compile.log").write_bytes(trace)
        data = json.dumps(check, ensure_ascii=False, separators=(",", ":"))
        (directory / "check.out").write_bytes((data + "\n").encode())
        if check.get("ok") is False:
            raise RuntimeError(f"Full check or emission failed in {directory}: {data[:512]}")
        if (check.get("schemaVersion") != 1 or check.get("ok") is not True
                or check.get("checkMode") != "full" or not code.strip()):
            raise ValueError(f"Expected full check evidence and emitted Rust in {directory}")
        (directory / "emit.out").write_bytes(code)
        shared_trace(directory)
        row.update(check=0, emit=0)
    row["warnings"] = trace.count(b"warning:")
    return row, code
