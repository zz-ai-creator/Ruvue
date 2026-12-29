"""Offline checks for the optional executable, comparison and compiler integration."""
import argparse
import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile

from check import DEFAULT, HERE, batch, color, index


def run(code, *args, env=None):
    result = subprocess.run(args, cwd=HERE, capture_output=True, env=env, timeout=90)
    assert result.returncode == code, (args, result.returncode, result.stdout[:800], result.stderr[:600])
    return json.loads(result.stdout) if result.stdout else None


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--cli", type=Path, required=True)
    parser.add_argument("--exe", type=Path, default=DEFAULT)
    args = parser.parse_args()
    cli, exe = args.cli.resolve(), args.exe.resolve()

    def check(name, code=0, *, enabled=True, tool=exe):
        flags = ["--css-reference"] if enabled else []
        return run(code, cli, "check", name, "--fast", "--json", *flags,
                   env=dict(os.environ, RUVUE_CSS_REFERENCE=str(tool)))

    def compare(name, code=0, *extra):
        return run(code, sys.executable, "-X", "utf8", "check.py", name, "--exe", exe, *extra)

    caps = run(0, cli, "capabilities", "--json")
    assert caps["cssReference"]["optional"] and "cssReference" not in caps["rustView"]
    assert color("color(srgb 1 0.5 0 / 0.5)") == color("rgba(255, 128, 0, 0.5)")
    assert color("color(srgb 1.1 0 0)") != "#ff0000ff"
    assert not compare("example.json", 0, "--actual", "example-actual.json")["differences"]
    assert len(compare("invalid.json", 1)["diagnostics"]) == 2
    result = compare("accepted.json", 0, "--actual", "ruvue-actual.json")
    assert len(result["observations"]) == 24 and not result["differences"]
    expected = index(result["observations"])
    assert len(compare("fixture.json", 1, "--actual", "ruvue-actual.json")["differences"]) == 1
    assert check("sample.rv")["cssReference"] == {
        "engine": "stylo", "sheets": 2, "issues": 0, "skipped": [], "rules": 2
    }
    result = check("invalid.rv", 1)
    issue, = [d for d in result["diagnostics"] if d["code"] == "RV9103"]
    assert (issue["line"], issue["column"]) == (10, 15)
    result = check("supports.rv", 1)
    assert result["cssReference"]["issues"] == 0 and result["diagnostics"][0]["code"] == "RV9001"

    with tempfile.TemporaryDirectory() as folder:
        temp = Path(folder)
        missing = temp / "missing-tool"
        assert "cssReference" not in check("sample.rv", enabled=False, tool=missing)
        assert "RUVUE_CSS_REFERENCE" in check("sample.rv", 1, tool=missing)["diagnostics"][0]["message"]
        codes = [d["code"] for d in check("invalid.rv", 1, tool=missing)["diagnostics"]]
        assert codes == ["RV9001", "RV9105"], codes
        app = temp / "App.rv"
        raw = '<template><window/></template>' + '\r\n<style>/*中🙂*/.chip{color:??;}</style>'
        app.write_bytes(raw.encode())
        issue, = [d for d in check(app, 1)["diagnostics"] if d["code"] == "RV9103"]
        assert issue["line"] == 2 and issue["byte"] == raw.encode().index(b"color:")
        assert issue["column"] == raw.splitlines()[1].index("color:") + 1
        app.write_text('<template><window/></template><style src="./theme.css"></style>')
        (temp / "theme.css").write_text(".chip { color: red; }")
        assert check(app)["cssReference"]["sheets"] == 1
        app.write_text('<template><window/></template><style>@import "theme.css";</style>')
        assert check(app)["cssReference"]["sheets"] == 2
        app.write_text('<template><window/></template><style>.unused{color:bad;}</style>')
        assert check(app, enabled=False)["ok"]
        assert check(app, 1)["diagnostics"][0]["code"] == "RV9103"
        app.write_text('<template><window/></template><style lang="scss">.x{}</style>')
        assert check(app, 1)["cssReference"]["skipped"]
        accepted = json.loads((HERE / "accepted.json").read_text(encoding="utf-8"))
        app.write_text('<template><window width="800px" height="600px">' + accepted["html"]
                       + '</window></template><style>' + accepted["css"] + "</style>", encoding="utf-8")
        assert check(app)["cssReference"]["issues"] == 0
        # Compare the current compiler directly for all statically resolved cases.
        # Six require mounted siblings, ancestors or a selected media breakpoint.
        ir = run(0, cli, "ir", app, "--json")
        assert ir["irVersion"] == 1
        nodes = [node for node in ir["program"]["ui"]["nodes"]
                 if any(c[0] == "chip" for c in node["query_classes"])]
        assert len(nodes) == len(expected) == 24
        for i, node in enumerate(nodes):
            if i in {9, 10, 11, 12, 18, 20}:
                continue
            style, = node["styles"]
            assert style["alpha"] is None and style["relative_background"] is None
            rgb = style["background"]
            value = "transparent" if rgb is None else f"#{rgb:06x}"
            assert color(value) == expected[".chip", i, "background-color"], (i, value)
        request = temp / "request.json"
        request.write_text(json.dumps(dict(accepted, css='@import "local.css";')))
        compare(request, 2)
        request.write_text(json.dumps({"observations": []}))
        compare("example.json", 1, "--actual", request)
        duplicate = json.loads((HERE / "example-actual.json").read_text(encoding="utf-8"))
        duplicate["observations"].append(duplicate["observations"][0])
        request.write_text(json.dumps(duplicate))
        compare("example.json", 2, "--actual", request)
        accepted["queries"][0]["selector"] = ".absent"
        request.write_text(json.dumps(accepted))
        compare(request, 2)
        accepted["queries"] = [{"selector": ".chip", "properties": ["not-a-property"]}]
        request.write_text(json.dumps(accepted))
        compare(request, 2)
    media = dict(html='<span></span>', css='@media(min-width:700px){span{opacity:.5}}',
                 queries=[dict(selector="span", properties=["opacity"])])
    responses = batch(exe, [dict(media, viewport=[w, 600]) for w in (600, 800)])
    assert [r["observations"][0]["value"] for r in responses] == ["1", "0.5"]
    print("Standalone comparison and CLI checks passed.")


if __name__ == "__main__":
    main()
