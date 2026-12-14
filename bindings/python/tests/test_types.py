"""The type stubs catch mistakes in an app's own functions: a column
browser's `title` sees the items' type, and a cell style or chart rule is a
dict with known keys. (An outline's items stay `Any`: a tree mixing items
and `node`s would make a type variable `object`, and `lambda f: f.name` an
error.) Runs mypy over small apps, so nothing opens a window, and strictly,
as a careful user would."""
import os
import shutil
import subprocess
import sys
from pathlib import Path

import pytest

pytestmark = pytest.mark.skipif(
    shutil.which("mypy") is None and not os.path.exists(Path(sys.executable).with_name("mypy")),
    reason="mypy isn't installed")

GOOD = '''
from dataclasses import dataclass
import ferrokit as fk

@dataclass
class Folder:
    name: str
    count: int

folders = [Folder("Inbox", 3), Folder("Sent", 0)]
tree = fk.outline(lambda: [fk.node(folders[0], [folders[1]]), folders[1]], lambda f: f.name,
                  badge=lambda f: str(f.count) if f.count else None)
browser = fk.column_browser(lambda: folders, title=lambda f: f.name)
col = fk.column("amount", style=lambda row: {"color": "red", "italic": row % 2 == 0} if row else None)
chart = fk.bar_chart(lambda: {"a": 1.0}, rules=[{"y": 2.0, "label": "Target", "color": "green"}])
'''

BAD = '''
from dataclasses import dataclass
import ferrokit as fk

@dataclass
class Folder:
    name: str

folders = [Folder("Inbox")]
tree = fk.outline(lambda: folders, lambda f: f.name)
browser = fk.column_browser(lambda: folders, title=lambda f: f.nam)
col = fk.column("amount", style=lambda row: {"colour": "red"})
chart = fk.bar_chart(lambda: {"a": 1.0}, rules=[{"y": "two"}])
'''


def mypy(tmp_path, code):
    (tmp_path / "app.py").write_text(code)
    proc = subprocess.run([sys.executable, "-m", "mypy", "--strict", "--ignore-missing-imports",
                           "--no-error-summary", "app.py"], capture_output=True, text=True, cwd=tmp_path)
    return proc.stdout


def test_correct_use_type_checks_strictly(tmp_path):
    assert mypy(tmp_path, GOOD) == ""


def test_mistakes_in_an_apps_functions_are_caught(tmp_path):
    out = mypy(tmp_path, BAD)
    lines = out.splitlines()

    def at(line):
        return " ".join(x for x in lines if x.startswith(f"app.py:{line}:"))
    assert at(10) == "", out  # an outline's items are Any
    assert '"Folder" has no attribute "nam"' in at(11), out
    assert "_CellStyle" in at(12), out  # {"colour": ..} isn't a cell style
    assert '"y"' in at(13) and "str" in at(13), out


def test_all_lists_every_public_name():
    import ast
    import ferrokit
    init = Path(ferrokit.__file__)
    names = set()
    for node in ast.parse(init.read_text()).body:
        if isinstance(node, ast.ImportFrom) and node.level == 1:
            names |= {a.asname or a.name for a in node.names}
        elif isinstance(node, (ast.FunctionDef, ast.ClassDef)):
            names.add(node.name)
    public = {n for n in names if not n.startswith("_")}
    assert public - set(ferrokit.__all__) == set()
    assert all(hasattr(ferrokit, n) for n in ferrokit.__all__)
