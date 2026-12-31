import os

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
    # Shared CI Macs miss frame budgets; the Rust suites waive them there too.
    assert r["worst"] < 16.7 or os.environ.get("CI"), f"a scroll step took {r['worst']:.1f} ms"
    assert any(name == "rows set" for name, _ in r["timings"])


def test_scroll_bench_picks_its_table_and_refuses_a_short_one():
    r = run_app('''
import polars as pl
small = pl.DataFrame({"a": [1, 2, 3]})
big = pl.DataFrame({"n": list(range(5_000))})
view = fk.hstack(fk.table(small), fk.table(big))
''', '''
try:
    testing.scroll_bench(1_000, 10)
    short = ""
except ValueError as e:
    short = str(e)
total, worst = testing.scroll_bench(1_000, 10, index=1, window=fk.windows()[0])
done(short=short, total=total)
''')
    assert r["failures"] == []
    assert "shows 3 rows, fewer than the 1000" in r["short"]
    assert r["total"] > 0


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


# ---- Py3: tables in full ----

TABLE = '''
import datetime
import pyarrow as pa
data = fk.Signal(pa.table({"name": ["Ada", "Grace", "Linus"], "score": [3.5, 9.0, 7.25], "done": [True, False, True],
                           "when": pa.array([datetime.datetime(2026, 1, d) for d in (1, 2, 3)])}))
edits, menus, sorts = [], [], []
def edit(row, col, text):
    edits.append((row, col, text))
    d = data.get().to_pydict(); d[col][row] = text; data.set(pa.table(d, schema=data.get().schema))
view = fk.table(data, columns=[fk.column("name", "Name", editable=True), fk.column("score", "Score", decimals=1),
                               fk.column("done", "Done"), fk.column("when", "When", with_time=False)],
                on_edit=edit, row_menu={"Hello": lambda r: menus.append(r)}, on_sort=lambda c, a: sorts.append([c, a]))
'''


def test_a_table_shows_typed_columns_and_sorts_like_a_header_click():
    r = run_app(TABLE, '''
cols, first = testing.table_columns(), testing.table_row(0)
testing.table_sort("score", False)
fk.later(lambda: done(cols=cols, first=first, top=testing.table_row(0), sorts=sorts))
''', size=(700, 300))
    assert r["cols"] == ["Name", "Score", "Done", "When"]
    # Naive timestamps are wall-clock times: shown as given, not shifted from UTC.
    assert r["first"][:3] == ["Ada", "3.5", "Yes"] and r["first"][3].startswith("1/1/26")
    assert r["top"][0] == "Grace" and r["sorts"] == [["score", False]]
    assert r["failures"] == []


def test_a_table_edits_cells_and_runs_row_menu_items():
    r = run_app(TABLE, '''
testing.table_sort("score", False)
ok = testing.table_edit(0, "name", "Gracie")
def step():
    menu = testing.table_menu(1, "Hello")
    done(ok=ok, menu=menu, edits=edits, menus=menus, top=testing.table_row(0))
fk.later(lambda: fk.later(step))
''', size=(700, 300))
    assert r["ok"] and r["menu"]
    assert r["edits"] == [[1, "name", "Gracie"]]  # the data's row, whatever the sort
    assert r["menus"] == [2] and r["top"][0] == "Gracie"
    assert r["failures"] == []


def test_floats_group_their_digits_and_whole_numbers_dont():
    r = run_app('''
import pyarrow as pa
data = pa.table({"id": [1234567], "amount": [1234567.25], "raw": [1234567.25], "count": [1234567]})
view = fk.table(data, columns=[fk.column("id"), fk.column("amount"), fk.column("raw", grouped=False),
                               fk.column("count", grouped=True)])
''', '''
done(row=testing.table_row(0))
''')
    ident, amount, raw, count = r["row"]
    sep = amount[1]
    assert ident == "1234567" and not sep.isdigit()
    assert amount.startswith(f"1{sep}234{sep}567") and amount.endswith("25")
    assert raw.startswith("1234567") and count == f"1{sep}234{sep}567"
    assert r["failures"] == []


def test_a_tables_icon_buttons_cell_focus_and_dropped_links():
    r = run_app('''
import pyarrow as pa
data = pa.table({"name": ["Ada", "Grace", "Linus"], "ref": [7, 0, 3], "note": ["a", "b", "c"]})
clicks, links = [], []
focus = fk.Signal("name")
view = fk.table(data, columns=[fk.column("name"), fk.column("ref", icon=lambda r: "arrow.forward.circle" if r != 1 else None,
                                                             icon_action="Open the linked row"), fk.column("note")],
                cell_focus=focus, on_icon_click=lambda row, col: clicks.append([row, col]),
                on_urls_dropped=lambda urls, before: links.append([urls, before]))
try:
    fk.column("x", icon_action="Open")
    no_icon = ""
except ValueError as e:
    no_icon = str(e)
''', '''
first = testing.table_icon_click(0, "ref")
none = testing.table_icon_click(1, "ref")
sel = testing.table_selection()
dropped = testing.table_drop_urls(["https://example.com/report"], 2)
focused0 = testing.table_focused_column()
focus.set("ref")
def step():
    focused1 = testing.table_focused_column()
    testing.table_select([0])
    testing.table_key("right")
    fk.later(lambda: done(first=first, none=none, clicks=clicks, sel=sel, dropped=dropped, links=links,
                          focused=[focused0, focused1, testing.table_focused_column()], signal=focus.get(), no_icon=no_icon))
fk.later(step)
''', size=(500, 200))
    assert r["first"] and not r["none"] and r["clicks"] == [[0, "ref"]]
    assert r["sel"] == []  # the icon is a button: clicking it doesn't select
    assert r["dropped"] and r["links"] == [[["https://example.com/report"], 2]]
    assert r["focused"] == ["name", "ref", "note"] and r["signal"] == "note"
    assert "give the column an icon too" in r["no_icon"]
    assert r["failures"] == []


def test_a_new_frame_of_another_shape_replaces_the_columns():
    r = run_app('''
import pyarrow as pa
data = fk.Signal(pa.table({"a": list(range(1000))}))
view = fk.table(data)
''', '''
data.set(pa.table({"x": ["one", "two"], "y": [1.5, 2.5]}))
fk.later(lambda: done(cols=testing.table_columns(), rows=testing.table_rows(), row=testing.table_row(1)))
''')
    assert r["cols"] == ["x", "y"] and r["rows"] == 2 and r["row"][0] == "two"
    assert r["failures"] == []


def test_table_helpers_count_only_fk_tables():
    r = run_app('''
import pyarrow as pa
view = fk.hstack(fk.outline(lambda: ["a", "b"]).accessibility_label("Tree"), fk.table(pa.table({"n": [1, 2, 3]})))
''', '''
done(rows=testing.table_rows())
''', size=(600, 300))
    assert r["rows"] == 3


# ---- outlines, sidebars, collections ----

def test_a_sidebar_selects_by_title_as_a_click_does():
    r = run_app('''
picked = fk.Signal(None)
view = fk.sidebar(lambda: [fk.node("Places", ["Oslo", "Lima"])], selection=picked, icon=lambda p: "mappin")
''', '''
ok = testing.outline_select("Lima")
fk.later(lambda: done(ok=ok, picked=picked.get(), shown=testing.outline_selected(), missing=testing.outline_select("Rome")))
''', size=(300, 300))
    assert r["ok"] and r["picked"] == "Lima" and r["shown"] == "Lima" and r["missing"] is False
    assert r["failures"] == []


def test_a_sidebars_headings_stay_out_of_its_item_functions():
    # A dict of the items' titles (as apps write) doesn't know the heading:
    # the heading shows its own text and the functions see only items.
    r = run_app('''
seen = []
names = {"oslo": "Oslo", "lima": "Lima"}
def title(k):
    seen.append(k)
    return names[k]
view = fk.sidebar(lambda: [fk.node("Places", ["oslo", "lima"])], title, icon=lambda k: {"oslo": "mappin", "lima": "mappin"}[k],
                  badge=lambda k: str(len(names[k])))
''', '''
fk.later(lambda: done(seen=sorted(set(seen)), ok=testing.outline_select("Lima"), names=[e["name"] for e in testing.ax_elements()]))
''', size=(300, 300))
    assert r["seen"] == ["lima", "oslo"] and r["ok"]
    assert "Places" in r["names"]
    assert r["failures"] == []


def test_an_outline_and_a_collection_build_without_failures():
    r = run_app('''
sel, chosen = fk.Signal(None), fk.Signal([])
view = fk.vstack(
    fk.outline(lambda: [fk.node("Fruit", ["Apple", "Pear"]), "Bread"], selection=sel, expanded=True,
               columns=[("Len", 40, lambda i: str(len(i)))]).accessibility_label("Tree").height(150),
    fk.collection(lambda: ["red", "green"], symbol=lambda c: "circle.fill", selection=chosen).height(120))
''', '''
ok = testing.outline_select("Pear")
fk.later(lambda: done(ok=ok, sel=sel.get(), names=[e["name"] for e in testing.ax_elements()]))
''', size=(500, 320))
    assert r["ok"] and r["sel"] == "Pear" and "Apple" in r["names"]
    assert r["failures"] == []


# ---- filters ----

def test_a_filter_built_in_python_reads_back_and_matches():
    r = run_app('view = fk.text("x")', '''
f = fk.Filter([("name", "begins_with", "D"), ("id", "<=", 500)])
g = fk.Filter([("city", "is", "Oslo"), f], combine="any")
done(sql=f.to_sql(), rules=[list(x) if isinstance(x, tuple) else repr(x) for x in g.rules], combine=g.combine,
     yes=f.matches({"name": "Dana", "id": 3}), no=f.matches({"name": "Dana", "id": 900}),
     empty=fk.Filter().is_empty, same=f == fk.Filter([("name", "begins_with", "D"), ("id", "<=", 500)]))
''')
    assert r["sql"] == '("name" LIKE \'D%\' ESCAPE \'\\\' AND "id" <= 500)'
    assert r["rules"][0] == ["city", "is", "Oslo"] and r["combine"] == "any"
    assert r["yes"] and not r["no"] and r["empty"] and r["same"]


def test_a_filter_with_a_bad_rule_raises():
    r = run_app('view = fk.text("x")', '''
out = []
for args in ([("a", "~", 1)], [("a", ">", "x")], [("a",)]):
    try:
        fk.Filter(args)
        out.append("no error")
    except (TypeError, ValueError) as e:
        out.append(type(e).__name__)
done(out=out)
''')
    assert r["out"] == ["ValueError", "TypeError", "TypeError"]


def test_shows_filter_mask_agrees_with_matches():
    import pyarrow as pa

    import ferrokit as fk
    tbl = pa.table({"name": ["Ada", "Grace", None], "score": [3.5, 9.0, 1.0], "city": ["Oslo", "Paris", "Rome"]})
    for f in (fk.Filter([("city", "is", "Oslo"), ("score", ">", 2)]),
              fk.Filter([("name", "begins_with", "g"), fk.Filter([("score", "<", 2)])], combine="any"),
              fk.Filter([("city", "is_not", "Oslo")], combine="none"),
              fk.Filter()):
        assert fk._filter_mask(tbl, f).to_pylist() == [f.matches(r) for r in tbl.to_pylist()], f


def test_shows_search_reads_polars_text():
    """Polars hands text over as string_view; the search must read it."""
    import pyarrow as pa

    import ferrokit as fk
    tbl = fk._searchable(pa.table({"city": pa.array(["Oslo", "Lisbon", None, "lisbon"], type=pa.string_view()),
                                   "n": [1, 2, 3, 4]}))
    assert tbl.schema.field("city").type == pa.large_string() and tbl.schema.field("n").type == pa.int64()
    assert fk._search_mask(tbl, ["city"], "LISB").to_pylist() == [False, True, False, True]


# ---- text editors, clipboard, untracked reads ----

def test_a_text_editor_takes_typing_and_shows_a_value_again():
    r = run_app('''
note, changes = fk.Signal(""), []
view = fk.text_editor(note, on_change=changes.append, syntax="sql", font="monospaced 13").accessibility_label("Notes")
''', '''
testing.edit("Notes", "SELECT 1")
def step():
    typed = note.get()
    note.set("")
    note.set("SELECT 1")  # the same text again (a note shown again for a record)
    fk.later(lambda: done(typed=typed, changes=changes, shown=testing.text_of("Notes")))
fk.later(lambda: fk.later(step))
''')
    assert r["typed"] == "SELECT 1" and r["changes"] == ["SELECT 1"]
    assert r["shown"] == "SELECT 1"
    assert r["failures"] == []


def test_a_text_editor_hears_an_input_method_compose():
    r = run_app('''
note, changes, marked = fk.Signal("Tokyo: "), [], []
view = fk.text_editor(note, on_change=changes.append, on_composition=marked.append).accessibility_label("Notes")
''', '''
testing.compose("Notes", "とうきょう", "東京")
fk.later(lambda: fk.later(lambda: done(marked=marked, changes=changes, note=note.get())))
''')
    assert r["marked"][0] == "とうきょう" and r["marked"][-1] is None
    assert r["note"] == "Tokyo: 東京" and r["changes"] == ["Tokyo: 東京"]  # one change, on commit
    assert r["failures"] == []


def test_a_private_clipboard_round_trips():
    r = run_app('view = fk.text("x")', '''
cb = fk.Clipboard.private()
cb.set_text("hi")
text = cb.text()
cb.set("as a drag")
dragged = cb.text()
def write(path):
    open(path, "w").write("promised")
cb.set(("notes.txt", write))
files = [str(f) for f in cb.files()]
promised = open(files[0]).read() if files else None
cb.set(None)
done(text=text, dragged=dragged, files=[f.rsplit("/", 1)[-1] for f in files], promised=promised, cleared=cb.text())
''')
    assert r["text"] == "hi" and r["dragged"] == "as a drag"
    assert r["files"] == ["notes.txt"] and r["promised"] == "promised"
    assert r["cleared"] is None


def test_untrack_and_peek_read_without_subscribing():
    r = run_app('''
a, b = fk.Signal(1), fk.Signal(10)
runs = []
view = fk.watch(lambda: runs.append(a.get() + b.peek() + fk.untrack(lambda: b.get())))
''', '''
b.set(20)
a.set(2)
fk.later(lambda: done(runs=runs))
''')
    assert r["runs"] == [21, 42]


# ---- charts ----

def test_every_chart_builds_from_python_data():
    r = run_app('''
view = fk.vstack(
    fk.hstack(fk.bar_chart(lambda: {"a": 1, "b": 3}), fk.line_chart(lambda: {"s": [(0, 1), (1, 3)]}, rules=[{"y": 2, "label": "t"}]),
              fk.pie_chart(lambda: {"x": 1, "y": 2}, donut=True), fk.histogram(lambda: [1, 2, 2, 9], bins=3)),
    fk.hstack(fk.stacked_bar_chart(lambda: {"Q1": [1, 2]}, series_names=["A", "B"]), fk.heatmap(lambda: [("a", "x", 1.0)]),
              fk.sparkline(lambda: [1, 3, 2]), fk.scatter_chart(lambda: [("s", [(1, 1), (2, 3)], "red")]),
              fk.area_chart(lambda: {"s": {0: 1, 1: 2}})))
''', '''
fk.later(lambda: done())
''', size=(1000, 400))
    assert r["failures"] == []
    assert "ferrokit:" not in r["stderr"], r["stderr"]


def test_show_in_a_separate_process_says_a_bundled_app_cannot(tmp_path):
    # sys.executable is empty in a bundled app (Briefcase 0.4.8's launcher).
    # Before, this raised "Permission denied: ''" and left the data behind.
    import os
    import subprocess
    import sys

    code = '''
import sys
import pyarrow as pa, ferrokit as fk
sys.executable = ""
try:
    fk.show(pa.table({"n": [1]}), "Rows", process=True)
except RuntimeError as e:
    print("SAID", e, flush=True)
'''
    out = subprocess.run([sys.executable, "-c", code], capture_output=True, text=True, timeout=90,
                         env={**os.environ, "TMPDIR": str(tmp_path)})
    assert "SAID" in out.stdout and "a bundled app has none" in out.stdout, out.stdout + out.stderr
    assert not list(tmp_path.glob("ferrokit-show-*"))


def test_show_in_a_separate_process_as_a_notebook_does(tmp_path):
    import os
    import subprocess
    import sys

    code = '''
import pyarrow as pa, ferrokit as fk
p = fk.show(pa.table({"n": list(range(1234))}), "Rows", process=True)
print("EXIT", p.wait(60), flush=True)
'''
    out = subprocess.run([sys.executable, "-c", code], capture_output=True, text=True, timeout=90,
                         env={**os.environ, "FERROKIT_SHOW_CHECK": "1", "TMPDIR": str(tmp_path)})
    assert "SHOWN 1234 1234" in out.stdout and "EXIT 0" in out.stdout, out.stdout + out.stderr
    assert not list(tmp_path.glob("ferrokit-show-*"))


def test_big_whole_numbers_show_every_digit():
    r = run_app('''
import pyarrow as pa
big = 9007199254740993   # 2**53 + 1: no float holds it
view = fk.table(pa.table({"id": pa.array([big, 1], pa.int64())}))
''', '''
done(row=testing.table_row(0))
''')
    assert "".join(c for c in r["row"][0] if c.isdigit()) == "9007199254740993"
    assert r["failures"] == []


def test_a_table_that_starts_without_columns_shows_what_comes():
    r = run_app('''
import pyarrow as pa
result = fk.Signal(pa.table({}))
view = fk.table(result.get)
''', '''
result.set(pa.table({"n": [1, 2, 3]}))
def shown():
    first = (testing.table_rows(), testing.table_columns())
    result.set(pa.table({}))
    result.set(pa.table({"a": ["x"], "b": ["y"]}))
    fk.later(lambda: done(first=first, second=(testing.table_rows(), testing.table_columns())))
fk.later(shown)
''')
    assert r["first"] == [3, ["n"]]
    assert r["second"] == [1, ["a", "b"]]
    assert r["failures"] == []
