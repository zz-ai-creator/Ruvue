"""Run a CSS fixture on distinct native execution paths and verify CLI evidence."""
import json
import os
from pathlib import Path
import subprocess


class NativeHosts:
    def __init__(self):
        self.executables = {}

    def run(self, cli, out, mode, *options):
        # A Rust model always uses rust-view in development, even with
        # RUVUE_DEV_HOST=off. Static Rust generation requires release mode.
        source = (out / "App.rv").read_bytes()
        rust = b'<script lang="rust">' in source
        expected = ("rust-view", "static-rust") if rust else ("shared", "compiled")
        index = ("required", "off").index(mode)
        command = [cli, "test", "App.rv", "--scenario", "steps.json", *options, "--json"]
        if rust and index:
            command.append("--release")
        result = subprocess.run(command, cwd=out, capture_output=True,
                                env=dict(os.environ, RUVUE_DEV_HOST=mode))
        if result.returncode:
            return result
        report = json.loads(result.stdout)
        if not report["ok"] or report["execution"] != expected[index]:
            raise RuntimeError((mode, expected[index], report))
        executable = Path(report["executable"]).resolve(strict=True)
        if not index:
            self.executables[source] = executable
        elif executable == self.executables.pop(source, None):
            raise RuntimeError(f"Both hosts ran the same executable {executable}")
        print("verified", report["execution"], executable.name)
        return result
