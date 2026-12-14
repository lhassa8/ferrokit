"""Writes python/ferrokit/API.md: every public function and class of
`ferrokit`, `ferrokit.updates` and `ferrokit.testing` on one page, with signatures and docs,
from the type stubs and the Python modules (for people and coding agents;
it ships in the wheel).

    python api_md.py           # write it
    python api_md.py --check   # fail if it's out of date (check.sh runs this)
"""
from __future__ import annotations

import ast
import sys
from pathlib import Path

HERE = Path(__file__).parent
PACKAGE = HERE / "python" / "ferrokit"
OUT = PACKAGE / "API.md"


def exported() -> set[str]:
    """The names `ferrokit/__init__.py` re-exports."""
    names: set[str] = set()
    for node in ast.parse((PACKAGE / "__init__.py").read_text()).body:
        if isinstance(node, ast.ImportFrom):
            names.update(a.asname or a.name for a in node.names)
        elif isinstance(node, (ast.FunctionDef, ast.ClassDef)):
            names.add(node.name)
    return {n for n in names if not n.startswith("_")}


def signature(f: ast.FunctionDef | ast.AsyncFunctionDef, *, method: bool = False) -> str:
    args = f.args
    if method and args.args and args.args[0].arg in ("self", "cls"):
        args = ast.arguments(posonlyargs=args.posonlyargs, args=args.args[1:], vararg=args.vararg,
                             kwonlyargs=args.kwonlyargs, kw_defaults=args.kw_defaults, kwarg=args.kwarg,
                             defaults=args.defaults)
    text = f"{f.name}({ast.unparse(args)})"
    if f.returns is not None:
        text += f" -> {ast.unparse(f.returns)}"
    return ("async " if isinstance(f, ast.AsyncFunctionDef) else "") + text


def doc(node: ast.AST) -> str:
    text = ast.get_docstring(node)  # type: ignore[arg-type]
    return " ".join(text.split()) if text else ""


def entry(node: ast.stmt, lines: list[str], *, prefix: str = "") -> None:
    if isinstance(node, (ast.FunctionDef, ast.AsyncFunctionDef)):
        text = signature(node)
        text = f"async {prefix}{text[6:]}" if text.startswith("async ") else prefix + text
        lines.append(f"- `{text}`" + (f": {doc(node)}" if doc(node) else ""))
    elif isinstance(node, ast.AnnAssign) and isinstance(node.target, ast.Name):
        lines.append(f"- `{prefix}{node.target.id}: {ast.unparse(node.annotation)}`")
    elif isinstance(node, ast.ClassDef):
        bases = ", ".join(ast.unparse(b) for b in node.bases if ast.unparse(b) != "Generic[_T]")
        lines.append(f"\n**class `{prefix}{node.name}`**" + (f" ({bases})" if bases else "") +
                     (f": {doc(node)}" if doc(node) else ""))
        for i, item in enumerate(node.body):
            if isinstance(item, ast.AnnAssign) and isinstance(item.target, ast.Name) \
                    and not item.target.id.startswith("_"):
                after = node.body[i + 1] if i + 1 < len(node.body) else None
                note = after.value.value if isinstance(after, ast.Expr) and isinstance(after.value, ast.Constant) \
                    and isinstance(after.value.value, str) else ""
                lines.append(f"  - `.{item.target.id}: {ast.unparse(item.annotation)}` (attribute)" +
                             (f": {' '.join(note.split())}" if note else ""))
            if isinstance(item, (ast.FunctionDef, ast.AsyncFunctionDef)):
                if item.name.startswith("_") and item.name not in ("__new__", "__call__", "__init__"):
                    continue
                name = signature(item, method=True)
                if item.name in ("__new__", "__init__"):
                    name = f"{node.name}{name[len(item.name):]}"
                    name = name.split(" -> ")[0]
                properties = any(ast.unparse(d) == "property" for d in item.decorator_list)
                lines.append(f"  - `{'' if item.name in ('__new__', '__init__') else '.'}{name}`" +
                             (" (property)" if properties else "") + (f": {doc(item)}" if doc(item) else ""))


def sections(path: Path, keep) -> list[tuple[str, list[ast.stmt]]]:
    """Top-level definitions grouped under the file's `# ---- name ----`
    comments."""
    source = path.read_text()
    heads = [(i + 1, line.strip("# -").strip()) for i, line in enumerate(source.splitlines())
             if line.startswith("# ----")]
    out: list[tuple[str, list[ast.stmt]]] = [("", [])]
    for node in ast.parse(source).body:
        while heads and heads[0][0] < node.lineno:
            out.append((heads.pop(0)[1], []))
        name = node.target.id if isinstance(node, ast.AnnAssign) and isinstance(node.target, ast.Name) else \
            getattr(node, "name", None)
        if isinstance(node, (ast.FunctionDef, ast.AsyncFunctionDef, ast.ClassDef, ast.AnnAssign)) and name \
                and keep(name):
            out[-1][1].append(node)
    return [(title, nodes) for title, nodes in out if nodes]


def render() -> str:
    names = exported()
    lines = [
        "# Ferrokit for Python: the API",
        "",
        "Every public function and class, with its signature and docs. Generated",
        "from the type stubs by `api_md.py`; don't edit. `import ferrokit as fk`;",
        "the self-check helpers are `from ferrokit import testing`.",
    ]
    lines += ["", "## Types used in the signatures", "",
              "Names starting with `_` are aliases for what an argument accepts:", ""]
    stub = PACKAGE / "_ferrokit.pyi"
    for node in ast.parse(stub.read_text()).body:
        if isinstance(node, ast.Assign) and len(node.targets) == 1 and isinstance(node.targets[0], ast.Name):
            name = node.targets[0].id
            if name.startswith("_") and not (isinstance(node.value, ast.Call) and
                                             ast.unparse(node.value.func) == "TypeVar"):
                comment = stub.read_text().splitlines()[node.end_lineno - 1].partition("  # ")[2]
                lines.append(f"- `{name}` = `{' '.join(ast.unparse(node.value).split())}`" +
                             (f" ({comment})" if comment else ""))
        elif isinstance(node, ast.ClassDef) and node.name.startswith("_") and \
                any(ast.unparse(b) == "TypedDict" for b in node.bases):
            keys = ", ".join(f"{item.target.id}: {ast.unparse(item.annotation)}" for item in node.body
                             if isinstance(item, ast.AnnAssign) and isinstance(item.target, ast.Name))
            lines.append(f"- `{node.name}` = a dict with any of `{keys}`" + (f" ({doc(node)})" if doc(node) else ""))
    for title, nodes in sections(stub, lambda n: n in names):
        title = title.split(": ", 1)[-1].split(" (")[0] or "basics"
        lines += ["", f"## {title[0].upper()}{title[1:]}", ""]
        for node in nodes:
            entry(node, lines, prefix="fk.")
    lines += ["", "## DataFrames at a glance", ""]
    for node in ast.parse((PACKAGE / "__init__.py").read_text()).body:
        if isinstance(node, ast.FunctionDef) and node.name in names:
            entry(node, lines, prefix="fk.")
    lines += ["", "## asyncio in the app", ""]
    for node in ast.parse((PACKAGE / "_aio.py").read_text()).body:
        if isinstance(node, (ast.FunctionDef, ast.AsyncFunctionDef, ast.ClassDef)) and node.name in names:
            entry(node, lines, prefix="fk.")
    lines += ["", "## Updates through Sparkle: `ferrokit.updates`", "",
              "`from ferrokit import updates`. Ferrokit starts Sparkle by itself when the bundle has it "
              "(`[tool.ferrokit.updates]`); these do nothing without it.", ""]
    for _, nodes in sections(PACKAGE / "updates.py", lambda n: not n.startswith("_")):
        for node in nodes:
            entry(node, lines, prefix="updates.")
    lines += ["", "## Self-checks: `ferrokit.testing`", ""]
    for _, nodes in sections(PACKAGE / "testing.py", lambda n: not n.startswith("_")):
        for node in nodes:
            entry(node, lines, prefix="testing.")
    return "\n".join(lines).replace("\n\n\n", "\n\n") + "\n"


def main() -> None:
    text = render()
    if "--check" in sys.argv:
        if not OUT.exists() or OUT.read_text() != text:
            sys.exit("API.md is out of date: run `python api_md.py`")
        print("API.md is current")
        return
    OUT.write_text(text)
    print(f"wrote {OUT.relative_to(HERE)} ({len(text.splitlines())} lines)")


if __name__ == "__main__":
    main()
