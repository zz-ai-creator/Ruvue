"""Make implicit flex containers explicit in a copy of a pre-block Ruvue project.

Run on Ruvue sources only. Preview changes by default, then pass --write.
Only simple top-level static class rules are candidates for inline edits.
A leading scoped class preserves the cascade for conditional layout rules.
"""
import argparse
import os
from pathlib import Path
import re


TAG = re.compile(r"""<!--.*?-->|<([\w.-]+)(?:[^<>"']|"[^"]*"|'[^']*')*>""", re.S)
ATTRIBUTE = re.compile(r"""\s([:@\w.-]+)\s*=\s*(?:"([^"]*)"|'([^']*)')""")
STYLE = re.compile(r"<style\s+scoped\s*>")
# Mask strings and comments without shifting offsets before inspecting simple rules.
MASK = re.compile(r'''/\*.*?\*/|"(?:\\.|[^"\\])*"|'(?:\\.|[^'\\])*' ''', re.S | re.X)
RULE = re.compile(r"\s*\.([\w-]+)\s*\{([^{}]*)\}")
DISPLAY = re.compile(r"(?:^|;)\s*display\s*:", re.I)


def simple_rules(css):
    """Yield only unconditional class selectors, never media rules or pseudos."""
    masked = MASK.sub(lambda m: " " * len(m[0]), css)
    depth = start = 0
    for brace in re.finditer("[{}]", masked):
        depth += 1 if brace[0] == "{" else -1
        if depth == 0:
            rule = RULE.fullmatch(masked, start, brace.end())
            if rule:
                yield rule
            start = brace.end()


def migrate(source):
    # Nested slot templates share the outer template's scope.
    template = re.search(r"<template\s*>", source)
    end = source.rfind("</template>")
    if not template or end < template.end():
        return source
    nodes, shared = [], set()
    for tag in TAG.finditer(source, template.end(), end):
        if not tag[1]:
            continue
        attrs = list(ATTRIBUTE.finditer(tag[0]))
        attr = next((a for a in attrs if a[1] == "class"), None)
        names = (attr[2] or attr[3] or "").split() if attr else []
        if tag[1] == "div":
            nodes.append((tag, attr, names))
        else:
            shared.update(names)
            for a in attrs:
                if a[1] in (":class", "v-bind:class"):
                    shared.update(re.findall(r"[\w-]+", a[0]))
    if not nodes:
        return source
    styles = list(re.finditer(r"<style\b[^>]*>", source[end:]))
    if len(styles) > 1 or styles and not STYLE.fullmatch(styles[0][0]):
        raise ValueError("Expected a single scoped Ruvue stylesheet")
    start = end + styles[0].end() if styles else len(source)
    css = source[start:source.rfind("</style>")] if styles else ""
    base = {}
    explicit = set()
    for rule in simple_rules(css):
        if DISPLAY.search(rule[2]):
            explicit.add(rule[1])
        elif rule[1] not in shared and not re.search(r"\bdisplay\s*:", css[:rule.start()]):
            base.setdefault(rule[1], rule.start(2))

    newline = "\r\n" if "\r\n" in source else "\n"
    name = "flexLayout"
    while name in source:
        name += "Base"
    edits = {}
    fallback = False
    for tag, attr, names in nodes:
        if explicit.intersection(names):
            continue
        offset = next((base[n] for n in names if n in base), None)
        if offset is not None:
            indent = re.match(r"\r?\n[ \t]*", css[offset:])
            edits[start + offset] = (indent[0] if indent else " ") + "display: flex;"
        else:
            fallback = True
            if attr:
                edits[tag.start() + attr.end() - 1] = " " + name
            else:
                edits[tag.end(1)] = f' class="{name}"'
    if fallback:
        rule = f".{name} {{ display: flex; }}"
        if styles:
            edits[start] = newline + rule + ("" if css.startswith(newline) else newline)
        else:
            edits[start] = newline + "<style scoped>" + newline + rule + newline + "</style>" + newline
    for index in sorted(edits, reverse=True):
        source = source[:index] + edits[index] + source[index:]
    return source


def files(path):
    if path.is_file():
        yield path
        return
    for folder, dirs, names in os.walk(path):
        dirs[:] = [d for d in dirs if d not in {"target", "node_modules", "vendor", "dist"}
                   and not d.startswith(".")]
        for name in names:
            if name.endswith((".rv", ".vue", ".ruvue")):
                yield Path(folder) / name


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("paths", type=Path, nargs="+")
    parser.add_argument("--write", action="store_true")
    args = parser.parse_args()
    changes = {}
    for root in args.paths:
        if not root.exists():
            parser.error(f"Missing path: {root}")
        for path in files(root):
            if path.is_symlink() or path.suffix not in (".rv", ".vue", ".ruvue"):
                continue
            before = path.read_bytes().decode("utf-8")
            try:
                after = migrate(before)
            except ValueError as error:
                parser.error(f"{path}: {error}")
            if after != before:
                changes[path] = after
    for path, after in changes.items():
        print(path)
        if args.write:
            path.write_bytes(after.encode("utf-8"))
    print(f"{len(changes)} files {'updated' if args.write else 'would change'}")


if __name__ == "__main__":
    main()
