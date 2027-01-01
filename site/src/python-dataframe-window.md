# A pandas or Polars data frame with a million rows in a Mac window

<!-- description: How to show a pandas, Polars or pyarrow data frame with millions of rows in a native Mac window from Python: fk.show(df) in one line, or fk.table in an app, a real NSTableView whose cells are read from Arrow memory in Rust. -->

`fk.show(df)` opens any Polars, pandas or pyarrow frame in a native Mac window: every row, sorting by any column, a search over the text columns, a filter editor over every column, and the selected row in an inspector.

```bash
pip install --pre ferrokit polars pyarrow
```

`fk.show` needs pyarrow, whichever frame you give it.

```python
import polars as pl
import ferrokit as fk

n = 1_000_000
df = pl.DataFrame({
    "order": pl.int_range(1, n + 1, eager=True),
    "city": pl.Series(["Oslo", "Lisbon", "Kyoto", "Austin", "Lima"]).sample(n, with_replacement=True, seed=7),
    "amount": (pl.int_range(0, n, eager=True) * 7919 % 50_000) / 100,
})
fk.show(df)
```

In a script, `show` returns when you quit the window's app (⌘Q). In a Jupyter notebook it opens the window in a separate process, because the kernel can't run a Mac app, and returns at once. pandas frames work the same way: `fk.show(pd.read_csv("sales.csv"))`.

The table is a real `NSTableView`. Only the rows on screen have views, and their cells are read from the frame's Arrow memory in Rust, so scrolling never calls Python per cell.

Measured with a million-row Polars frame (`MEASURE=1 python examples/million.py` in the repository), on an Apple M5 Mac with 32 GB, on 2026-12-11:

- the window is up 121 ms after `run()`;
- 100 jumps through 200,000 rows: the slowest frame took 12.4 ms (a 60 Hz frame has 16.7 ms);
- a search over the million rows updates the table in 12 to 24 ms;
- the app's footprint with the million rows is about 320 MB.

## The same table in your own app

`fk.table` takes a frame, a signal holding one, or a function returning one. A function is re-read when a signal it reads changes, so a search is a function of the search field's signal:

```python
import polars as pl
import ferrokit as fk

n = 1_000_000
sales = pl.DataFrame({
    "order": pl.int_range(1, n + 1, eager=True),
    "city": pl.Series(["Oslo", "Lisbon", "Kyoto", "Austin", "Lima"]).sample(n, with_replacement=True, seed=7),
    "amount": (pl.int_range(0, n, eager=True) * 7919 % 50_000) / 100,
})
query = fk.Signal("")
selection: fk.Signal[list[int]] = fk.Signal([])

@fk.computed
def shown() -> pl.DataFrame:
    q = query.get().strip()
    return sales.filter(pl.col("city").str.contains(q, literal=True)) if q else sales

def picked() -> str:
    rows = selection.get()
    if not rows:
        return f"{shown().height:,} orders"
    row = shown().row(rows[0], named=True)
    return f"Order {row['order']}: {row['city']}, {row['amount']:.2f}"

app = fk.App("Sales")
app.window(fk.Window("Sales", size=(560, 420), view=fk.vstack(
    fk.search_field(query, "City"),
    fk.table(shown, selection=selection, columns=[
        fk.column("order", "Order"),
        fk.column("city", "City", width=140),
        fk.column("amount", "Amount", decimals=2),
    ]).fill_height(),
    fk.text(picked),
).padding(12)))
app.run()
```

Rows in `selection` and in callbacks are rows of the data the table shows, whatever the sort. Clicking a header sorts; ⌘C copies the selected rows as tab-separated text that Numbers and Excel paste as cells; VoiceOver reads it as a table.

With pandas, the function returns a pandas frame instead:

```python
import pandas as pd
import ferrokit as fk

cities = pd.DataFrame({"city": ["Oslo", "Lima", "Pune", "Lyon"], "people": [709_000, 10_000_000, 7_000_000, 522_000]})
query = fk.Signal("")

def shown() -> pd.DataFrame:
    q = query.get().lower()
    return cities[cities["city"].str.lower().str.contains(q, regex=False)] if q else cities

view = fk.vstack(fk.search_field(query, "Filter"), fk.table(shown).fill_height())
```

More in [Tables, outlines and editors](python/guide/05-tables-outlines-editors.md): editable cells (`on_edit`), checkboxes for booleans, dates, row menus, grouped rows, a focused cell as in a spreadsheet, files dropped from the Finder, and `sort_in_place=False` with `on_sort` to sort in a database instead. The `sql_browser` example browses a million-row SQLite table that way:

```bash
python -m ferrokit.examples.sql_browser
```

## When to use something else

- **You only need a quick look inside a notebook:** the notebook's own display of a frame needs no window. `fk.show` is for scrolling, sorting and searching all of it.
- **The data lives on a server and people open it in a browser:** a web dashboard fits better.
- **It must also run on Windows or Linux:** Ferrokit is Mac only; [the comparison](python-compare.md) covers the cross-platform toolkits.
- Ferrokit for Python is an alpha (`pip install --pre`); its API may still change between alphas.
