"""Collect a small, single-package Blood program without editing its source.

Keep whole root files. Add *declarations*, not files, for unbound names
reported by Blood. Every decision is checked by rerunning the real compiler.
This is not a resolver for imports, derivers or platform-specific bindings.
Those must be reported, not guessed. The result always describes the staged
program, not a proof that omitted declarations cannot influence the program.
"""
from dataclasses import asdict, dataclass
import hashlib
import json
from pathlib import PurePosixPath
import re
import subprocess

import bparse


class TargetError(Exception):
    pass


def wire(raw):
    """Compiler evidence must not depend on a parser's handling of duplicate keys."""
    def unique(pairs):
        d = {}
        for key, value in pairs:
            if key in d:
                raise TargetError(f"duplicate JSON field {key!r}")
            d[key] = value
        return d

    def reject(value):
        raise TargetError(f"non-finite JSON value {value!r}")

    return json.loads(raw, object_pairs_hook=unique, parse_constant=reject)


def digest(data):
    return hashlib.sha256(data).hexdigest()


def relative(path):
    if (not isinstance(path, str) or not re.fullmatch(r"[A-Za-z0-9_./-]+", path)
            or any(p in ("", ".", "..", ".git") for p in path.split("/"))):
        raise TargetError(f"invalid relative path: {path!r}")
    return path


@dataclass(frozen=True)
class Target:
    name: str
    revision: str
    package: str
    namespace: str
    roots: tuple
    symbols: tuple
    full_package: bool = False

    @classmethod
    def parse(cls, data):
        if not isinstance(data, dict) or set(data) != {
                "name", "revision", "package", "namespace", "roots"}:
            raise TargetError("expected name, revision, package, namespace, roots")
        roots = data["roots"]
        if not isinstance(roots, list) or not roots or not all(isinstance(p, str) for p in roots):
            raise TargetError("provide one or more .blood roots")
        package = relative(data["package"])
        paths, symbols = [], []
        full_package = roots == ["@package"]
        for root in ([] if full_package else roots):
            p, sep, symbol = root.partition("::")
            if not relative(p).endswith(".blood") or PurePosixPath(p).name == "package.blood":
                raise TargetError(f"invalid root file: {p}")
            path = f"{package}/{p}"
            if sep:
                if symbol.startswith("test:"):
                    title = symbol.removeprefix("test:")
                    if not title.strip() or not title.isprintable():
                        raise TargetError("expected one exact printable test name")
                elif not re.fullmatch(r"[A-Za-z_]\w*(?:\.[A-Za-z_]\w*)*", symbol, re.ASCII):
                    raise TargetError(f"invalid declaration name: {symbol}")
                symbols.append((path, symbol))
            else:
                paths.append(path)
        if len(set(roots)) != len(roots) or any(p in paths for p, _ in symbols):
            raise TargetError("duplicate or overlapping root selections")
        if package.split("/")[0] in ("std", "pkg"):
            raise TargetError("package overlaps the std or package fixtures")
        fields = {"name": r"[a-z][a-z0-9_-]*", "revision": r"[0-9a-f]{40}(?:[0-9a-f]{24})?",
                  "namespace": r"[A-Za-z_]\w*(?:\.[A-Za-z_]\w*)*"}
        for field, pattern in fields.items():
            if not isinstance(data[field], str) or not re.fullmatch(pattern, data[field], re.ASCII):
                raise TargetError(f"invalid {field}")
        return cls(data["name"], data["revision"], package, data["namespace"],
                   tuple(sorted(paths)), tuple(sorted(symbols)), full_package)


def snapshot(repo, revision, directory):
    """Get exact blob bytes. No working-tree overlays, export filters or symlinks."""
    git = ["git", "--no-replace-objects", "-C", str(repo)]
    actual = subprocess.check_output([*git, "rev-parse", "HEAD"], text=True).strip()
    if actual != revision:
        raise TargetError(f"expected {revision}, found {actual} in {repo}")
    paths = ["--", directory + "/"] if directory else []
    tree = subprocess.check_output([*git, "ls-tree", "-rz", revision, *paths])
    files = {}
    with subprocess.Popen([*git, "cat-file", "--batch"], stdin=subprocess.PIPE,
                          stdout=subprocess.PIPE) as reader:
        for record in tree.split(b"\0"):
            if not record:
                continue
            info, raw_path = record.split(b"\t", 1)
            if directory and not raw_path.endswith(b".blood"):
                continue
            path = relative(raw_path.decode())
            mode, kind, oid = info.split()
            if mode not in (b"100644", b"100755") or kind != b"blob":
                raise TargetError(f"not a regular file: {path}")
            reader.stdin.write(oid + b"\n")
            reader.stdin.flush()
            key, blob, size = reader.stdout.readline().split()
            data = reader.stdout.read(int(size))
            if (key != oid or blob != b"blob" or len(data) != int(size)
                    or reader.stdout.read(1) != b"\n"):
                raise TargetError(f"invalid blob: {path}")
            files[path] = data
        reader.stdin.close()
        if reader.wait():
            raise TargetError("git cat-file failed")
    required = f"{directory}/package.blood" if directory else "workspace.blood"
    if required not in files:
        raise TargetError(f"missing manifest: {required}")
    return files


@dataclass(frozen=True, order=True)
class Decl:
    path: str
    start: int
    end: int
    kind: str
    name: str
    namespace: str


def matches(d, symbol, namespace):
    """Respect package boundaries; only a canonical name can cross subnamespaces."""
    if d.kind == "test":
        return False
    if symbol == d.name and d.namespace == namespace:
        return True
    prefix = namespace + "."
    if not symbol.startswith(prefix):
        return False
    if d.namespace and d.namespace != namespace and not d.namespace.startswith(prefix):
        return False
    if d.name.startswith(prefix) or not d.namespace:
        return d.name == symbol
    return d.namespace + "." + d.name == symbol


def declarations(path, source, *, tests=False):
    """Strict declaration index. Test roots require a full parse, not signatures."""
    items, tokens = bparse.parse_src(source.decode(), sig=not tests, strict=True)
    spans = []
    decls = []
    i = 0
    for item in items:
        while i < item.t0:
            if tokens[i].v == "namespace":
                start = tokens[i].start
                i += 1
                while tokens[i+1].v == ".":
                    i += 2
                if tokens[i+1].v == ";":
                    i += 1
                spans.append((start, tokens[i].end))
            i += 1
        i = item.t1
        if (item.k in ("fn", "const", "struct", "enum", "trait", "alias", "service", "layer")
                or (tests and item.k == "test")):
            name = item.tr[1] if item.k == "trait" else item.name
            decls.append(Decl(path, item.start, item.end, item.k, name, item.ns))
    return spans, decls


def mask(source, spans):
    """Preserve newlines and byte coordinates, including across UTF-8 text."""
    buf = bytearray(re.sub(rb"[^\r\n]", b" ", source))
    for start, end in spans:
        if not 0 <= start < end <= len(source):
            raise TargetError(f"invalid source span {start}:{end}")
        buf[start:end] = source[start:end]
    return bytes(buf)


# Not a grep over diagnostic prose or source snippets. Unknown diagnostics
# cannot authorize adding a definition. Only trust a final successful check.
UNBOUND = re.compile(
    r"^\[load\] rejected unbound_name: ([A-Za-z_]\w*(?:\.[A-Za-z_]\w*)*) "
    r"(?:is not bound; did you mean [^?\n]+\? )?\(([^()\n]+)\) at \2:(\d+):(\d+)$", re.ASCII)


# Missing associated constructors call a second compiler path. A diagnostic
# may name a trait method too; only accept a matching syntactic static call
# at the exact original source position, never infer a trait implementation.
ASSOCIATED = re.compile(
    r"^\[check\] rejected trait_impl: no trait impl providing `([A-Za-z_]\w*)` "
    r"for `([A-Za-z_]\w*(?:\.[A-Za-z_]\w*)+)` \(.+\) at ([^():\n]+):"
    r"([1-9]\d*):([1-9]\d*) \(expr (\d+)\)$", re.ASCII)


def dotted_calls(data):
    """Index direct callee spellings by one-based byte line/column."""
    import b2r
    from bisect import bisect_right
    items, _ = bparse.parse_src(data.decode(), strict=True)
    starts = [0, *(i + 1 for i, b in enumerate(data) if b == 10)]
    calls = {}
    for node in b2r.walk(items):
        if node.k != "call" or node.f.k != "dot":
            continue
        spelling = b2r.dotted(node.f)
        if spelling:
            line = bisect_right(starts, node.f.start)
            pos = (line, 1 + node.f.start - starts[line - 1])
            calls.setdefault(pos, set()).add(spelling)
    return calls


class Closure:
    def __init__(self, target, files):
        self.target = target
        self.files = {p: b for p, b in files.items() if not p.endswith("/package.blood")}
        self.package_manifest = None
        if target.full_package:
            manifests = files.keys() - self.files.keys()
            manifest = target.package + "/package.blood"
            if not self.files or manifests != {manifest}:
                raise TargetError("expected one nonempty package, no nested packages")
            self.package_manifest = files[manifest]
        self.roots = set(self.files if target.full_package else target.roots)
        missing = (self.roots | {p for p, _ in target.symbols}) - self.files.keys()
        if missing:
            raise TargetError(f"missing root files: {sorted(missing)}")
        self.selected = set()
        self.index = {}
        self.history = []
        self.cache = {}
        self.test_files = {p for p, s in target.symbols if s.startswith("test:")}
        self.test_helpers = bool(self.test_files) or any(p.endswith("_tests.blood") for p in self.roots)
        for path, name in target.symbols:
            if path not in self.index:
                self.index[path] = declarations(path, self.files[path], tests=path in self.test_files)
            is_test = name.startswith("test:")
            if is_test:
                options = [d for d in self.index[path][1] if d.kind == "test"
                           and d.name == name.removeprefix("test:") and d.namespace == target.namespace]
            else:
                options = [d for d in self.index[path][1] if matches(d, name, target.namespace)]
            if len(options) != 1:
                raise TargetError(f"expected one declaration for {path}::{name}")
            if options[0] in self.selected:
                raise TargetError(f"duplicate root declaration for {path}::{name}")
            self.selected.add(options[0])
        self.entries = set(self.selected)

    def test_selection(self):
        """Describe positive selectors and every unselected test in those files."""
        result = {}
        for path in sorted(self.test_files):
            tests = [d for d in self.index[path][1] if d.kind == "test"]
            result[path] = {"original_sha256": digest(self.files[path]), "whole_file": False,
                            "selected": [asdict(d) for d in tests if d in self.entries],
                            "unselected": [asdict(d) for d in tests if d not in self.entries]}
        return result

    def verify_test_selection(self):
        """Re-parse the checked masks: namespace, name and both byte offsets must match."""
        if not self.test_files:
            return
        staged = self.sources()
        for path in sorted(self.test_files):
            _, items = declarations(path, staged[path], tests=True)
            actual = [d for d in items if d.kind == "test"]
            expected = [d for d in self.entries if d.path == path and d.kind == "test"]
            if not expected or sorted(actual) != sorted(expected):
                raise TargetError(f"staged tests do not match the explicit selection in {path}")

    def sources(self):
        result = {p: self.files[p] for p in sorted(self.roots)}
        for path in sorted({d.path for d in self.selected}):
            namespaces, _ = self.index[path]
            spans = [(d.start, d.end) for d in self.selected if d.path == path]
            result[path] = mask(self.files[path], [*namespaces, *spans])
        return result

    def manifest(self):
        return {path: {"root": path in self.roots, "original_sha256": digest(self.files[path]),
                       "staged_sha256": digest(data), "bytes": len(data),
                       "declarations": [asdict(d) for d in sorted(self.selected) if d.path == path]}
                for path, data in self.sources().items()}

    def lookup(self, symbol):
        if symbol not in self.cache:
            choices, failures = self.candidates(symbol)
            if not choices and "." in symbol:
                # "Enum.Variant" requires the enum declaration, not a free
                # function named "Variant". The checker validates the result.
                owner = symbol.rsplit(".", 1)[0]
                extra, errs = self.candidates(owner)
                choices = [d for d in extra if d.kind in ("enum", "struct", "service", "alias")]
                failures = sorted(set(failures + errs))
            self.cache[symbol] = choices, failures
        return self.cache[symbol]

    def candidates(self, symbol):
        choices = []
        failures = []
        # Only a prefilter. A hit, even in a comment, is never a declaration.
        needle = symbol.rsplit(".", 1)[-1].encode()
        for path, data in self.files.items():
            if (path in self.roots or needle not in data
                    or (path.endswith("_tests.blood") and not self.test_helpers)):
                continue
            if path not in self.index:
                try:
                    self.index[path] = declarations(path, data)
                except (bparse.SyntaxErr, UnicodeError) as err:
                    self.index[path] = str(err)
            entry = self.index[path]
            if isinstance(entry, str):
                failures.append(f"{path}: {entry}")
                continue
            choices.extend(d for d in entry[1] if matches(d, symbol, self.target.namespace))
        return sorted(choices), failures

    def include_requested(self, diagnostics):
        live = self.sources()
        sites = {}
        calls = {}
        other = []
        for text in diagnostics:
            first = text.partition("\n")[0]
            match = UNBOUND.fullmatch(first)
            if match and match[2] in live:
                symbol, path, line, column = match.groups()
                sites.setdefault(symbol, []).append(
                    {"file": path, "line": int(line), "column": int(column)})
                continue
            method = ASSOCIATED.fullmatch(first)
            prefix = self.target.namespace + "."
            if not method or not method[2].startswith(prefix) or method[3] not in live:
                other.append(first)
                continue
            name, owner, path, line, column, expr = method.groups()
            if path not in calls:
                calls[path] = dotted_calls(live[path])
            pos = int(line), int(column)
            symbol = owner + "." + name
            spellings = calls[path].get(pos, set())
            if len(spellings) != 1 or not spellings <= {symbol, symbol.removeprefix(prefix)}:
                other.append(first)
                continue
            sites.setdefault(symbol, []).append(
                {"file": path, "line": pos[0], "column": pos[1],
                 "associated_call": next(iter(spellings)), "expr": int(expr)})
        added = []
        unresolved = []
        for symbol, uses in sorted(sites.items()):
            choices, failures = self.lookup(symbol)
            if any("associated_call" in site for site in uses):
                # Do not use lookup's Enum.Variant fallback for methods.
                choices = [d for d in choices if d.kind == "fn" and matches(d, symbol, self.target.namespace)]
            edge = {"symbol": symbol, "uses": uses}
            if failures or len(choices) != 1 or choices[0] in self.selected:
                unresolved.append({**edge, "candidates": [asdict(d) for d in choices],
                                   "parse_errors": failures})
                continue
            self.selected.add(choices[0])
            added.append({**edge, "definition": asdict(choices[0])})
        self.history.append({"added": added, "unresolved": unresolved, "other": other})
        return bool(added)

    def stage(self, root):
        for path, data in self.sources().items():
            dest = root / path
            dest.parent.mkdir(parents=True, exist_ok=True)
            dest.write_bytes(data)
