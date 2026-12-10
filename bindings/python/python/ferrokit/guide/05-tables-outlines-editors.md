# Tables, outlines and editors

## Tables

`fk.table` shows a data frame in a native `NSTableView`: a Polars or pandas
DataFrame, a pyarrow Table (anything with `__arrow_c_stream__`), a signal
holding one, or a function returning one. Millions of rows are fine: the
cells are read from Arrow memory in Rust, and Python isn't called per cell.
Sorting by any column, ⌘C, type-select and VoiceOver come with it.

```python
import pyarrow as pa
import ferrokit as fk

people = pa.table({
    "name": ["Ada", "Grace", "Linus", "Barbara"],
    "born": [1815, 1906, 1969, 1939],
    "active": [False, False, True, True],
})
selection: fk.Signal[list[int]] = fk.Signal([])

view = fk.vstack(
    fk.table(people, selection=selection, columns=[
        fk.column("name", "Name", width=160),
        fk.column("born", "Born"),
        fk.column("active", "Active"),
    ]).fill_height(),
    fk.text(lambda: f"{len(selection.get())} selected"),
)
```

Rows given to callbacks (`selection`, `on_activate`, `on_edit`) are rows of
the data you passed, whatever the sort.

A table given a function re-reads it when the signals it reads change, so a
filter is a function of a signal. With Polars:

```python
import polars as pl
import ferrokit as fk

cities = pl.DataFrame({"city": ["Oslo", "Lima", "Pune", "Lyon"], "people": [709, 10_000, 7_000, 522]})
query = fk.Signal("")

def shown() -> pl.DataFrame:
    q = query.get().lower()
    return cities.filter(pl.col("city").str.to_lowercase().str.contains(q, literal=True)) if q else cities

view = fk.vstack(fk.search_field(query, "Filter"), fk.table(shown).fill_height())
```

Editable cells report through `on_edit(row, column, text)`; your code
updates the data, and the table shows the new frame.

```python
import pyarrow as pa
import ferrokit as fk

prices = fk.Signal(pa.table({"item": ["Tea", "Cake"], "price": [3.5, 4.25]}))

def edit(row: int, column: str, text: str) -> None:
    table = prices.get()
    values = table.column(column).to_pylist()
    values[row] = float(text)
    prices.set(table.set_column(table.schema.get_field_index(column), column, pa.array(values)))

view = fk.table(prices, columns=[fk.column("item"), fk.column("price", decimals=2, editable=True)], on_edit=edit)
```

Also: `row_menu` (a context menu), `on_delete` and `on_space` (keys),
`group_by`, `reorderable`, `on_files_dropped`, `on_paste`, and
`sort_in_place=False` with `on_sort` to sort in a database instead.
The `sql_browser.py` example in Ferrokit's repository
(`bindings/python/examples`, not in the wheel) browses a million-row SQLite
table that way.

## Outlines, sidebars and tiles

`outline` shows a tree (an `NSOutlineView`): `items()` returns items and
`fk.node(item, children)`s; `title`, `icon` (an SF Symbol) and `badge`
describe each item, and `selection` holds the selected one.

```python
import ferrokit as fk

picked = fk.Signal(None)
tree = [
    fk.node("Documents", ["Report.pdf", "Notes.txt"]),
    fk.node("Pictures", [fk.node("2026", ["Beach.jpg"])]),
]
view = fk.vstack(
    fk.outline(lambda: tree, str, selection=picked, expanded=True,
               icon=lambda item: "folder" if item in ("Documents", "Pictures", "2026") else "doc").fill_height(),
    fk.text(lambda: f"Picked: {picked.get()}"),
)
```

`sidebar` is a Mac source list, as in Mail and the Finder: sections of
items. Put it in a window's sidebar ([The app shell](06-app-shell.md)).

```python
import ferrokit as fk

mailbox = fk.Signal("Inbox")
view = fk.sidebar(
    lambda: [fk.node("Mailboxes", ["Inbox", "Sent", "Archive"]), fk.node("Tags", ["Work", "Home"])],
    selection=mailbox,
    icon=lambda m: {"Inbox": "tray", "Sent": "paperplane", "Archive": "archivebox"}.get(m, "tag"),
    badge=lambda m: "3" if m == "Inbox" else None,
)
```

`collection` lays items out as tiles (an `NSCollectionView`): a symbol, a
file's thumbnail or a colour swatch, with a title.

```python
import ferrokit as fk

colours = [("Sky", "#5ac8fa"), ("Leaf", "#34c759"), ("Sun", "#ffcc00")]
view = fk.collection(lambda: colours, lambda c: c[0], swatch=lambda c: c[1], item_size=(96, 96))
```

## Text and code

`text_editor` is a native `NSTextView` bound to a `Signal[str]`, with undo,
find, spelling and input methods. `code=True` gives it a fixed-width font
and no smart quotes; `syntax` colours a language.

```python
import ferrokit as fk

sql = fk.Signal("SELECT name, born\nFROM people -- the pioneers\nWHERE born < 1950;")
view = fk.text_editor(sql, code=True, syntax="sql").accessibility_label("Query")
```

A `Syntax` describes your own language, and `highlight(text)` colours
anything else you can compute.

```python
import ferrokit as fk

toml = (fk.Syntax()
        .line_comment("#", fk.TextStyle("secondary", italic=True))
        .strings("\"'", fk.TextStyle("red"))
        .keywords(["true", "false"], fk.TextStyle("purple", bold=True))
        .numbers(fk.TextStyle("blue")))
config = fk.Signal('name = "app"  # its name\nversion = 2\ndebug = false\n')
view = fk.text_editor(config, code=True, syntax=toml).accessibility_label("Config")
```

`rich=True` with an `rtf` signal edits styled text; `fk.format_menu()`
gives it TextEdit's Format menu.

## Filters

`filter_editor` is AppKit's rule builder (as Mail's rules use), bound to a
`Signal[Filter]`. A `Filter` tests rows (`matches`) or becomes SQL
(`to_sql`).

```python
import ferrokit as fk

rules = fk.Signal(fk.Filter([("city", "contains", "o")]))
view = fk.vstack(
    fk.filter_editor(rules, [fk.filter_field("city", "City"), fk.filter_field("people", "People", "number")]),
    fk.text(lambda: rules.get().to_sql()),
)
```
