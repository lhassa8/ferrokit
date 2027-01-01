"""What can be checked without a window: these run without taking the screen."""
import json
import os
import subprocess
import sys
import textwrap
import tomllib

import pytest

from ferrokit import _cli


def run(code: str, timeout=20) -> dict:
    prelude = "import json, time\nimport ferrokit as fk\nimport ferrokit.testing as testing\nfrom ferrokit import _ferrokit\ndef done(**r):\n    print('RESULT ' + json.dumps(r), flush=True)\n"
    proc = subprocess.run([sys.executable, "-c", prelude + textwrap.dedent(code)], capture_output=True, text=True, timeout=timeout)
    for line in proc.stdout.splitlines():
        if line.startswith("RESULT "):
            return {**json.loads(line[7:]), "stderr": proc.stderr}
    raise AssertionError(f"exit {proc.returncode}\n{proc.stdout}\n{proc.stderr}")


def test_nan_in_a_bound_signal_settles():
    r = run('''
        n = fk.Signal(float("nan"))
        a = fk.slider(n, 0, 1)
        n.set(0.5)
        n.set(float("nan"))
        nan = fk.Signal(float("nan"))
        fk.picker(nan, [("none", float("nan")), ("one", 1.0)])
        done(value=str(n.peek()))
    ''')
    assert r["value"] == "nan"


def test_a_dropped_table_lets_its_source_go():
    r = run('''
        import polars as pl, weakref
        class Source:
            def __init__(self, s): self.s = s
            def __call__(self):
                calls.append(1)
                return pl.DataFrame({"a": [self.s.get()]})
        calls = []
        s = fk.Signal(0)
        first = Source(s)
        t = fk.table(first)
        once = len(calls)
        gone = weakref.ref(first)
        del t, first
        for i in range(300):
            fk.table(Source(s))
        calls.clear()
        s.set(1)
        done(once=once, gone=gone() is None, runs=len(calls), kept=_ferrokit._kept_effects())
    ''')
    assert r["once"] == 1, "the source is read once to start with"
    assert r["runs"] == 0, "a table that has gone reads nothing"
    assert r["gone"]
    assert r["kept"] < 150


def test_a_source_that_fails_part_way_keeps_and_reports():
    r = run('''
        got = []
        def items():
            yield 1
            yield 2
            raise ValueError("half way")
        v = fk.for_each(items, lambda i: fk.text(str(i)))
        fk.pdf_data(v)
        done(failures=[p for p, _ in testing.failures()], text=testing.failures()[0][1] if testing.failures() else "")
    ''')
    assert r["failures"] == ["for_each's items"]
    assert "half way" in r["text"]


def test_a_filter_compares_numbers_of_any_kind():
    r = run('''
        import decimal
        import numpy as np
        f = fk.Filter([("n", ">", 2)])
        done(got=[f.matches({"n": v}) for v in (3, 3.0, decimal.Decimal("3"), np.int64(3), np.float32(3), decimal.Decimal("1"))])
    ''')
    assert r["got"] == [True, True, True, True, True, False]


def test_a_painter_kept_after_drawing_refuses():
    r = run('''
        kept = []
        def draw(p):
            kept.append(p)
            p.fill_rect(0, 0, 10, 10, "red")
        fk.pdf_data(fk.canvas(draw, min_size=(50, 50)))
        try:
            kept[0].width
            said = ""
        except RuntimeError as e:
            said = str(e)
        done(said=said)
    ''')
    assert "only inside" in r["said"]


# ---- the `ferrokit` command, without running an app ----

def _made(tmp_path, *names, extra="", swap=("", "")):
    app = _cli.new(names[0], None, str(tmp_path / "made"))
    file = app / "pyproject.toml"
    file.write_text(file.read_text().replace(*swap) + extra)
    return app


@pytest.mark.parametrize("name, module", [("Calendar", "calendar_app"), ("Class", "class_app"), ("Ferrokit", "ferrokit_app"),
                                          ("Todo", "todo")])
def test_a_new_apps_module_hides_none_of_pythons(tmp_path, name, module):
    app = _made(tmp_path, name)
    assert _cli.Project(app).module == module
    assert f"python -m {module}" in (app / "AGENTS.md").read_text()


@pytest.mark.parametrize("args", [('My "Best" App', None), ("Back\\slash", None), ("Two\nlines", None), ("Todo", 'com."x"')])
def test_names_that_would_break_the_apps_files_are_refused(tmp_path, args):
    with pytest.raises(_cli.Fail):
        _cli.new(args[0], args[1], str(tmp_path / "made"))
    assert not (tmp_path / "made").exists()


@pytest.mark.parametrize("extra, says", [
    ('[[tool.ferrokit.documents]]\nextensions = "txt"\n', "`extensions`"),
    ('[[tool.ferrokit.documents]]\nextensions = ["db"]\nrelated = "-wal"\n', "`related`"),
    ("[tool\n", "can't be read"),
])
def test_settings_of_the_wrong_shape_are_named(tmp_path, extra, says):
    with pytest.raises(_cli.Fail, match=says):
        _cli.Project(_made(tmp_path, "Todo", extra=extra))


@pytest.mark.parametrize("line, says", [('sandbox = "false"', "`sandbox`"), ('keep-stdlib = "tkinter"', "`keep-stdlib`"),
                                        ("icon = 3", "`icon`")])
def test_settings_of_the_wrong_kind_are_named(tmp_path, line, says):
    with pytest.raises(_cli.Fail, match=says):
        _cli.Project(_made(tmp_path, "Todo", swap=("[tool.ferrokit]\n", f"[tool.ferrokit]\n{line}\n")))


def test_keeping_more_of_pythons_library_makes_the_app_afresh(tmp_path):
    app = _made(tmp_path, "Todo", swap=('description = "', 'description = "Tabs\\tand\\nlines '))
    wheel = tmp_path / "ferrokit-0.0.1-cp311-abi3-macosx_15_0_arm64.whl"
    wheel.write_bytes(b"")
    folder = _cli.briefcase_project(_cli.Project(app), str(wheel))
    config = tomllib.loads((folder / "pyproject.toml").read_text())
    assert config["tool"]["briefcase"]["app"]["todo"]["description"].startswith("Tabs\tand\nlines")
    built = folder / "build/todo/macos/app"
    built.mkdir(parents=True)
    file = app / "pyproject.toml"
    file.write_text(file.read_text().replace("[tool.ferrokit]\n", '[tool.ferrokit]\nkeep-stdlib = ["tkinter"]\n'))
    _cli.briefcase_project(_cli.Project(app), str(wheel))
    assert not built.exists(), "tkinter was left out of the app already made"


def test_checks_go_on_past_output_that_isnt_text(tmp_path, capfd):
    app = _made(tmp_path, "Todo")
    (app / "src/todo/__main__.py").write_text(
        "import sys\nsys.stdout.buffer.write(b'\\xff\\xfe' * 60000 + b'\\n')\nprint('[check] done, 0 failed', file=sys.stderr)\n")
    assert _cli.check(_cli.Project(app), bundled=False, timeout=15) == 0


def test_a_crash_report_holds_any_message(tmp_path):
    hook = 'import sys; from pathlib import Path; from ferrokit import _crash; _crash.install("T", "App: T\\n"); '
    proc = subprocess.run([sys.executable, "-c", hook + 'raise ValueError("half \\ud83d")'], capture_output=True, text=True,
                          env={**os.environ, "FERROKIT_CRASH_DIR": str(tmp_path)})
    report = next(tmp_path.glob("*.crash.txt")).read_text()
    assert "Exception: ValueError: half \\ud83d" in report and "ValueError" in proc.stderr


def test_a_task_that_exits_doesnt_stop_the_others():
    r = run('''
        from ferrokit import _aio
        waits = []
        _aio._fk.spawn = lambda work, then: waits.append(then)
        _aio._fk.later = lambda f: None
        l = _aio.loop()
        async def bye():
            raise SystemExit(3)
        l.create_task(bye())
        try: l._pass(None)
        except SystemExit: pass
        done(waiting=l._waiting or l._queued)
    ''')
    assert r["waiting"]


# ---- the examples' own logic (their windows: test_examples.py) ----

def test_the_document_template_keeps_a_files_line_endings(tmp_path):
    app = _cli.new("Notes", None, str(tmp_path / "made"), document=True)
    r = run(f'''
        import sys
        sys.path.insert(0, {str(app / "src")!r})
        from notes import app
        path = {str(tmp_path / "a.txt")!r}
        open(path, "wb").write(b"one\\r\\ntwo\\n")
        app.write(app.read(path), path)
        done(bytes=open(path, "rb").read().decode())
    ''')
    assert r["bytes"] == "one\r\ntwo\n"


def _example(name: str) -> str:
    return f'''
        fk.App.run = lambda self, **k: None  # the module without its window
        import ferrokit.examples.{name} as ex
'''


def test_habits_with_unusual_names_come_back():
    r = run(_example("habits") + '''
        habits = [ex.Habit(1, "Read\\u2028ten pages", "book.fill", 1)]
        done(back=ex.load(ex.save(habits, frozenset({(1, 5)})))[0][0].name)
    ''')
    assert r["back"] == "Read\u2028ten pages"


def test_the_sql_browser_finishes_statements_that_return_no_rows(tmp_path):
    pytest.importorskip("pyarrow")
    r = run(f'''
        import sys, sqlite3
        sys.argv = ["x"]''' + _example("sql_browser") + f'''
        path = {str(tmp_path / "a.sqlite")!r}
        sqlite3.connect(path).executescript('CREATE TABLE "odd ""name" (a INTEGER);')
        ex.fk.spawn = lambda work, done: done(work())
        ex.open_database(path)
        said = []
        for q in ('WITH x(a) AS (VALUES (1), (2)) INSERT INTO "odd ""name" SELECT a FROM x', "PRAGMA foreign_keys = ON",
                  'SELECT * FROM "odd ""name"'):
            ex.run(q)
            said.append((ex.busy.peek(), ex.status.peek().split(" · ")[0]))
        done(said=said, columns=ex.columns_of('odd "name'))
    ''')
    assert r["said"] == [[False, "2 rows changed"], [False, "0 rows changed"], [False, "2 rows"]]
    assert r["columns"] == [["a", "INTEGER"]]


def test_show_without_pyarrow_says_what_to_install(monkeypatch):
    import sys

    import pytest

    import ferrokit as fk

    class Missing:
        def find_spec(self, name, path=None, target=None):
            if name == "pyarrow":
                raise ModuleNotFoundError("No module named 'pyarrow'", name="pyarrow")

    for name in [n for n in sys.modules if n.split(".")[0] == "pyarrow"]:
        monkeypatch.delitem(sys.modules, name)
    monkeypatch.setattr(sys, "meta_path", [Missing(), *sys.meta_path])
    with pytest.raises(ModuleNotFoundError, match="fk.show needs pyarrow: `pip install pyarrow`"):
        fk.show(object())
