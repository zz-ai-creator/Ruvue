"""Stage two CPU hosts against one immutable local Ruvis snapshot."""
import argparse
from pathlib import Path
import shutil

import compare
import run
import stage


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    for key in ("input", "ruvis", "out", "lock"):
        parser.add_argument("--" + key, type=Path, required=True)
    parser.add_argument("--previous", type=Path,
                        help="optional archived P0–P3 dynamic host source before event coalescing")
    args = parser.parse_args()
    out = args.out.resolve()
    root = args.input.resolve(strict=True)
    candidate = args.ruvis.resolve(strict=True)
    if (candidate / "crates/ruvis/Cargo.toml").exists():
        candidate = candidate / "crates/ruvis"
    seed = root / "seed"
    # Every fixture must be a document for the same archived host.
    expected = run.sha(seed / "host.rs")
    cases = compare.read(root / "results.json")
    if not cases or any(c["reference"]["host_sha256"] != expected for c in cases.values()):
        raise ValueError("baseline host source changed")
    out.mkdir(parents=True, exist_ok=False)
    names = ("joint", "pre", "previous") if args.previous else ("joint", "pre")
    for name in names:
        folder = out / name
        stage.host(folder, seed, candidate, skia=True)
        shutil.copy2(args.lock, folder / "Cargo.lock")
        # The binary names differ, the native component identity must stay identical.
        with (folder / "Cargo.toml").open("a", encoding="utf8", newline="\n") as f:
            f.write(f'\n[[bin]]\nname = "rv-{name}"\npath = "src/main.rs"\n')
        if name != "joint":
            # These packages share an identity to satisfy the native loader.
            # Separate the build-script artifact and OUT_DIR via a distinct feature.
            manifest = folder / "Cargo.toml"
            text = manifest.read_text(encoding="utf8")
            marker = 'default = ["dynamic-view", "wall-skia"]'
            if text.count(marker) != 1:
                raise ValueError("unexpected feature configuration")
            feature = "baseline-host" if name == "pre" else "previous-host"
            defaults = f'default = ["dynamic-view", "wall-skia", "{feature}"]\n{feature} = []'
            manifest.write_text(text.replace(marker, defaults), encoding="utf8", newline="\n")
            src_file = seed / "host.rs" if name == "pre" else args.previous
            shutil.copy2(src_file, folder / "src/baseline.rs")
            build = folder / "build.rs"
            src = build.read_text(encoding="utf8")
            marker = "    for (from, to) in ["
            if src.count(marker) != 1:
                raise ValueError("host instrumentation changed")
            src = src.replace(marker, '''    println!("cargo:rerun-if-changed=src/baseline.rs");
    let start = src.find("type ViewTable<T> = std::sync::Arc<[T]>;").unwrap();
    let end = src.rfind("pub(super) fn run() { main() }").unwrap();
    src.replace_range(start..end,include_str!("src/baseline.rs"));
''' + marker)
            build.write_text(src, encoding="utf8", newline="\n")


if __name__ == "__main__":
    main()
