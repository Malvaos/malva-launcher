#!/usr/bin/env python3
"""Checks that a Slint interface still offers what the Rust code compiled against.

    tools/check_api.py ORIGINAL.slint [ENTRY.slint] [--src DIR] [--list]

ORIGINAL.slint is the interface the Rust code was written for (one file); ENTRY.slint (default
ui/launcher.slint) is the new one, which may be spread over many files under its folder. For every
exported struct, global, enum and component of the original it checks that the new entry exports the
same name and that every field, property, callback and public function is still there with the same
direction and the same type, since `slint::include_modules!()` turns exactly those into the Rust API
(`set_x`, `get_x`, `on_x`, `invoke_x`, the struct fields). Members that were added are listed, not
refused. With --src DIR (the Rust code) a member that is gone but that no Rust file calls is reported as a
note, not as a problem: what the Rust code does not use cannot stop it compiling. Exit status is the
number of problems.

It reads Slint with a small tokenizer, not the real compiler: `slint-viewer --check` (also run by
tools/selftest.sh) is what proves the files compile.
"""
import pathlib
import re
import sys

sys.dont_write_bytecode = True


def strip(text):
    """The code without comments, with the inside of every string blanked (so braces in strings do not count)."""
    out, i, n = [], 0, len(text)
    while i < n:
        if text.startswith("//", i):
            j = text.find("\n", i)
            i = n if j < 0 else j
        elif text.startswith("/*", i):
            j = text.find("*/", i + 2)
            i = n if j < 0 else j + 2
        elif text[i] == '"':
            j, depth = i + 1, 0
            while j < n:
                if text[j] == "\\":
                    if j + 1 < n and text[j + 1] == "{":
                        depth += 1
                    j += 2
                    continue
                if depth and text[j] == "}":
                    depth -= 1
                elif text[j] == '"' and not depth:
                    break
                j += 1
            out.append('""')
            i = j + 1
        else:
            out.append(text[i])
            i += 1
    return "".join(out)


def match_brace(text, i):
    """Index just after the brace that closes the one at text[i]."""
    depth = 0
    for j in range(i, len(text)):
        if text[j] == "{":
            depth += 1
        elif text[j] == "}":
            depth -= 1
            if depth == 0:
                return j + 1
    raise ValueError("unbalanced braces")


def statements(body):
    """Splits a body into (header, inner) pairs: `x := Foo { ... }` gives ("x := Foo", "..."), a
    declaration ending in ; gives (declaration, None)."""
    out, i, buf = [], 0, ""
    while i < len(body):
        c = body[i]
        if c == ";":
            out.append((buf.strip(), None))
            buf, i = "", i + 1
        elif c == "{":
            end = match_brace(body, i)
            if re.match(r"^(in-out|in|out|private)?\s*property\b", buf.strip()) and ":" in buf:
                buf += body[i:end]  # a struct literal as a default value
                i = end
                continue
            out.append((buf.strip(), body[i + 1:end - 1]))
            buf, i = "", end
        else:
            buf += c
            i += 1
    return out


def split_top(text, sep=","):
    parts, depth, cur = [], 0, ""
    for c in text:
        if c in "[(<{":
            depth += 1
        elif c in "])>}":
            depth -= 1
        if c == sep and depth == 0:
            parts.append(cur)
            cur = ""
        else:
            cur += c
    if cur.strip():
        parts.append(cur)
    return [p.strip() for p in parts if p.strip()]


PROP = re.compile(r"^(?:(in-out|in|out|private)\s+)?property\s*<(.+?)>\s*([a-z][a-z0-9-]*)\s*(.*)$", re.S)
CALLBACK = re.compile(r"^callback\s+([a-z][a-z0-9-]*)\s*(\([^)]*\))?\s*(->\s*[^<]+?)?\s*(<=>\s*(.+))?$", re.S)
FUNCTION = re.compile(r"^((?:public|pure|protected)\s+)*function\s+([a-z][a-z0-9-]*)\s*\(([^)]*)\)\s*(->\s*(.+))?$", re.S)
ELEMENT = re.compile(r"^([a-z][a-z0-9-]*)\s*:=\s*([A-Za-z][A-Za-z0-9_]*)$")
DECL = re.compile(r"(^|\n)\s*(export\s+)?(component|global|struct|enum)\s+([A-Za-z][A-Za-z0-9_]*)\s*(?:inherits\s+([A-Za-z][A-Za-z0-9_.]*))?\s*\{")


def norm(t):
    return re.sub(r"\s+", "", t)


def parse(path):
    """{name: item} of the declarations of one file, plus its re-exports and imports."""
    text = strip(pathlib.Path(path).read_text())
    items, pos = {}, 0
    while True:
        m = DECL.search(text, pos)
        if not m:
            break
        brace = m.end() - 1
        end = match_brace(text, brace)
        body = text[brace + 1:end - 1]
        kind, name, base = m.group(3), m.group(4), m.group(5)
        item = {"kind": kind, "name": name, "base": base, "exported": bool(m.group(2)), "members": {}, "ids": {}, "fields": {}}
        if kind == "struct":
            for f in split_top(body):
                fm = re.match(r"^([a-z][a-z0-9-]*)\s*:\s*(.+)$", f, re.S)
                if fm:
                    item["fields"][fm.group(1)] = norm(fm.group(2))
        elif kind == "enum":
            item["fields"] = {v: "" for v in split_top(body)}
        else:
            for header, inner in statements(body):
                if m2 := PROP.match(header):
                    d = m2.group(1) or "private"
                    alias = m2.group(4).strip().startswith("<=>")
                    item["members"][m2.group(3)] = {"kind": "property", "dir": d, "type": norm(m2.group(2)), "alias": alias}
                elif m2 := CALLBACK.match(header):
                    item["members"][m2.group(1)] = {"kind": "callback", "sig": norm(m2.group(2) or "()") + norm(m2.group(3) or ""),
                                                    "alias": (m2.group(5) or "").strip() or None, "explicit": m2.group(2) is not None}
                elif m2 := FUNCTION.match(header):
                    if "public" in header.split("function")[0]:
                        item["members"][m2.group(2)] = {"kind": "function", "sig": norm(m2.group(3)) + norm(m2.group(4) or "")}
                elif m2 := ELEMENT.match(header):
                    item["ids"][m2.group(1)] = m2.group(2)
        items[name] = item
        pos = end
    reexports = []  # (name, alias, file)
    for m in re.finditer(r"export\s*\{([^}]*)\}\s*(?:from\s*\"([^\"]*)\")?\s*;", text):
        for part in split_top(m.group(1)):
            a = re.match(r"^(\w+)(?:\s+as\s+(\w+))?$", part)
            if a:
                reexports.append((a.group(1), a.group(2) or a.group(1), m.group(2)))
    # `from` paths were blanked by strip(); read them again from the raw text
    raw = pathlib.Path(path).read_text()
    froms = re.findall(r"export\s*\{[^}]*\}\s*from\s*\"([^\"]*)\"\s*;", raw)
    k = 0
    fixed = []
    for name, alias, f in reexports:
        fixed.append((name, alias, None))
    # pair each statement with its path in order
    idx = 0
    for m in re.finditer(r"export\s*\{([^}]*)\}\s*(from\s*\"\"\s*)?;", text):
        has_from = bool(m.group(2))
        path_ = froms[idx] if has_from else None
        idx += 1 if has_from else 0
        for part in split_top(m.group(1)):
            a = re.match(r"^(\w+)(?:\s+as\s+(\w+))?$", part)
            if a:
                fixed[k] = (a.group(1), a.group(2) or a.group(1), path_)
                k += 1
    return items, fixed


def surface(entry, root_dir):
    """{exported name: item} of an entry file, following `export { X } from "file"`."""
    entry = pathlib.Path(entry)
    cache = {}

    def load(p):
        p = pathlib.Path(p).resolve()
        if p not in cache:
            cache[p] = parse(p)
        return cache[p]

    def resolve_in(p, name, seen=()):
        items, res = load(p)
        if name in items:
            return items[name], p
        for orig, alias, f in res:
            if alias == name and f and not f.startswith("@"):
                return resolve_in((pathlib.Path(p).parent / f), orig, seen + (str(p),))
        return None, None

    items, res = load(entry)
    out = {n: (i, entry.resolve()) for n, i in items.items() if i["exported"]}
    for orig, alias, f in res:
        if f and not f.startswith("@"):
            item, where = resolve_in(entry.parent / f, orig)
            if item:
                out[alias] = (item, where)
    return out, load


def member_view(item, where, load, all_loaded):
    """Members of a component with callback aliases resolved to the signature they forward to."""
    view = {}
    for name, m in item["members"].items():
        m = dict(m)
        if m["kind"] == "callback" and m.get("alias") and not m.get("explicit"):
            target = m["alias"].split(".")
            if len(target) == 2 and target[0] in item["ids"]:
                comp = item["ids"][target[0]]
                found = find_item(comp, where, load)
                if found and target[1] in found["members"]:
                    m["sig"] = found["members"][target[1]]["sig"]
        view[name] = m
    return view


def find_item(name, from_file, load):
    """A component by name: in the file, or in a file it imports from."""
    items, _ = load(from_file)
    if name in items:
        return items[name]
    raw = pathlib.Path(from_file).read_text()
    for m in re.finditer(r"import\s*\{([^}]*)\}\s*from\s*\"([^\"]*)\"", raw):
        names = [re.match(r"^(\w+)", p).group(1) for p in split_top(m.group(1))]
        if name in names and not m.group(2).startswith("@"):
            return find_item(name, (pathlib.Path(from_file).parent / m.group(2)).resolve(), load)
    return None


def rust_names(name, m):
    r = name.replace("-", "_")
    if m["kind"] == "property":
        return {"in": [f"set_{r}", f"get_{r}"], "in-out": [f"set_{r}", f"get_{r}"], "out": [f"get_{r}"]}.get(m["dir"], [])
    if m["kind"] == "callback":
        return [f"on_{r}", f"invoke_{r}"]
    return [f"invoke_{r}"]


def rust_code(src):
    """The Rust source without its comments, or None when no --src was given."""
    if not src:
        return None
    text = ""
    for f in sorted(pathlib.Path(src).rglob("*.rs")):
        t = f.read_text()
        t = re.sub(r"/\*.*?\*/", "", t, flags=re.S)
        text += re.sub(r"//[^\n]*", "", t) + "\n"
    return text


def used_by_rust(code, names):
    return code is None or any(re.search(r"\b" + re.escape(n) + r"\b", code) for n in names)


def main():
    argv = sys.argv[1:]
    src = None
    if "--src" in argv:
        i = argv.index("--src")
        src = argv[i + 1]
        del argv[i:i + 2]
    code = rust_code(src)
    args = [a for a in argv if not a.startswith("--")]
    show = "--list" in argv
    if not args:
        raise SystemExit(__doc__)
    original = pathlib.Path(args[0])
    new_entry = pathlib.Path(args[1] if len(args) > 1 else "ui/launcher.slint")
    old_surface, old_load = surface(original, original.parent)
    new_surface, new_load = surface(new_entry, new_entry.parent)
    problems, added, notes = [], [], []
    for name, (old, old_where) in sorted(old_surface.items()):
        if name not in new_surface:
            problems.append(f"{name}: no longer exported")
            continue
        new, new_where = new_surface[name]
        if old["kind"] != new["kind"]:
            problems.append(f"{name}: was a {old['kind']}, is a {new['kind']}")
            continue
        if old["kind"] in ("struct", "enum"):
            for f, t in old["fields"].items():
                if f not in new["fields"]:
                    problems.append(f"{name}.{f}: missing")
                elif new["fields"][f] != t:
                    problems.append(f"{name}.{f}: type {t} is now {new['fields'][f]}")
            for f in new["fields"]:
                if f not in old["fields"]:
                    problems.append(f"{name}.{f}: a new field (Rust builds this struct by hand, so it would stop compiling)")
            if show:
                print(f"  {old['kind']} {name}: {', '.join(old['fields'])}")
            continue
        if old["kind"] == "component" and old["base"] != new["base"]:
            problems.append(f"{name}: inherited {old['base']}, now {new['base']}")
        old_members = member_view(old, old_where, old_load, None)
        new_members = member_view(new, new_where, new_load, None)
        for mn, om in old_members.items():
            if om["kind"] == "property" and om["dir"] == "private":
                continue
            nm = new_members.get(mn)
            if nm is None:
                if used_by_rust(code, rust_names(mn, om)):
                    problems.append(f"{name}.{mn}: missing ({', '.join(rust_names(mn, om))} would not exist)")
                else:
                    notes.append(f"{name}.{mn}: dropped, and no Rust file calls {', '.join(rust_names(mn, om))}")
                continue
            if om["kind"] != nm["kind"]:
                problems.append(f"{name}.{mn}: was a {om['kind']}, is a {nm['kind']}")
            elif om["kind"] == "property":
                if om["type"] != nm["type"]:
                    problems.append(f"{name}.{mn}: type {om['type']} is now {nm['type']}")
                if om["dir"] != nm["dir"]:
                    problems.append(f"{name}.{mn}: direction {om['dir']} is now {nm['dir']}")
            else:
                if om["sig"] != nm["sig"]:
                    problems.append(f"{name}.{mn}: signature {om['sig']} is now {nm['sig']}")
            if show:
                what = om.get("type") or om.get("sig")
                print(f"  {name}.{mn}: {om['kind']} {om.get('dir', '')} {what}  ->  {', '.join(rust_names(mn, om))}")
        for mn, nm in new_members.items():
            if mn not in old_members and not (nm["kind"] == "property" and nm["dir"] == "private"):
                added.append(f"{name}.{mn}")
    for name in sorted(set(new_surface) - set(old_surface)):
        added.append(f"{name} (a new export)")
    checked = sum(1 for _ in old_surface)
    print(f"{checked} exports of {original.name} compared with {new_entry}: {len(problems)} problem(s)")
    for p in problems:
        print("  PROBLEM", p)
    for n in notes:
        print("  note   ", n)
    for a in added:
        print("  added  ", a)
    sys.exit(len(problems))


if __name__ == "__main__":
    main()
