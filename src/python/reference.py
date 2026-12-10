# The Python API's reference page, docs/python-reference.md, written from the
# xms module's own docstrings (what help() shows in the Script Editor).
# Run inside Imago by the tests in src/python/api.rs: OUT is the file to
# write, or None to check that every public name has a docstring.

import inspect
import re

import xms

MODULE = [
    ("Graphs and operators", ["node", "nodes", "selected_nodes", "open", "new", "save", "path", "undo_group"]),
    ("Frames", ["frame", "set_frame", "frame_range", "set_frame_range", "fps"]),
    ("Variables", ["variables", "expand"]),
    ("Types and compounds", ["node_types", "compounds", "ice_types"]),
    ("In the window", ["on_node_created", "on_save", "menu"]),
]
CLASSES = [
    ("Node", "node"),
    ("Parm", "parm"),
    ("Job", "job"),
    ("Scene", "scene"),
    ("Prim", "prim"),
    ("Image", "img"),
    ("IceGraph", "ice"),
    ("IceNode", "ice_node"),
    ("IceParm", "ice_parm"),
    ("Variables", "xms.variables"),
    ("Menu", "menu"),
    ("UndoGroup", "group"),
]
EXCEPTIONS = ["OperationFailed", "InvalidNode", "InvalidParm"]


def signature(f):
    try:
        s = inspect.signature(f)
    except (TypeError, ValueError):
        return "(…)"
    params = [p for p in s.parameters.values() if p.name != "self" and p.kind != p.POSITIONAL_ONLY]
    return "(" + ", ".join(str(p) for p in params) + ")"


def members(cls):
    out = []
    for name, obj in vars(cls).items():
        # len(), [] and `in` keep Python's own docstrings: their classes'
        # say what they do
        if name.startswith("_"):
            continue
        out.append((name, obj))
    # Properties first, then methods, each in the order they are written
    return sorted(out, key=lambda m: not inspect.isdatadescriptor(m[1]))


def markdown(doc):
    """A docstring as Markdown: code blocks fenced, Args/Returns/Raises as
    lists."""
    # PyO3's docstrings carry no indentation of their own: code is the lines
    # four spaces in
    lines = (doc or "").strip("\n").split("\n")
    out, code, section, item = [], [], None, None

    def flush_code():
        if code:
            while code and not code[-1].strip():
                code.pop()
            out.extend(["```python", *code, "```", ""])
            code.clear()

    for line in lines:
        head = re.fullmatch(r"(Args|Returns|Raises):", line.strip())
        if head and not line.startswith(" "):
            flush_code()
            section = head.group(1)
            out.append(f"**{section}**")
            out.append("")
            continue
        if section:
            if not line.strip():
                section = None
                out.append("")
                continue
            m = re.match(r"    (\*?[\w\[\], |.]+): (.*)", line)
            if m and not line.startswith("        "):
                name, text = m.groups()
                out.append(f"- `{name}`: {text}")
            elif line.startswith("        "):
                out[-1] += " " + line.strip()
            else:
                out.append(f"- {line.strip()}")
            continue
        if line.startswith("    "):
            code.append(line[4:])
            continue
        if not line.strip() and code:
            code.append("")
            continue
        flush_code()
        out.append(line)
    flush_code()
    return "\n".join(out).strip() + "\n"


def entry(title, doc):
    return f"#### {title}\n\n{markdown(doc)}\n"


def undocumented():
    missing = []
    for _, names in MODULE:
        for n in names:
            if not (getattr(xms, n).__doc__ or "").strip():
                missing.append(f"xms.{n}")
    for cls, _ in CLASSES:
        c = getattr(xms, cls)
        if not (c.__doc__ or "").strip():
            missing.append(cls)
        for name, obj in members(c):
            if not (getattr(obj, "__doc__", None) or "").strip():
                missing.append(f"{cls}.{name}")
    for e in EXCEPTIONS:
        if not (getattr(xms, e).__doc__ or "").strip():
            missing.append(e)
    # Anything public not placed on the page
    placed = {n for _, ns in MODULE for n in ns} | {c for c, _ in CLASSES} | set(EXCEPTIONS)
    for n in dir(xms):
        if not n.startswith("_") and n not in placed:
            missing.append(f"xms.{n} (not placed in reference.py)")
    return missing


def page():
    out = [
        "# The Python API: reference",
        "",
        "Every function and class of the `xms` module. For a start, and for what",
        "the names and values are, read [the guide](python.md) first.",
        "",
        "*Written from the module's docstrings, what `help()` shows in the Script",
        "Editor: `cargo test --bin xms-imago python_reference -- --ignored` writes",
        "it again. Do not edit it by hand.*",
        "",
        "## Contents",
        "",
        "- [The `xms` module](#the-xms-module): "
        + ", ".join(t for t, _ in MODULE),
        "- Classes: " + ", ".join(f"[`{c}`](#{c.lower()})" for c, _ in CLASSES),
        "- [Exceptions](#exceptions)",
        "",
        "## The `xms` module",
        "",
    ]
    for title, names in MODULE:
        out += [f"### {title}", ""]
        for n in names:
            obj = getattr(xms, n)
            if inspect.isbuiltin(obj) or callable(obj) and not isinstance(obj, type):
                if n == "variables":
                    out.append(entry("xms.variables", type(obj).__doc__))
                else:
                    out.append(entry(f"xms.{n}{signature(obj)}", obj.__doc__))
            else:
                out.append(entry(f"xms.{n}", type(obj).__doc__))
    for cls, var in CLASSES:
        c = getattr(xms, cls)
        out += [f"## {cls}", "", markdown(c.__doc__), ""]
        for name, obj in members(c):
            if inspect.isdatadescriptor(obj):
                title = f"{var}.{name}"
            else:
                title = f"{var}.{name}{signature(obj)}"
            out.append(entry(title, obj.__doc__))
    out += ["## Exceptions", ""]
    out.append("All three are Python exceptions (`Exception`), caught as `xms.InvalidParm` and so on.\n")
    for e in EXCEPTIONS:
        out.append(entry(f"xms.{e}", getattr(xms, e).__doc__))
    text = "\n".join(out)
    return re.sub(r"\n{3,}", "\n\n", text).rstrip() + "\n"


missing = undocumented()
if missing:
    raise SystemExit("Not documented: " + ", ".join(missing))
if OUT:
    with open(OUT, "w", encoding="utf-8") as f:
        f.write(page())
