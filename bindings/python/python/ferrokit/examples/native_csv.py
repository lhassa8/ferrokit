"""A CSV browser in Python: the port of Ferrokit's `native_csv` example.

    python -m ferrokit.examples.native_csv           # the app (opens a 200,000-row sample)
    CHECK=all python -m ferrokit.examples.native_csv # its self-checks, then quits

It needs pyarrow (`pip install pyarrow`), which reads and holds the file.

Open a CSV (⌘O, or the toolbar's Open), filter it from the toolbar's search
field, narrow it by a sidebar group, sort by any column, press Return (or
use the row's menu) for a record's details in a sheet, and keep a note per
record. The data is an Arrow table; filtering is pyarrow.compute.
"""
from __future__ import annotations

import os
import time

try:
    import pyarrow as pa
    import pyarrow.compute as pc
    import pyarrow.csv as pacsv
except ModuleNotFoundError as e:
    if e.name != "pyarrow":
        raise
    raise SystemExit("This example needs pyarrow: `pip install pyarrow`") from None

import ferrokit as fk
from ferrokit import testing as t

GROUP_NAMES = ("city", "category", "region", "country", "status")

data: fk.Signal[pa.Table | None] = fk.Signal(None)  # the file, plus `_all` (every field, lowercased)
headers: list[str] = []
group_column: str | None = None
query = fk.Signal("")
group: fk.Signal[str | None] = fk.Signal(None)
selected: fk.Signal[int | None] = fk.Signal(None)  # the selected record's row in `data`
note = fk.Signal("")
notes: dict[int, str] = {}
filter_ms = [0.0]


# ---- data ----

def sample() -> pa.Table:
    """200,000 sample orders, deterministic (the Rust example's generator)."""
    customers = ["Aiko Tanaka", "Ben Okafor", "Chloé Martin", "Dmitri Ivanov", "Elif Yılmaz", "Femi Adeyemi",
                 "Greta Lindqvist", "Hugo Moreau", "Isabel Costa", "Jonas Weber", "Kenji Sato", "Lucía Romero",
                 "Mei Chen", "Nils Berg", "Olivia Brown", "Pedro Alves"]
    cities = ["Paris", "Tokyo", "Berlin", "Lagos", "São Paulo", "Oslo", "Toronto", "Seoul", "Madrid", "Melbourne",
              "Nairobi", "Istanbul"]
    products = ["Desk lamp", "Notebook", "Fountain pen", "Monitor arm", "Keyboard", "Headphones", "Webcam",
                "Chair mat", "USB hub", "Mouse"]
    cols: dict[str, list] = {k: [] for k in ("Order", "Date", "Customer", "City", "Product", "Total", "Quantity", "Paid")}
    seed, mask = 7, (1 << 64) - 1
    for i in range(200_000):
        seed = (seed * 6364136223846793005 + 1442695040888963407) & mask
        r = seed >> 33
        quantity = 1 + r % 9
        cols["Order"].append(100_000 + i)
        cols["Date"].append(f"2026-{1 + (r >> 4) % 12:02}-{1 + (r >> 8) % 28:02}")
        cols["Customer"].append(customers[(r >> 12) % len(customers)])
        cols["City"].append(cities[(r >> 16) % len(cities)])
        cols["Product"].append(products[(r >> 20) % len(products)])
        cols["Total"].append(quantity * (5.0 + ((r >> 3) % 400) / 4.0))
        cols["Quantity"].append(quantity)
        cols["Paid"].append((r >> 28) % 4 != 0)
    return pa.table(cols)


def load(path: str | None) -> tuple[pa.Table, str | None, float]:
    """Reads (or makes) the table, on a background thread: the table with
    `_all` added, the sidebar's group column, and the time taken."""
    t0 = time.perf_counter()
    table = pacsv.read_csv(path) if path else sample()
    names = table.column_names
    text = [n for n in names if pa.types.is_string(table[n].type) or pa.types.is_large_string(table[n].type)]
    # Sidebar groups: a column with a grouping name, else the text column
    # with the fewest distinct values (2–50).
    counts = {n: len(pc.unique(table[n])) for n in text}
    candidates = [n for n in text if 2 <= counts[n] <= 50]
    named = [n for n in candidates if n.lower() in GROUP_NAMES]
    grouping = named[0] if named else min(candidates, key=counts.__getitem__, default=None)
    as_text = [pc.utf8_lower(pc.cast(table[n], pa.string())) for n in names]
    joined = pc.binary_join_element_wise(*as_text, "\x1f", null_handling="replace", null_replacement="")
    return table.append_column("_all", joined), grouping, (time.perf_counter() - t0) * 1e3


def open_file(path: str | None = None) -> None:
    def loaded(result: tuple[pa.Table, str | None, float]) -> None:
        global headers, group_column
        table, group_column, _ = result
        headers = [n for n in table.column_names if n != "_all"]
        notes.clear()

        def update() -> None:
            group.set(None)
            selected.set(None)
            data.set(table)
        fk.batch(update)
    fk.spawn(lambda: load(path), loaded)


def choose_file() -> None:
    def chosen(paths: list[str] | None) -> None:
        if paths:
            open_file(paths[0])
    fk.open_panel(chosen, extensions=["csv"])


def filtered() -> pa.Table:
    """The records the search and the sidebar group leave, with their row
    in `data` as `_row`."""
    d = data.get()
    if d is None:
        return pa.table({})
    t0 = time.perf_counter()
    keep = pc.match_substring(d["_all"], query.get().lower())
    g = group.get()
    if g is not None and group_column is not None:
        keep = pc.and_(keep, pc.equal(d[group_column], g))
    rows = pc.indices_nonzero(keep)
    out = d.take(rows).drop_columns(["_all"]).append_column("_row", rows)
    filter_ms[0] = (time.perf_counter() - t0) * 1e3
    return out


shown = fk.computed(filtered)


# ---- views ----

def record(row: int) -> int:
    """The `data` row of the table's row `row` (a row of `shown`)."""
    return shown.get()["_row"][row].as_py()


def details(row: int) -> None:
    d = data.get()
    if d is None:
        return
    values = d.slice(record(row), 1).to_pylist()[0]
    show = lambda v: str(v).lower() if isinstance(v, bool) else str(v)  # noqa: E731
    handle: list[fk.SheetHandle] = []
    close = fk.button("Close", lambda: handle[0].close(), default=True)
    view = fk.vstack(
        fk.grid([[fk.text(f"{h}:"), fk.text(show(values[h]))] for h in headers], align={0: "end"}),
        fk.hstack(fk.spacer(), close),
    ).padding(20)
    handle.append(fk.sheet(fk.Window("Details", size=(360, 300), view=view)))


def select(rows: list[int]) -> None:
    selected.set(record(rows[0]) if rows else None)


def save_note(text: str) -> None:
    if (r := selected.get()) is not None:
        notes[r] = text


def orders() -> fk.View:
    columns = [fk.column(h, decimals=2 if h == "Total" else None) for h in headers]
    return fk.table(shown.get, columns=columns, on_select=select, on_activate=details,
                    row_menu={"Show Details": details})


def groups() -> list[fk.Node]:
    d = data.get()
    if d is None or group_column is None:
        return []
    values = sorted(pc.unique(d[group_column]).to_pylist())
    return [fk.node(f"By {group_column}", values)]


def status() -> str:
    d = data.get()
    total = 0 if d is None else d.num_rows
    return f"Showing {shown.get().num_rows:,} of {total:,} rows · filter {filter_ms[0]:.0f} ms"


content = fk.split(
    fk.sidebar(groups, selection=group, icon=lambda g: None if g.startswith("By ") else "mappin"),
    fk.vstack(
        fk.dynamic(lambda: orders() if data.get() is not None else fk.text("Open a CSV file (⌘O) or wait for the sample.")),
        fk.text(status),
        fk.divider(),
        fk.text_editor(note, editable=lambda: selected.get() is not None, on_change=save_note)
          .height(110).accessibility_label("Notes"),
        fk.watch(lambda: note.set(notes.get(r, "") if (r := selected.get()) is not None else "")),
    ).padding(8),
    position=180,
)


# ---- self-checks (CHECK=all) ----

ci = bool(os.environ.get("CI"))


def checks() -> None:
    f0 = t.footprint_mb()
    t0 = time.perf_counter()
    open_file()

    def loaded(ok: bool) -> None:
        ms = (time.perf_counter() - t0) * 1e3
        rows = t.table_rows() if ok else 0
        t.check("load", ok and rows == 200_000 and len(headers) == 8 and (ms < 3000 or ci),
                f"{rows} rows in the table {ms:.0f} ms after Open (budget 3000: made in Python, then pyarrow); "
                f"footprint {f0:.0f} → {t.footprint_mb():.0f} MB")
        fk.later(interact)

    def in_table() -> bool:
        try:
            return t.table_rows() > 0
        except LookupError:  # not made yet
            return False
    t.wait_until(20, in_table, loaded)


def interact() -> None:
    fk.windows()[0].bring_to_front()
    # Toolbar search, a keystroke at a time.
    times = []
    for q in ("p", "pa", "par", "pari", "paris"):
        t.edit("Search", q)
        times.append(round(filter_ms[0]))
    paris = shown.get().num_rows
    t.check("search", paris == 16_632 and t.table_rows() == 16_632 and (max(times) < 100 or ci),
            f"'paris' → {paris} rows; per keystroke {times} ms (budget 100)")

    # Sidebar group, picked as a click does (plus the search: no Tokyo order mentions Paris).
    picked = t.outline_select("Tokyo")
    both = shown.get().num_rows
    t.edit("Search", "")
    tokyo = shown.get().num_rows
    t.check("sidebar-group", picked and group.get() == "Tokyo" and both == 0 and tokyo == 16_429
            and t.outline_selected() == "Tokyo",
            f"Tokyo + 'paris' → {both}; Tokyo → {tokyo}; sidebar shows {t.outline_selected()!r} selected")

    # Sort by Total, descending (as a header click).
    t1 = time.perf_counter()
    t.table_sort("Total", False)
    sort_ms = (time.perf_counter() - t1) * 1e3
    top = t.table_row(0)
    t.check("sort", top[headers.index("Total")] == "942.75" and (sort_ms < 300 or ci),
            f"16,429 rows by Total, descending, in {sort_ms:.1f} ms (budget 300); top row {top}")

    # Details: select the top row, Return → a sheet with the record; Close.
    t.table_select([0])
    t.table_key("return")

    def sheet_up(ok: bool) -> None:
        sheet = t.sheet_window()
        labels = t.labels(window=sheet) if sheet else []
        has = "Customer:" in labels and "942.75" in labels
        closed = sheet is not None and t.press("Close", window=sheet)
        t.check("details-sheet", ok and has and closed,
                f"Return on the top row opened a sheet with {len(labels)} labels incl. Customer: and 942.75: {has}; Close {closed}")
        t.wait_until(2, lambda: t.sheet_window() is None, lambda _: fk.later(notes_check))

    t.wait_until(2, lambda: t.sheet_window() is not None, sheet_up)


def notes_check() -> None:
    first = selected.get()
    t.edit("Notes", "Call back on Monday")
    # The edit arrives on the next pass, as a keystroke's would.
    def next_row() -> None:
        t.table_select([1])
        fk.later(other)
    fk.later(lambda: fk.later(next_row))

    def other() -> None:
        other_empty = t.text_of("Notes") == "" and selected.get() != first
        t.table_select([0])

        def back() -> None:
            text = t.text_of("Notes")
            t.check("notes", first is not None and other_empty and text == "Call back on Monday"
                    and notes.get(first) == text,
                    f"note on record {first}; another row shows an empty note: {other_empty}; back → {text!r}")
            measure()
        fk.later(back)


def measure() -> None:
    w = fk.windows()[0]
    group.set(None)
    # Resize: layout and display with the whole app on screen.
    times = []
    for k in range(100):
        t1 = time.perf_counter()
        w.set_size(900 + (k % 40) * 8, 640)
        times.append((time.perf_counter() - t1) * 1e3)
    times.sort()
    p95 = times[94]
    t.check("resize", p95 < 16.7 or ci, f"100 resizes: p50 {times[49]:.2f} ms, p95 {p95:.2f} ms (budget a frame, 16.7)")
    total, worst = t.scroll_bench(200_000, 100)
    t.check("scroll", worst < 16.7 or ci, f"100 jumps through 200,000 rows: {total:.0f} ms total, worst {worst:.1f} ms")
    problems = t.ax_audit()
    t.check("accessibility-audit", not problems, f"controls VoiceOver can't name: {problems}")
    mb = t.footprint_mb()
    t.check("memory", mb < 500, f"footprint {mb:.0f} MB (budget 500; the Rust app peaks under 400)")
    if snap := os.environ.get("SNAP"):
        t.snapshot(snap)
    failures = t.failures()
    t.check("no-failures", not failures, f"{failures}")
    t.finish()


app = fk.App("CSV Browser")
app.window(fk.Window("Orders", size=(1000, 640), view=content).toolbar([
    fk.toolbar_button("open", "Open", "folder", choose_file),
    fk.toolbar_space(),
    fk.toolbar_search("search", query),
]))
app.run(on_launch=checks if os.environ.get("CHECK") == "all" else open_file)
