"""What can be checked without a window: these run without taking the screen."""
import json
import subprocess
import sys
import textwrap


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
