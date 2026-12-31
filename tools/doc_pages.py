"""Markdown and index checks shared by the fast path and the CLI reference generator."""
import json
from pathlib import Path
import re
import subprocess
from urllib.parse import unquote

ROOT = Path(__file__).resolve().parents[1]
DOC = ROOT / "docs"
REF = DOC / "reference"


def document_index(suffix, output):
    entries_by_topic = {}
    chinese = suffix == ".zh-CN"
    def tr(en, cn):
        return cn if chinese else en

    sections = {
        "guide": tr("Application guides", "应用开发"),
        "reference": tr("API and syntax", "接口与语法"),
        "compatibility": tr("Compatibility", "兼容性"),
        "architecture": tr("Architecture", "架构"),
        "development": tr("Maintenance", "维护"),
    }
    index = [tr("# Document index", "# 文档索引"), tr(
        "Start with the [guides](README.md). Use the CLI from the same checkout as the reference.",
        "首次使用请从[开发指南](README.zh-CN.md)开始。查询接口时使用与参考页相同版本的 CLI。")]
    for path in sorted(DOC.rglob("*"), key=lambda p: p.as_posix()):
        if not path.is_file() or path.suffix not in (".md", ".csv", ".json"):
            continue
        rel = path.relative_to(DOC).as_posix()
        if rel in ("archive.md", "archive.zh-CN.md"):
            continue
        if path.suffix != ".md":
            category = tr("Data and schemas", "数据与结构定义")
        elif (not chinese and rel.endswith(".zh-CN.md")
              and path.with_name(path.name.removesuffix(".zh-CN.md") + ".md").exists()):
            continue
        elif chinese and path.with_suffix(".zh-CN.md").exists():
            continue
        else:
            topic = path.name.split(".")[0]
            if "/" in rel:
                category = sections.get(rel.split("/")[0], tr("Framework", "框架"))
            elif topic.startswith("css-") or topic == "stylesheets":
                category = tr("Styles and layout", "样式与布局")
            elif topic in {"images", "surface", "layout-events"}:
                category = tr("Native integration", "原生集成")
            elif topic in {"cargo-apps", "source-packages", "modules", "workspace", "build-cache",
                           "licensing", "desktop-distribution", "cli", "automation", "verification"}:
                category = tr("Tooling and distribution", "工具与分发")
            elif topic in {"performance", "incremental-audit", "template-pool"}:
                category = tr("Measurements and scope", "测量与边界")
            else:
                category = tr("Components and runtime", "组件与运行时")
        title = path.name
        if path.suffix == ".md":
            heading = re.search(r"^# (.+)$", path.read_text(encoding="utf8"), re.M)
            if heading:
                title = heading[1].replace("[", "").replace("]", "")
        entries_by_topic.setdefault(category, []).append(f"- [{title}]({rel}) · `{rel}`")
    for section, entries in sorted(entries_by_topic.items()):
        index.append(f"## {section} ({len(entries)})\n\n" + "\n".join(entries))
    output(DOC / f"archive{suffix}.md", "\n\n".join(index))


def check_handler_examples(errors):
    # Compare only the documented fragment. Bare method references are valid
    # for event-taking handlers and must not be rewritten across all snippets.
    samples = (
        ("guide/components", "examples/rust-tasks/App.rv", r"<Entry\s.*?</Entry>"),
        ("native-views", "apps/cli/tests/fixtures/rust/bindings/App.rv", r"<Action\s.*?/>"),
        ("native-views", "apps/cli/tests/fixtures/rust/bindings/App.rv", r'<input v-for="item in options".*?/>'),
        ("native-views", "examples/rust-jobs/App.rv", r'@click="[^"]+"(?=>Convert</button>)'),
    )
    for page, file, pattern in samples:
        match = re.search(pattern, (ROOT / file).read_text(encoding="utf8"), re.S)
        if not match:
            errors.append(f"Missing source fragment for {page}: {file}")
            continue
        snippet = " ".join(match[0].split())
        for suffix in ("", ".zh-CN"):
            doc = DOC / f"{page}{suffix}.md"
            body = doc.read_text(encoding="utf8")
            fragments = re.findall(r"```vue\n(.*?)```", body, re.S) if snippet.startswith("<") else [body]
            if not any(snippet in " ".join(fragment.split()) for fragment in fragments):
                errors.append(f"Handler example drift: {doc.relative_to(ROOT)} vs {file}")


def check_pages(cap, errors):
    check_handler_examples(errors)
    for required in ("README.md", "README.zh-CN.md"):
        if not (ROOT / required).is_file():
            errors.append(f"Missing {required}")
    for asset in (DOC / "media").rglob("*"):
        if not asset.is_file():
            continue
        if asset.stat().st_size == 0:
            errors.append(f"Empty documentation asset: {asset.relative_to(ROOT)}")
        elif asset.suffix.lower() == ".json":
            try:
                json.loads(asset.read_bytes())
            except (ValueError, UnicodeError) as error:
                errors.append(f"Invalid documentation JSON: {asset.relative_to(ROOT)}: {error}")
    contracts = cap["elementContracts"]
    counter = (ROOT / "examples/rust-counter/Counter.rv").read_text(encoding="utf8").strip()
    # Resolve local paths relative to each document, skipping code samples.
    docs = [*ROOT.glob("README*.md"), *(ROOT / "examples").glob("README*.md"), *DOC.rglob("*.md")]
    # Include tracked package, example and editor guides without walking build trees.
    tracked = subprocess.check_output(["git", "ls-files", "-z", "*.md"], cwd=ROOT).decode().split("\0")
    # The index can still contain pages deleted or renamed in this working tree.
    docs = sorted(set(docs) | {ROOT / name for name in tracked if name and (ROOT / name).is_file()})
    for name in ("install", "workflow", "components", "graphics", "tooling", "templates", "reload", "state"):
        pair = [DOC / "guide" / f"{name}{suffix}.md" for suffix in ("", ".zh-CN")]
        blocks = [re.findall(r"```.*?```", p.read_text(encoding="utf8"), re.S) for p in pair]
        if blocks[0] != blocks[1]:
            errors.append(f"Translated code drift: {name}")
        text = pair[0].read_text(encoding="utf8")
        if name == "templates":
            for directive in cap["rustView"]["directives"]:
                if f"`{directive}`" not in text:
                    errors.append(f"Missing Rust directive: {directive}")
        if name == "workflow":
            steps = json.loads(re.search(r"```json\n(.*?)```", text, re.S)[1])
            if steps != json.loads((ROOT / "examples/rust-tasks/test.json").read_text())[:6]:
                errors.append("Task walkthrough drift")
        if name in ("components", "graphics"):
            file = ("examples/rust-tasks/Entry.rv" if name == "components" else
                    "apps/cli/tests/fixtures/rust/graphics/App.rv")
            source = (ROOT / file).read_text(encoding="utf8")
            snippet = source.split("<style")[0].strip() if name == "components" else source[source.index("<script"):source.index("</script>")+9]
            if snippet not in text:
                errors.append(f"Source drift: {file}")
    for suffix in ("", ".zh-CN"):
        parser_guide = (REF / f"parser{suffix}.md").read_text(encoding="utf8")
        doctests = (ROOT / "crates/ruvue-parser/README.md").read_text(encoding="utf8")
        if re.findall(r"```rust.*?```", parser_guide, re.S) != re.findall(r"```rust.*?```", doctests, re.S):
            errors.append("Parser guide differs from crate doctests")
    for path in docs:
        text = path.read_text(encoding="utf8")
        if path.parent == ROOT / "examples" and "```vue\n" + counter + "\n```" not in text:
            errors.append(f"Counter example out of sync: {path}")
        if path.parent == ROOT and path.name.startswith("README"):
            targets = re.findall(r"docs/reference/elements(?:\.zh-CN)?\.md#([a-z0-9]+)", text)
            if sorted(targets) != sorted(contracts):
                errors.append(f"Element navigation out of sync: {path}")
        if path.parent == DOC / "guide" and path.name.startswith("templates."):
            for file in ("Rust.rv",):
                example = (ROOT / "examples/counter" / file).read_text(encoding="utf8")
                for section in ("script", "template"):
                    snippet = re.search(fr"<{section}\b.*?</{section}>", example, re.S)
                    if not snippet or snippet[0] not in text:
                        errors.append(f"{file} {section} out of sync: {path}")
        if path.parent == ROOT / "examples" or (path.parent == DOC / "guide" and path.name.startswith("state.")) or (
                path.parent == DOC and path.name.startswith("language.")):
            for lang in ("Rust",):
                if (ROOT / f"examples/languages/{lang}.rv").read_text(encoding="utf8").strip() not in text:
                    errors.append(f"{lang} example out of sync: {path}")
        clean = re.sub(r"```.*?```", "", text, flags=re.S)
        clean = re.sub(r"`[^`\n]*`", "inline", clean)
        links = re.findall(r"\]\(([^)\s]+)\)", clean) + re.findall(r'<img [^>]*src="([^"]+)"', clean)
        for url in links:
            if re.match(r"^[a-z]+:", url):
                continue
            loc, _, anchor = unquote(url).partition("#")
            target = (path.parent / loc).resolve() if loc else path
            if not target.exists():
                errors.append(f"{path.relative_to(ROOT)} -> {url}")
            elif anchor and target.suffix == ".md":
                headings = re.findall(r"^#+ (.+)$",target.read_text(encoding="utf8"),re.M)
                ids = [re.sub(r"[^\w -]", "", h.lower()).strip().replace(" ", "-") for h in headings]
                if anchor not in ids:
                    errors.append(f"{path.relative_to(ROOT)} -> {url} (anchor)")
    print(len(docs), "documents checked")


if __name__ == "__main__":
    import sys
    subprocess.run([sys.executable, "-B", str(ROOT / "tools/api_lite_report.py"), "--check"], check=True)
    errors = []

    def check_index(path, text):
        if not path.exists() or path.read_text(encoding="utf8") != text.strip() + "\n":
            errors.append(f"Stale document index: {path}")

    for suffix in ("", ".zh-CN"):
        document_index(suffix, check_index)
    check_pages(json.loads((REF / "capabilities.json").read_bytes()), errors)
    if errors:
        raise SystemExit("\n".join(errors))
