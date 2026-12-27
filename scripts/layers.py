#!/usr/bin/env python3
"""The layers gate: no module may use one of a layer its own may not use.

scripts/layers.txt says which layers there are, what each may use, which
layer each module belongs to, and the links still to be cleared. Decision
0133 says why. Both check scripts run this one file; it reads the source
and builds nothing.

    python scripts/layers.py          the gate
    python scripts/layers.py --tests  also each link the tests make across layers

A link is a path in the code that starts at `crate`, `self`, `super`,
`$crate`, one of the workspace's crates or a module's own child, alone or in
a grouped `use`. Comments, doc comments among them, and strings hold none.
What is only built for tests (`#[cfg(test)]`, `#[test]` and a crate's
`tests/`) is counted apart and never fails the gate.
"""

import os
import re
import sys

ROOT = os.path.join(os.path.dirname(os.path.abspath(__file__)), "..")
RULES = os.path.join(ROOT, "scripts", "layers.txt")

# What holds no code: comments, strings and characters. A block comment is
# read by hand, as they nest.
NO_CODE = re.compile(
    r"""//[^\n]*|(?P<block>/\*)
      | \b[bc]?r(?P<hashes>\#*)"[\s\S]*?"(?P=hashes)
      | "(?:[^"\\]|\\[\s\S])*"
      | '(?:\\(?:u\{[^}]*\}|x..|.)|[^\\'\n])'""",
    re.VERBOSE,
)
BLOCK = re.compile(r"/\*|\*/")
BRACKET = re.compile(r"[()\[\]{}]")
ENDS = re.compile(r"[()\[\]{};,=]|\buse\b")
ATTRIBUTE = re.compile(r"#(!?)\[")
ITEM = re.compile(
    r"\s*(?:pub|fn|struct|enum|union|impl|trait|mod|use|const|static|type|unsafe|async|extern|macro_rules)\b"
)
MOD = re.compile(r"\bmod\s+(\w+)\s*([;{])")
USE = re.compile(r"\buse\s+([^;]+);")
PATH = re.compile(r"(?<![\w:$])\$?[A-Za-z_]\w*(?:\s*::\s*\w+)+")
WORD = re.compile(r"\w+|::|[{},*]")


def code_of(source):
    """The source with its comments and strings blanked, line for line."""
    out, at = [], 0
    while found := NO_CODE.search(source, at):
        end = found.end()
        if found["block"]:
            depth = 1
            while depth:
                near = BLOCK.search(source, end)
                if not near:
                    end = len(source)
                    break
                depth += 1 if near.group() == "/*" else -1
                end = near.end()
        out.append(source[at : found.start()])
        out.append(" " + "\n" * source.count("\n", found.start(), end))
        at = end
    out.append(source[at:])
    return "".join(out).replace("r#", "")


def closing(code, at):
    """Just past the bracket that closes the one at `at`."""
    depth = 0
    for mark in BRACKET.finditer(code, at):
        depth += 1 if mark.group() in "([{" else -1
        if depth == 0:
            return mark.end()
    return len(code)


def item_end(code, at):
    """Just past the item, field or statement that starts at `at`."""
    while more := re.compile(r"\s*#\[").match(code, at):
        at = closing(code, more.end() - 1)
    item = ITEM.match(code, at)
    to_semicolon = False
    while mark := ENDS.search(code, at):
        what, at = mark.group(), mark.end()
        if what in ")]}":
            return mark.start()
        if what in "([{":
            at = closing(code, mark.start())
            if what == "{" and not to_semicolon:
                return at
        elif what == ";" or (what == "," and not item):
            return at
        elif what in ("use", "="):
            to_semicolon = True
    return len(code)


def test_spans(code):
    """Where the code is only built for tests."""
    spans, done = [], 0
    for mark in ATTRIBUTE.finditer(code):
        if mark.start() < done:
            continue
        end = closing(code, mark.end() - 1)
        words = set(re.findall(r"\w+", code[mark.end() : end]))
        if "test" in words and not words & {"not", "cfg_attr"}:
            done = len(code) if mark[1] else item_end(code, end)
            spans.append((mark.start(), done))
    return spans


class File:
    """One source file: its code, and which module and which build each place
    in it belongs to."""

    def __init__(self, file, path, test):
        with open(file, encoding="utf-8") as f:
            self.code = code_of(f.read())
        self.name = os.path.relpath(file, ROOT).replace(os.sep, "/")
        self.tests = [(0, len(self.code))] if test else test_spans(self.code)
        # Each module here with its span, an inner one after the one round it.
        self.spans = [(0, len(self.code), path)]
        self.children = {path: set()}
        self.elsewhere = []
        for mod in MOD.finditer(self.code):
            above = self.module(mod.start())
            under = above + (mod[1],)
            self.children[above].add(mod[1])
            if mod[2] == "{":
                self.spans.append((mod.end(), closing(self.code, mod.end() - 1), under))
                self.children[under] = set()
            else:
                self.elsewhere.append((under, self.test(mod.start())))

    def module(self, at):
        return next(m for a, b, m in reversed(self.spans) if a <= at < b)

    def test(self, at):
        return any(a <= at < b for a, b in self.tests)

    def line(self, at):
        return self.code.count("\n", 0, at) + 1


def files_of(root, path):
    """Every file of a crate, found by following its `mod` lines from `root`."""
    source, found, todo = os.path.dirname(root), [], [(root, path, False)]
    while todo:
        file = File(*todo.pop())
        found.append(file)
        for under, test in file.elsewhere:
            flat = os.path.join(source, *under[1:]) + ".rs"
            nested = os.path.join(source, *under[1:], "mod.rs")
            todo.append((flat if os.path.exists(flat) else nested, under, test))
    return found


def leaves(words, i, prefix):
    """The paths of the `use` tree that starts at `i`, and where it ends."""
    if i < len(words) and words[i] == "{":
        out, i = [], i + 1
        while i < len(words) and words[i] != "}":
            more, i = leaves(words, i, prefix)
            out += more
            # `as` and the new name, and the comma.
            while i < len(words) and words[i] not in (",", "}"):
                i += 1
            if i < len(words) and words[i] == ",":
                i += 1
        return out, i + 1
    if i >= len(words):
        return [prefix], i
    prefix += (words[i],)
    if i + 1 < len(words) and words[i + 1] == "::":
        return leaves(words, i + 2, prefix)
    return [prefix], i + 1


def links(file, crates):
    """Each path the file's code names, whole, with the module that names it
    and where."""

    def whole(written, module):
        """The path from its crate down, or none where it starts at a name
        that is no module: something brought in by a `use` read already."""
        first = written[0]
        if first in ("crate", "$crate"):
            return module[:1] + written[1:]
        if first == "self":
            return module + written[1:]
        if first == "super":
            up = module
            while written and written[0] == "super":
                up, written = up[:-1], written[1:]
            return up + written
        if first in crates:
            return written
        return module + written if first in file.children[module] else None

    named, uses = [], []
    for use in USE.finditer(file.code):
        words = WORD.findall(use[1])
        if words and words[0] == "::":
            words = words[1:]
        uses.append(use.span())
        named += [(path, use.start(1)) for path in leaves(words, 0, ())[0]]
    for path in PATH.finditer(file.code):
        while uses and uses[0][1] <= path.start():
            uses.pop(0)
        if not (uses and uses[0][0] <= path.start()):
            named.append((tuple(re.findall(r"\$?\w+", path.group())), path.start()))
    for written, at in named:
        module = file.module(at)
        path = whole(written, module)
        if path:
            # `a::{self}` is `a`.
            yield module, path[:1] + tuple(w for w in path[1:] if w != "self"), at


def rules():
    uses, layer_of, allowed = {}, {}, {}
    with open(RULES, encoding="utf-8") as f:
        for n, text in enumerate(f, 1):
            words = text.split("#")[0].split()
            if not words:
                continue
            if words[0] == "layer" and len(words) >= 2:
                uses[words[1]] = set(words[2:])
            elif words[0] == "module" and len(words) == 3:
                layer_of[tuple(words[1].split("::"))] = words[2]
            elif words[0] == "allow" and len(words) == 3:
                allowed[(words[1], words[2])] = n
            else:
                sys.exit(f"scripts/layers.txt:{n}: not a layer, module or allow line")
    for name, may in uses.items():
        for other in may - uses.keys():
            sys.exit(f"scripts/layers.txt: {name} uses {other}, which is no layer")
        for other in may:
            if name in uses[other]:
                sys.exit(f"scripts/layers.txt: {name} and {other} use each other")
    for path, name in layer_of.items():
        if name not in uses:
            sys.exit(f"scripts/layers.txt: {'::'.join(path)} is in {name}, which is no layer")
    return uses, layer_of, allowed


def main():
    uses, layer_of, allowed = rules()
    crates = {}
    for folder in sorted(os.listdir(os.path.join(ROOT, "crates"))):
        src = os.path.join(ROOT, "crates", folder, "src")
        for name in ("lib.rs", "main.rs"):
            if os.path.exists(os.path.join(src, name)):
                crates[folder.replace("-", "_")] = os.path.join(src, name)
                break

    def layer(path):
        for n in range(len(path), 0, -1):
            if path[:n] in layer_of:
                return layer_of[path[:n]]
        return None

    wrong, homeless, crossed = {}, set(), {}

    def check(file):
        for module, path, at in links(file, crates):
            mine, theirs, test = layer(module), layer(path), file.test(at)
            # A crate's own root only declares its modules.
            root = mine is None and len(module) == 1
            if not test and not root:
                # A whole crate named alone is no better: `use a_crate as a;`
                # would hide what is used of it.
                for name, of in ((module, mine), (path, theirs)):
                    if of is None:
                        homeless.add("::".join(name[:2]))
            if mine is None or theirs is None or theirs == mine or theirs in uses[mine]:
                continue
            key = ("::".join(module), "::".join(path))
            where = f"{file.name}:{file.line(at)}"
            (crossed if test else wrong).setdefault(key, (where, mine, theirs))

    for crate, root in crates.items():
        for file in files_of(root, (crate,)):
            check(file)
        tests = os.path.join(os.path.dirname(root), "..", "tests")
        for name in sorted(os.listdir(tests)) if os.path.isdir(tests) else ():
            if name.endswith(".rs"):
                check(File(os.path.join(tests, name), (crate, "tests/" + name), True))

    bad = 0
    for name in sorted(homeless):
        print(f"  {name} is in no layer: give it one in scripts/layers.txt")
        bad += 1
    for key, (where, mine, theirs) in sorted(wrong.items()):
        if key not in allowed:
            print(f"  {where}: {key[0]} uses {key[1]}, and {mine} may not use {theirs}")
            bad += 1
    for key, n in sorted(allowed.items(), key=lambda a: a[1]):
        if key not in wrong:
            print(f"  scripts/layers.txt:{n}: {key[0]} no longer uses {key[1]}: delete the line")
            bad += 1
    if "--tests" in sys.argv[1:]:
        for key, (where, mine, theirs) in sorted(crossed.items()):
            print(f"  test  {where}: {key[0]} uses {key[1]} ({mine} to {theirs})")
    print(
        f"  {len(wrong)} link(s) against the layers, {len(allowed)} allowed for now; "
        f"{len(crossed)} in tests, which are not held to them"
    )
    if bad:
        print(f"{bad} thing(s) to put right in the layers (docs/decisions/0133)", file=sys.stderr)
        sys.exit(1)


main()
