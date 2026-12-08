import pytest

from harness import run_app

SETUP = '''
import numpy as np, polars as pl
n = 1_000_000
df = pl.DataFrame({{"id": np.arange(n), "name": np.where(np.arange(n) % 2 == 0, "even", "odd"), "x": np.random.default_rng(1).random(n)}})
source = {source}
view = fk.table(source)
'''


@pytest.mark.parametrize("source", ["df", "df.to_pandas()", "df.to_arrow()"])
def test_a_million_rows_from_each_library_scroll_within_a_frame(source):
    r = run_app(SETUP.format(source=source), '''
total, worst = testing.scroll_bench(200_000, 100)
done(worst=worst, timings=testing.timings())
''', size=(900, 600))
    assert r["failures"] == []
    assert r["worst"] < 16.7, f"a scroll step took {r['worst']:.1f} ms"
    assert any(name == "rows set" for name, _ in r["timings"])


def test_a_reactive_table_follows_its_filter():
    r = run_app('''
import polars as pl
df = pl.DataFrame({"city": ["Oslo", "Lima", "Oslo", "Perth"]})
q = fk.Signal("")
sel = fk.Signal([])
@fk.computed
def rows():
    return df.filter(pl.col("city").str.contains(q.get())) if q.get() else df
view = fk.vstack(fk.table(rows, selection=sel), fk.text(lambda: f"{rows().height} rows"))
''', '''
q.set("Oslo")
sel.set([1])
fk.later(lambda: done(height=rows().height, sel=sel.get()))
''')
    assert r["height"] == 2
    assert r["sel"] == [1]
    assert r["failures"] == []
