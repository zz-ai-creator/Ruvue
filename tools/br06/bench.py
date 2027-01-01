"""Windows x64 link experiment. Run from a VS x64 developer prompt."""

import json
import os
import shutil
import subprocess as sp
import sys
import time
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[1]
LAB = ROOT / "target/br06"
LAB.mkdir(parents=True, exist_ok=True)


def write(p, s):
    p.parent.mkdir(parents=True, exist_ok=True)
    p.write_text(s, encoding="utf8", newline="\n")


def init():
    sp.run(["rustc", HERE / "meter.rs", "-o", LAB / "brlink.exe"], check=True, cwd=LAB)
    shutil.copyfile(LAB / "brlink.exe", LAB / "brwrap.exe")


def setup(group):
    d = LAB / group
    src = d / "src"
    if src.exists():
        raise RuntimeError(f"Use a fresh directory: {src}")
    src.mkdir(parents=True)
    for f in (
        "Cargo.toml",
        "Cargo.lock",
        "README.md",
        "LICENSE",
        "crates",
        "apps/cli",
        "vendor",
    ):
        p = ROOT / f
        if p.is_dir():
            shutil.copytree(
                p,
                src / f,
                ignore=shutil.ignore_patterns("target", ".git", "node_modules"),
            )
        elif p.exists():
            shutil.copy(p, src / f)
    mode = group[0]
    app = src / "probe"
    write(
        src / "Cargo.toml",
        (src / "Cargo.toml")
        .read_text()
        .replace("members = [", 'members = ["probe",', 1),
    )
    deps = 'ruvue = {path="../crates/ruvue"}\n'
    extra = ""

    def lib(path):
        p = src / path / "Cargo.toml"
        write(p, p.read_text() + '\n[lib]\ncrate-type=["dylib"]\n')

    if mode in "CDE":
        meta = json.loads(
            sp.check_output(
                [
                    "cargo",
                    "metadata",
                    "--locked",
                    "--offline",
                    "--format-version",
                    "1",
                    "--filter-platform",
                    "x86_64-pc-windows-msvc",
                ],
                cwd=ROOT,
            )
        )
        manifests = [
            Path(p["manifest_path"])
            for p in meta["packages"]
            if p["name"] == "skia-bindings"
        ]
        assert len(manifests) == 1
        overlay = src / "skia-overlay"
        shutil.copytree(manifests[0].parent, overlay)
        p = overlay / "build_support/binaries_config.rs"
        line = "cargo::add_static_link_libs(&target, self.built_libraries(true));"
        assert p.read_text().count(line) == 1
        write(
            p,
            p.read_text().replace(
                line,
                'println!("cargo:rustc-link-search=native={}","'
                + (LAB / "native").as_posix()
                + '"); println!("cargo:rustc-link-lib=dylib=br_skia");',
            ),
        )
        p = src / "Cargo.toml"
        write(
            p,
            p.read_text() + '\n[patch.crates-io.skia-bindings]\npath="skia-overlay"\n',
        )
    if mode in "DE":
        pack = src / "sdk"
        write(
            src / "Cargo.toml",
            (src / "Cargo.toml")
            .read_text()
            .replace("members = [", 'members = ["sdk",', 1),
        )
        libs = 'skia-safe={version="=0.157.0",default-features=false}\n'
        exports = "pub use skia_safe;\n"
        if mode in "DE":
            libs += 'cfg-if="1"\ntaffy={version="0.16.1",default-features=false}\nserde_json="1"\nwinit={version="0.30.13",default-features=false}\n'
            exports += "pub use {cfg_if,taffy,serde_json,winit};\n"
        write(
            pack / "Cargo.toml",
            '[package]\nname="br-sdk"\nversion="0.1.0"\nedition="2024"\n[lib]\ncrate-type=["dylib"]\n[dependencies]\n'
            + libs,
        )
        write(pack / "src/lib.rs", exports)
        deps += 'br-sdk={path="../sdk"}\n'
        extra = "extern crate br_sdk;\n"
    if mode in "DE":
        for rel in ["vendor/ruvis/crates/ruvis"] + (
            ["crates/ruvue-runtime"] if mode == "E" else []
        ):
            folder = src / rel
            p = folder / "Cargo.toml"
            sdk = os.path.relpath(src / "sdk", folder).replace(os.sep, "/")
            write(p, p.read_text() + f'\n[dependencies.br-sdk]\npath="{sdk}"\n')
            p = folder / "src/lib.rs"
            write(p, p.read_text(encoding="utf8") + "\nextern crate br_sdk;\n")
        lib("vendor/ruvis/crates/ruvis")
    if mode == "E":
        lib("crates/ruvue-runtime")
    write(
        app / "Cargo.toml",
        '[package]\nname="br-app"\nversion="0.1.0"\nedition="2024"\n[dependencies]\n'
        + deps,
    )
    write(app / "src/main.rs", extra + (HERE / "main.rs").read_text())
    return src


def env(group):
    e = os.environ.copy()
    e.update(
        RU_CACHE="off",
        CARGO_TARGET_DIR=str(LAB / group / "build"),
        CARGO_BUILD_JOBS="6",
        RUSTC_WRAPPER=str(LAB / "brwrap.exe"),
        BR_LINK=shutil.which("link.exe"),
        CARGO_PROFILE_DEV_DEBUG="2" if group[0] == "A" else "0",
        CARGO_PROFILE_DEV_INCREMENTAL="true",
        CARGO_TARGET_X86_64_PC_WINDOWS_MSVC_LINKER=str(LAB / "brlink.exe"),
    )
    if "MSVC" not in e["BR_LINK"]:
        raise ValueError("Use an x64 VS prompt")
    if group == "B7":
        sysroot = Path(
            sp.check_output(["rustc", "--print", "sysroot"]).decode().strip()
        )
        lld = LAB / "lld-link.exe"
        if not lld.exists():
            shutil.copyfile(
                sysroot / "lib/rustlib/x86_64-pc-windows-msvc/bin/rust-lld.exe", lld
            )
        e["PATH"] = str(sysroot / "bin") + os.pathsep + e["PATH"]
        e["BR_LINK"] = str(lld)
    if group[0] in "DE":
        e["RUSTFLAGS"] = "-Cprefer-dynamic"
    return e


def group_release(g):
    return g[0] == "F"


def build(g, tag):
    d = LAB / g
    e = env(g)
    log = d / (tag + ".tsv")
    if log.exists():
        raise ValueError(log)
    e["BR_LOG"] = str(log)
    cmd = [
        "cargo",
        "build",
        "--offline",
        "-p",
        "br-app",
        "--message-format=json-render-diagnostics",
    ]
    if group_release(g):
        cmd += ["--release"]
    if tag != "cold":
        cmd += ["--locked"]
    t = time.perf_counter()
    with open(d / (tag + ".jsonl"), "wb") as out, open(d / (tag + ".log"), "wb") as err:
        r = sp.run(cmd, check=False, cwd=d / "src", env=e, stdout=out, stderr=err)
    seconds = time.perf_counter() - t
    print(g, tag, round(seconds, 3), r.returncode, flush=True)
    write(d / (tag + ".time"), str(seconds))
    r.check_returncode()


if __name__ == "__main__":
    if sys.argv[1] == "init":
        init()
    else:
        for g in sys.argv[1:]:
            setup(g)
            build(g, "cold")
