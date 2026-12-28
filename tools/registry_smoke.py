"""Run against a clean local rehearsal or a clean public Cargo home, outside any workspace."""
import argparse
import json
import os
from pathlib import Path
import shutil
import subprocess
import tomllib

ROOT = Path(__file__).resolve().parents[1]
VERSION = tomllib.loads((ROOT / "Cargo.toml").read_text())["workspace"]["package"]["version"]


def check(ok, reason):
    if not ok:
        raise RuntimeError(reason)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("root", type=Path)
    parser.add_argument("--public", action="store_true", help="Install only an already published CLI")
    args = parser.parse_args()
    lab = args.root.resolve()
    check(not lab.is_relative_to(ROOT), "Use a fresh path outside the checkout")
    home = lab / "home"
    check(args.public != (home / "config.toml").exists(), "Unexpected registry configuration")
    if args.public:
        check(not lab.exists(), "Use an empty destination")
    dest = lab / "trials"
    dest.mkdir(exist_ok=False, parents=True)
    env = dict(os.environ, CARGO_HOME=str(home), CARGO_TARGET_DIR=str(lab / "build"),
               RUVUE_CACHE_DIR=str(lab / "hosts"), RUVUE_V8_TARGET_DIR=str(lab / "v8"))
    for key in ["RUVIS_PATH", "RUVUE_OUTPUT_DIR", "RUVUE_DEV_ROOT", "CARGO_INSTALL_ROOT"]:
        env.pop(key, None)

    def run(*command, cwd=dest):
        return subprocess.run(command, cwd=cwd, check=True, env=env, stdout=subprocess.PIPE,
                              timeout=1800).stdout

    run("cargo", "install", "ruvue-cli", "--locked", "--version", "=" + VERSION)
    cli = home / "bin" / ("ruvue.exe" if os.name == "nt" else "ruvue")

    def test(project, *command):
        result = json.loads(run(cli, *command, "--json", cwd=project))
        check(result["ok"] and all(x["ok"] for x in result["steps"]), command)
        print(project.name, result["engine"], len(result["steps"]), flush=True)
        return result

    check(json.loads(run(cli, "schema", "--json")), "Empty schema")
    check(json.loads((ROOT / "docs/ruvue.schema.json").read_bytes()) ==
          json.loads((ROOT / "apps/cli/ruvue.schema.json").read_bytes()), "Outdated packaged schema")
    for name, lang, engine in [("nativeapp", "rust", "native"), ("typescript", "ts", "quickjs"),
                                ("javascript", "js", "quickjs"), ("alternate", "ts", "v8")]:
        run(cli, "new", name, "--lang", lang, "--engine", engine)
        app = dest / name
        manifest = tomllib.loads((app / "Cargo.toml").read_text())
        check(manifest["dependencies"]["ruvue"]["version"] == "=" + VERSION, "Unexpected source")
        check(json.loads(run(cli, "check", "--json", cwd=app))["ok"], name)
        result = test(app, "test")
        check(result["requiresVm"] == (engine != "native") and result["engine"] == engine, name)
        if lang == "rust":
            run(cli, "prepare", cwd=app)
            tree = run("cargo", "tree", "-e", "normal,build", "--prefix", "none", cwd=app)
            check(not any(b"quickjs" in x or x.startswith((b"v8 ", b"ruvue-v8 "))
                          for x in tree.splitlines()), "Unexpected VM")
        run("cargo", "build", cwd=app)
    embedded = dest / "embedded"
    (embedded / "src").mkdir(parents=True)
    (embedded / "Cargo.toml").write_text(f'''[package]
name = "embedded"
version = "0.1.0"
edition = "2024"

[package.metadata.ruvue]
entry = "src/App.rv"

[dependencies]
ruvue = "={VERSION}"

[build-dependencies]
ruvue-build = "={VERSION}"
''', encoding="utf8")
    shutil.copyfile(ROOT / "examples/counter/Rust.rv", embedded / "src/App.rv")
    (embedded / "build.rs").write_text("fn main() { ruvue_build::compile_rust().unwrap(); }\n")
    (embedded / "src/main.rs").write_text("ruvue::app!();\n")
    run("cargo", "build", cwd=embedded)
    mixed = dest / "mixed"
    shutil.copytree(ROOT / "apps/cli/tests/fixtures/rust/mixed", mixed)
    for engine in ["quickjs", "v8"]:
        test(mixed, "test", "App.rv", "--engine", engine, "--scenario", "test.json")
    for app in ("dashboard", "studio"):
        copy = dest / app
        shutil.copytree(ROOT / "examples" / app, copy)
        test(copy, "test", "App.rv", "--scenario", "test.json")
    locks = [*dest.glob("*/Cargo.lock"), *(lab / "hosts/hosts").glob("*/Cargo.lock")]
    check(len(locks) > 4, "Missing generated host locks")
    official = next(p for p in tomllib.loads((ROOT / "Cargo.lock").read_text())["package"]
                    if p["name"] == "ruvis")
    check(official["source"] == "git+https://github.com/zz-ai-creator/Ruvis.git?rev=f2e245ca7e291e3f8e497d1d1493423f52d026bc#f2e245ca7e291e3f8e497d1d1493423f52d026bc" and official["version"] == "0.2.6",
          "Expected the pinned Ruvis Git revision")
    for lock in locks:
        packages = tomllib.loads(lock.read_text())["package"]
        actual = [p for p in packages if p["name"] == "ruvis"]
        check(len(actual) == 1 and all(actual[0][k] == official[k] for k in
              ("version", "source")), str(lock))
    print(f"Verified {len(locks)} registry locks")


if __name__ == "__main__":
    main()
