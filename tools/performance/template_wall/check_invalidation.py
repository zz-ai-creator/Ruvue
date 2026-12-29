"""Differential tests of fixed CSS branches and full-update fallbacks."""
import argparse
import os
from pathlib import Path
import tempfile

import compare
import fixture
import joint
import run


def one_binding(src):
    # Other cells must be invalidated by CSS alone, without a class binding.
    binding = ' :class="{ bright: bright }"'
    return src.replace(binding, "").replace('class="tile cell0"', 'class="tile cell0"' + binding)


def variants(src):
    single = one_binding(src)

    def css(rule, template=src):
        return template.replace("</style>", rule + "\n</style>")

    yield "sibling", css(".cell0.bright + .tile .label { color:#F04080; }", single), True
    yield "following", css(".cell0.bright ~ .tile .label { color:#F04080; }", single), True
    yield "descendant", css(".cell0.bright .spark .bar { background:#BB5588; }"), True
    yield "press", css(".toolbar:active .title { color:#F42080; }"), True
    yield "ordinal", css(".tile.bright:nth-child(odd) .label { color:#FA7000; }"), True
    yield "focus", css(".toolbar:focus-within .title { color:#F42080; }"), True
    yield "visibility", css(".cell0.bright { display:none; }"), True
    yield "geometry", css(".cell0.bright { width:18px; }"), True
    yield "border", css(".tile.bright { border:2px solid #EC2868; border-radius:7px; }"), True
    yield "opacity", css(".tile.bright { opacity:0.45; }"), True
    yield "type", css(".tile.bright .label { font-size:16px; letter-spacing:2px; }"), True
    yield "case", css(".tile.bright .label { text-transform:lowercase; }"), True
    yield "mixed", css(".cell0.bright .label { color:#FA7000; font-size:16px; }"), True
    yield "literal", css(".meta.bright { color:#F42080; }",
                         src.replace('class="meta"', 'class="meta" :class="{ bright: bright }"')), True
    yield "relay", css(".tile.bright .spark .bar { background:#EF1850; }"), True
    yield "mixed-parent", css(".cell1.bright { border-radius:0px; }"
                              ".cell1.bright .label { color:#FF0099; }"), True
    yield "hover-press", css(".action:hover { color:#FF0099; }"
                             ".action:active { color:#11FC80; }"), True
    yield "conditional", src.replace('<div class="bar ', '<div v-if="bright" class="bar ', 1), False
    yield "ancestor", css(".row:has(.bright) .bar { background:#BB5588; }"), True
    yield "ancestor-one", css(".row:has(.bright) .bar { background:#BB5588; }", single), True
    yield "parent-one", css(".row:has(> .bright) .label { color:#FA7000; }", single), True
    yield "child-rank-one", css(".row:has(> .bright:nth-child(1)) .label { color:#FA7000; }", single), True
    yield "descendant-rank-one", css(".row:has(.bright:first-of-type) .bar { background:#BB5588; }", single), True
    yield "filtered-one", css(".tile:nth-child(2 of .bright, .cell1) .label { color:#FA7000; }", single), True
    # Releasing a button changes an ancestor predicate and text together.
    # Overlapping text leaves must stay in the complete relation group.
    yield "group-press", css(".wall:has(.action:active) .title { color:#E81580; }"), True
    yield "group-color-one", css(".row:has(> .bright) .label { color:#D81880; }"
                                 ".row:has(.bright) .spark { background:#FFE080; }", single), True
    yield "chain-one", css(".wall:has(> .row > .bright) .title { color:#FA7000; }", single), False


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--bin-dir", type=Path, required=True)
    parser.add_argument("--out", type=Path, required=True)
    parser.add_argument("--skia", action="store_true",
                        help="use the Skia probe with sparse layout and drawing disabled for the oracle")
    args = parser.parse_args()
    out = args.out.resolve()
    out.mkdir(parents=True, exist_ok=False)
    ext = ".exe" if os.name == "nt" else ""
    compiler, host = [args.bin_dir.resolve() / ("rv-wall-" + n + ext) for n in ("compile", "host")]
    seed = out / "seed"
    meta = fixture.generate(seed, 2)
    source = (seed / "src/App.rv").read_text(encoding="utf8")
    env = {k: v for k, v in os.environ.items() if not k.startswith(("RUVUE_", "WALL_"))}
    ref = run.compile_view(compiler, seed, env, "seed")
    controls = {"all": source, "single": one_binding(source)}
    baselines = {}
    cases = [(f"reference-{k}", v, True) for k, v in controls.items()]
    for name, content, local in [*cases, *variants(source)]:
        print(name, flush=True)
        case = out / name
        (case / "src").mkdir(parents=True)
        (case / "src/App.rv").write_bytes(content.encode())
        view = run.compile_view(compiler, case, env, "source")
        if view["host_sha256"] != ref["host_sha256"]:
            raise ValueError("variant needs a different host")
        with tempfile.TemporaryDirectory(dir=case) as tmp:
            for mode in ("full", "local"):
                pixels = Path(tmp) / mode
                pixels.mkdir()
                dest = case / mode
                dest.mkdir()
                opts = dict(env, RUVUE_FORCE_FULL_SYNC="1" if mode == "full" else "0")
                if args.skia and mode == "full":
                    opts.update(joint.FULL)
                records = compare.replay(host, case / "view.rvui", meta, opts, dest, "events",
                                         2, trace=True, audit=pixels)
                for event in records:
                    if event["phase"] == "up" and bool(event["partial"]) != (local and mode == "local"):
                        raise ValueError(f"{name} {mode} unexpected plan {event}")
                if name.endswith("-one") and local and mode == "local":
                    for event in records:
                        if event["phase"] == "up" and event["action"] == "tone":
                            if event["planned"] >= event["mounted"] * 0.6:
                                raise ValueError(f"{name} updated unrelated rows")
                if mode == "local" and name in ("ancestor", "ancestor-one", "parent-one",
                                                "group-color-one", "filtered-one"):
                    for event in records:
                        if event["phase"] != "up" or event["action"] == "tone":
                            continue
                        leaves = 1 if event["action"] == "one" else meta["cells"]
                        if event["planned"] > leaves + 5 or event["changes"] != leaves + 1:
                            raise ValueError(f"{name} expanded unrelated selectors or lost text: {event}")
                if name == "reference-all" and mode == "local":
                    for event in records:
                        if event["phase"] == "up" and event["action"] in ("batch", "tone"):
                            if event["styled"] > 1:
                                raise ValueError(f"plain visual update rebuilt extra styles: {event}")
                            per_cell = 2 if event["action"] == "tone" else 1
                            if event["changes"] != per_cell * meta["cells"] + 1:
                                raise ValueError(f"missing visual updates: {event}")
                if mode == "local" and name in ("opacity", "border", "type", "case", "mixed"):
                    for event in records:
                        if event["phase"] == "up" and event["action"] == "tone":
                            minimum = 2 if name == "mixed" else meta["cells"]
                            if event["styled"] < minimum:
                                raise ValueError(f"{name} skipped a required style resolution: {event}")
            proof = compare.compare_surfaces(Path(tmp) / "full", Path(tmp) / "local", records, meta)
            if name.startswith("reference-"):
                baselines[name.removeprefix("reference-")] = proof
            else:
                sparse = name.endswith("-one") or name in ("sibling", "following")
                reference = baselines["single" if sparse else "all"]
                if proof == reference:
                    raise ValueError(f"{name} had no observable effect on the rendered pixels")
            run.write(case / "pixels.json", proof)


if __name__ == "__main__":
    main()
